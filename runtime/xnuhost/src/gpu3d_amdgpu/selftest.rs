// SPDX-License-Identifier: MIT
//! The amdgpu path's self-test: what xnuhost runs before it gives the guest this renderer (session/board.rs, gpu=auto
//! and gpu=3d on an amdgpu host), and what `gpuctl amdgpu` runs alone. Two parts, each line "gpu: self-test: PASS
//! ..." or one "gpu: self-test: FAIL at ...: why":
//!   1. the A56 fork's steps (Musicalista/OneiOS-A56 c83b9ca src/gpu3d_xclipse.c; PASS on the A56 2026-11-13/14 in
//!      its record), by raw ioctls: a udmabuf of a sealed memfd (or, ram-heap=1, a dma-buf of /dev/dma_heap/system; gpu-userptr=1, a userptr BO of a memfd mapped here,
//!      trading an A55's panic for the kernel: docs/devices/a55.md) imported into the render node (PRIME), mapped at a GPU
//!      address (GEM_VA), an amdgpu context, a BO list, an IB of eight GFX NOPs (0x80000000, the fork's PACKET2 NOP)
//!      submitted (CS) and its fence waited for (WAIT_CS, 1 s);
//!   2. the same through the renderer's own Gpu3d calls, as a guest's Mesa drives them (K1, K2): the capset, a
//!      context, its shmem from the pool, QUERY_INFO answered there, GEM_NEW and a HOST3D_GUEST blob of three
//!      udmabufs (one per guest page, three pages apart; ram-heap or gpu-userptr: three runs of the RAM chunk), CREATE_CTX,
//!      BO_VA_OP over the three, a CS_SUBMIT of the NOP IB (in the BO's last chunk) with the BO in its list, and its
//!      virtio fence retired through the retire callback.
//!
//! Nothing outlives it: its RAM file, its renderer (and the renderer's fence thread), its DRM files go when it
//! returns.
//! It never waits more than 2 s for the GPU.
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use xh_core::bytes::le;

use super::uapi::*;
use super::{call, gem_close, gem_userptr, info, prime_import, Amdgpu, Dev};
use crate::gpu3d::{self, Chunk, Entry, Errno, Gpu3d, LogFn, RamImport};

/// The fork's IB: eight GFX10 PACKET2 NOPs (the IB alignment's eight dwords).
const NOP: u32 = 0x8000_0000;
const PHYS: u64 = 0x20_0000_0000; // any address: the "guest physical" base of the memfd
const PAGE: u64 = 4096;

fn fail(log: LogFn, what: &str, why: impl std::fmt::Display) -> String {
    let line = format!("gpu: self-test: FAIL at {what}: {why}");
    log(0, &line);
    line
}

fn pass(log: LogFn, what: &str) {
    log(1, &format!("gpu: self-test: PASS {what}"));
}

/// The self-test's RAM: a sealed memfd mapped here (udmabuf takes no other), or its dma-buf (ram-heap).
struct Ram {
    fd: OwnedFd,
    ptr: *mut u8,
    size: u64,
}

impl Ram {
    fn new(size: u64, heap: bool) -> Result<Ram, String> {
        let fd = if heap {
            let raw = crate::mem::dma_heap_buffer(size).map_err(|e| format!("a dma-heap buffer: {e}"))?;
            // SAFETY: the dma-heap's new descriptor, ours.
            unsafe { OwnedFd::from_raw_fd(raw) }
        } else {
            xh_core::fd::sealed_memfd(c"oneios-amdgpu-selftest", libc::MFD_CLOEXEC, size)
                .map_err(|e| format!("a sealed memfd: {}", xh_core::sys::error_text(&e)))?
        };
        // SAFETY: a shared map of our file, unmapped in Drop.
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size as usize,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if p == libc::MAP_FAILED {
            return Err(format!("mmap: {}", xh_core::sys::error_text(&std::io::Error::last_os_error())));
        }
        Ok(Ram { fd, ptr: p.cast(), size })
    }

    fn words(&self, off: u64, words: &[u32]) {
        assert!(off + words.len() as u64 * 4 <= self.size);
        // SAFETY: inside our mapping.
        unsafe {
            std::ptr::copy_nonoverlapping(words.as_ptr().cast::<u8>(), self.ptr.add(off as usize), words.len() * 4)
        }
    }
}

impl Drop for Ram {
    fn drop(&mut self) {
        // SAFETY: our mapping, of this size.
        unsafe { libc::munmap(self.ptr.cast(), self.size as usize) };
    }
}

/// A GPU address for `size` bytes in the device's low range, 64 KiB aligned.
fn gpu_va(d: &InfoDevice, size: u64) -> Option<u64> {
    let va = (d.virtual_address_offset.max(1 << 20) + 0xffff) & !0xffff;
    (va != 0 && d.virtual_address_max >= size && va <= d.virtual_address_max - size).then_some(va)
}

/// Part 1: the fork's steps, by raw ioctls.
fn raw(dev: &dyn Dev, node: &str, import: RamImport, log: LogFn) -> Result<(), String> {
    let heap = import == RamImport::Heap;
    let ram = Ram::new(2 * PAGE, heap).map_err(|e| fail(log, "the RAM", e))?;
    ram.words(0, &[NOP; 8]);
    let chunks = if import == RamImport::Udmabuf {
        Some(
            dev.chunks(ram.fd.as_raw_fd(), PHYS, ram.size, &[Entry::new(PHYS, PAGE as u32)])
                .map_err(|e| fail(log, "a udmabuf of the memfd", e))?,
        )
    } else {
        None
    };
    let fd = dev.open(node).map_err(|e| fail(log, node, e))?;
    let fd = fd.as_raw_fd();
    let (dmabuf, map_size) = match &chunks {
        Some(c) => (c[0].fd.as_raw_fd(), PAGE),
        None => (ram.fd.as_raw_fd(), 2 * PAGE),
    };
    let handle = if let RamImport::Userptr = import {
        gem_userptr(dev, fd, ram.ptr as u64, 2 * PAGE).map_err(|e| fail(log, "GEM_USERPTR", e))?
    } else {
        prime_import(dev, fd, dmabuf).map_err(|e| fail(log, "PRIME_FD_TO_HANDLE", e))?
    };
    let mut d = InfoDevice::default();
    info(dev, fd, AMDGPU_INFO_DEV_INFO, [0; 4], &mut d).map_err(|e| fail(log, "AMDGPU_INFO_DEV_INFO", e))?;
    let va = gpu_va(&d, map_size).ok_or_else(|| fail(log, "the GPU address range", "too small"))?;
    let mut m = GemVa {
        handle,
        operation: AMDGPU_VA_OP_MAP,
        flags: AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_EXECUTABLE,
        va_address: va,
        map_size,
        ..Default::default()
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_GEM_VA, &mut m).map_err(|e| fail(log, "GEM_VA", e))?;
    pass(
        log,
        &format!(
            "raw: guest memory ({}) imported into {node} and mapped at GPU address 0x{va:x}",
            match import {
                RamImport::Heap => "a dma-heap dma-buf",
                RamImport::Userptr => "a userptr BO of a memfd mapped here",
                RamImport::Udmabuf => "a udmabuf of a sealed memfd",
            }
        ),
    );
    let mut c = Ctx { op: AMDGPU_CTX_OP_ALLOC_CTX, ..Default::default() };
    call(dev, fd, DRM_IOCTL_AMDGPU_CTX, &mut c).map_err(|e| fail(log, "AMDGPU_CTX alloc", e))?;
    let ctx = c.op; // out.alloc.ctx_id
    let mut entry = BoListEntry { bo_handle: handle, bo_priority: 0 };
    let mut list = BoListIn {
        operation: AMDGPU_BO_LIST_OP_CREATE,
        list_handle: 0,
        bo_number: 1,
        bo_info_size: 8,
        bo_info_ptr: (&mut entry as *mut BoListEntry) as u64,
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut list).map_err(|e| fail(log, "AMDGPU_BO_LIST", e))?;
    let list_handle = list.operation; // out.list_handle
    let ib = CsChunkIb { va_start: va, ib_bytes: 32, ip_type: AMDGPU_HW_IP_GFX, ..Default::default() };
    let chunk = CsChunk { chunk_id: AMDGPU_CHUNK_ID_IB, length_dw: 8, chunk_data: (&ib as *const CsChunkIb) as u64 };
    let ptr = (&chunk as *const CsChunk) as u64;
    let mut cs =
        Cs { ctx_id: ctx, bo_list_handle: list_handle, num_chunks: 1, flags: 0, chunks: (&ptr as *const u64) as u64 };
    call(dev, fd, DRM_IOCTL_AMDGPU_CS, &mut cs).map_err(|e| fail(log, "AMDGPU_CS", e))?;
    let seq = (cs.ctx_id as u64) | (cs.bo_list_handle as u64) << 32; // out.handle
    pass(log, &format!("raw: an IB of 8 GFX NOPs submitted (context {ctx}, sequence {seq})"));
    let deadline = xh_core::time::monotonic_ns() + 1_000_000_000;
    let mut w =
        WaitCs { handle: seq, timeout: deadline, ip_type: AMDGPU_HW_IP_GFX, ip_instance: 0, ring: 0, ctx_id: ctx };
    call(dev, fd, DRM_IOCTL_AMDGPU_WAIT_CS, &mut w).map_err(|e| fail(log, "WAIT_CS", e))?;
    if w.handle != 0 {
        return Err(fail(log, "WAIT_CS", "the GPU did not finish it in 1 s"));
    }
    pass(log, &format!("raw: the GPU ran it (fence {seq} done)"));
    // The list, the context and the mapping go with the DRM file.
    let mut l = BoListIn { operation: AMDGPU_BO_LIST_OP_DESTROY, list_handle, ..Default::default() };
    let _ = call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut l);
    Ok(())
}

/// The renderer's Dev with one udmabuf per guest segment: a blob of several chunks from a few pages.
struct OneEach(Arc<dyn Dev>);

impl Dev for OneEach {
    fn open(&self, path: &str) -> Result<OwnedFd, Errno> {
        self.0.open(path)
    }
    unsafe fn ioctl(&self, fd: RawFd, request: u32, arg: *mut libc::c_void) -> Result<(), Errno> {
        // SAFETY: the caller's contract, passed on.
        unsafe { self.0.ioctl(fd, request, arg) }
    }
    fn chunks(&self, ram_fd: RawFd, ram_phys: u64, ram_size: u64, entries: &[Entry]) -> Result<Vec<Chunk>, Errno> {
        let mut all = Vec::new();
        for e in entries {
            all.extend(self.0.chunks(ram_fd, ram_phys, ram_size, std::slice::from_ref(e))?);
        }
        Ok(all)
    }
}

/// A guest's Mesa, as far as the self-test and the tests need one: amdgpu ccmds into the renderer, responses read
/// back from the shmem in the pool.
pub struct Guest<'a> {
    pub gpu: &'a dyn Gpu3d,
    pub ctx: u32,
    pub shmem: *mut u8,
    pub shmem_size: usize,
    next_rsp: u32,
    seqno: u32,
}

/// A request: the header (cmd, len, seqno, rsp_off: the last two filled when it is sent), then the body.
pub fn request(cmd: u32, body: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; HDR];
    le::put_u32(&mut b, 0, cmd);
    b.extend_from_slice(body);
    b.resize(b.len().div_ceil(8) * 8, 0);
    let len = b.len() as u32;
    le::put_u32(&mut b, 4, len);
    b
}

impl<'a> Guest<'a> {
    /// The context's shmem at `shmem` (its MAP_BLOB'd address in the pool).
    pub fn new(gpu: &'a dyn Gpu3d, ctx: u32, shmem: *mut u8, shmem_size: usize) -> Guest<'a> {
        Guest { gpu, ctx, shmem, shmem_size, next_rsp: 0, seqno: 0 }
    }

    pub fn shmem_u32(&self, at: usize) -> u32 {
        assert!(at + 4 <= self.shmem_size);
        // SAFETY: inside the shmem's mapping; the renderer writes it, so a volatile read.
        unsafe { std::ptr::read_volatile(self.shmem.add(at) as *const u32) }
    }

    /// Numbers the requests, gives each with a response its room (vdrm_alloc_rsp: the length written there first),
    /// and sends them in one SUBMIT_3D. The responses' offsets, in order (None for those without one).
    pub fn send(&mut self, reqs: &mut [(Vec<u8>, usize)]) -> Result<Vec<Option<usize>>, Errno> {
        let mut stream = Vec::new();
        let mut at = Vec::new();
        let room = (self.shmem_size - SHMEM_SIZE) as u32;
        for (r, rsp_len) in reqs.iter_mut() {
            self.seqno += 1;
            le::put_u32(r, 8, self.seqno);
            if *rsp_len != 0 {
                let len = (*rsp_len as u32).div_ceil(8) * 8;
                if self.next_rsp + len >= room {
                    self.next_rsp = 0;
                }
                let off = self.next_rsp;
                self.next_rsp += len;
                le::put_u32(r, 12, off);
                let abs = SHMEM_SIZE + off as usize;
                // SAFETY: inside the shmem (room checked above): the guest's own length field.
                unsafe { std::ptr::write_volatile(self.shmem.add(abs) as *mut u32, len) };
                at.push(Some(abs));
            } else {
                at.push(None);
            }
            stream.extend_from_slice(r);
        }
        self.gpu.submit(self.ctx, &stream)?;
        Ok(at)
    }

    /// One request; its response's bytes (`rsp_len` of them; empty when it has none).
    pub fn one(&mut self, cmd: u32, body: &[u8], rsp_len: usize) -> Result<Vec<u8>, Errno> {
        let at = self.send(&mut [(request(cmd, body), rsp_len)])?;
        Ok(match at[0] {
            Some(abs) => {
                let mut out = vec![0u8; rsp_len];
                // SAFETY: inside the shmem: the response the renderer wrote.
                unsafe { std::ptr::copy_nonoverlapping(self.shmem.add(abs), out.as_mut_ptr(), rsp_len) };
                out
            }
            None => Vec::new(),
        })
    }

    pub fn seqno(&self) -> u32 {
        self.seqno
    }
}

/// Request bodies (after the 16-byte header), as Mesa's amdgpu_virtio*.c fills them.
pub mod body {
    use xh_core::bytes::le;

    pub fn query_info(query: u32, return_size: u32, arg: [u32; 4]) -> Vec<u8> {
        let mut b = vec![0u8; 32];
        le::put_u32(&mut b, 8, return_size);
        le::put_u32(&mut b, 12, query);
        for (k, a) in arg.iter().enumerate() {
            le::put_u32(&mut b, 16 + k * 4, *a);
        }
        b
    }
    pub fn gem_new(blob_id: u64, size: u64, align: u64, heap: u32, flags: u64) -> Vec<u8> {
        let mut b = vec![0u8; 40];
        le::put_u64(&mut b, 0, blob_id);
        le::put_u64(&mut b, 8, size);
        le::put_u64(&mut b, 16, align);
        le::put_u32(&mut b, 24, heap);
        le::put_u64(&mut b, 32, flags);
        b
    }
    #[allow(clippy::too_many_arguments)]
    pub fn va_op(va: u64, size: u64, flags: u64, flags2: u64, offset: u64, res: u32, op: u32) -> Vec<u8> {
        let mut b = vec![0u8; 48];
        for (k, v) in [va, size, flags, flags2, offset].iter().enumerate() {
            le::put_u64(&mut b, k * 8, *v);
        }
        le::put_u32(&mut b, 40, res);
        le::put_u32(&mut b, 44, op);
        b
    }
    /// CS_SUBMIT: the chunks (id, data), their descriptors first (amdgpu_cs_submit_raw2's encoding).
    pub fn cs(ctx: u32, ring_idx: u32, chunks: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut b = vec![0u8; 16];
        le::put_u32(&mut b, 0, ctx);
        le::put_u32(&mut b, 4, chunks.len() as u32);
        le::put_u32(&mut b, 12, ring_idx);
        let mut offset = 0u32;
        for (id, data) in chunks {
            let mut d = [0u8; 8];
            d[..2].copy_from_slice(&(*id as u16).to_le_bytes());
            d[2..4].copy_from_slice(&((data.len() / 4) as u16).to_le_bytes());
            d[4..].copy_from_slice(&offset.to_le_bytes());
            b.extend_from_slice(&d);
            offset += data.len() as u32;
        }
        for (_, data) in chunks {
            b.extend_from_slice(data);
        }
        b
    }
    pub fn ib(va: u64, bytes: u32, ip: u32, ring: u32) -> Vec<u8> {
        let mut b = vec![0u8; 32];
        le::put_u64(&mut b, 8, va);
        le::put_u32(&mut b, 16, bytes);
        le::put_u32(&mut b, 20, ip);
        le::put_u32(&mut b, 28, ring);
        b
    }
    pub fn bo_list(entries: &[(u32, u32)]) -> Vec<u8> {
        entries.iter().flat_map(|(h, p)| h.to_le_bytes().into_iter().chain(p.to_le_bytes())).collect()
    }
    pub fn create_ctx(priority_or_id: u32, flags: u32) -> Vec<u8> {
        let mut b = vec![0u8; 8];
        le::put_u32(&mut b, 0, priority_or_id);
        le::put_u32(&mut b, 4, flags);
        b
    }
}

/// The guest ring of the GFX IP's first ring (amdgpu_virtio_device.c: ring 0 is the CPU's, then each IP type's rings
/// in type order).
pub fn gfx_ring(probe: &super::Probe) -> Option<u32> {
    let mut next = 1;
    for &(ip, n) in &probe.rings {
        if ip == AMDGPU_HW_IP_GFX {
            return Some(next);
        }
        next += n;
    }
    None
}

#[derive(Default)]
struct Retired {
    got: Mutex<Vec<(u32, u32, u64)>>,
    cond: Condvar,
}

/// Part 2: the same through the renderer (Amdgpu over a RAM file of its own as the guest's RAM).
fn renderer(dev: Arc<dyn Dev>, node: &str, import: RamImport, log: LogFn) -> Result<(), String> {
    const RAM_BYTES: u64 = 8 << 20;
    const POOL_BYTES: u64 = 4 << 20;
    let ram = Ram::new(RAM_BYTES, import == RamImport::Heap).map_err(|e| fail(log, "the RAM", e))?;
    let pool_off = RAM_BYTES - POOL_BYTES;
    // SAFETY: inside the mapping.
    let pool_host = unsafe { ram.ptr.add(pool_off as usize) };
    let g = Amdgpu::open(
        Arc::new(OneEach(dev)),
        node,
        ram.fd.as_raw_fd(),
        PHYS,
        RAM_BYTES,
        // its RAM is one file: a dma-buf for heap (chunk 0, no chunk shift), else the memfd
        &[ram.fd.as_raw_fd()],
        0,
        pool_host,
        PHYS + pool_off,
        POOL_BYTES,
        import,
        log,
    )
    .map_err(|e| fail(log, "opening the renderer", e))?;
    let caps = g.capset_info(0);
    let mut cap = vec![0u8; cap::SIZE];
    if caps != Some((gpu3d::CAPSET_DRM, 0, cap::SIZE as u32))
        || g.capset(gpu3d::CAPSET_DRM, 0, &mut cap) != cap::SIZE
        || le::u32(&cap, cap::CONTEXT_TYPE) != cap::CONTEXT_AMDGPU
    {
        return Err(fail(log, "the capset", format!("{caps:?}, context type {}", le::u32(&cap, cap::CONTEXT_TYPE))));
    }
    let retired = Arc::new(Retired::default());
    let r = retired.clone();
    g.set_retire(Arc::new(move |ctx, ring, fence| {
        r.got.lock().unwrap_or_else(|e| e.into_inner()).push((ctx, ring, fence));
        r.cond.notify_all();
    }));
    let ctx = 1;
    g.ctx_create(ctx, gpu3d::CAPSET_DRM, b"xnu:self-test").map_err(|e| fail(log, "a context", e))?;
    let (shmem_res, bo_res) = (1, 2);
    const SHMEM: u64 = 16384;
    g.create_blob(ctx, shmem_res, gpu3d::BLOB_HOST3D, gpu3d::BLOB_FLAG_MAPPABLE, 0, SHMEM, &[])
        .map_err(|e| fail(log, "the shmem blob", e))?;
    let (off, _) = g.map_blob(shmem_res).map_err(|e| fail(log, "MAP_BLOB of the shmem", e))?;
    // SAFETY: inside the pool (map_blob answered an offset in it).
    let mut guest = Guest::new(&g, ctx, unsafe { pool_host.add(off as usize) }, SHMEM as usize);
    if guest.shmem_u32(SHMEM_RSP_MEM_OFFSET) != SHMEM_SIZE as u32 {
        return Err(fail(log, "the shmem's header", "rsp_mem_offset"));
    }
    let want = std::mem::size_of::<InfoDevice>();
    let rsp = guest
        .one(ccmd::QUERY_INFO, &body::query_info(AMDGPU_INFO_DEV_INFO, want as u32, [0; 4]), RSP + want)
        .map_err(|e| fail(log, "QUERY_INFO", e))?;
    let device_id = le::u32(&rsp, RSP);
    if le::u32(&rsp, RSP_RET) != 0
        || device_id != g.probe().dev.device_id
        || guest.shmem_u32(SHMEM_SEQNO) != guest.seqno()
    {
        return Err(fail(
            log,
            "QUERY_INFO's answer in the shmem",
            format!("ret {}, device 0x{device_id:x}", le::u32(&rsp, RSP_RET) as i32),
        ));
    }
    pass(log, &format!("renderer: a context, its shmem at pool offset 0x{off:x}, QUERY_INFO answered there (device 0x{device_id:04x})"));
    // A BO of three pages, each a udmabuf of its own, three pages apart in the RAM; the IB in the last.
    const BO: u64 = 3 * PAGE;
    let pages = [PHYS + 16 * PAGE, PHYS + 19 * PAGE, PHYS + 22 * PAGE];
    ram.words(22 * PAGE, &[NOP; 8]);
    guest
        .one(ccmd::GEM_NEW, &body::gem_new(1, BO, PAGE, AMDGPU_GEM_DOMAIN_GTT, 0), 0)
        .map_err(|e| fail(log, "GEM_NEW", e))?;
    let entries: Vec<Entry> = pages.iter().map(|&p| Entry::new(p, PAGE as u32)).collect();
    g.create_blob(
        ctx,
        bo_res,
        gpu3d::BLOB_HOST3D_GUEST,
        gpu3d::BLOB_FLAG_MAPPABLE | gpu3d::BLOB_FLAG_GUEST_HANDLE,
        1,
        BO,
        &entries,
    )
    .map_err(|e| fail(log, "the guest blob (HOST3D_GUEST)", e))?;
    let rsp =
        guest.one(ccmd::CREATE_CTX, &body::create_ctx(0, 0), CTX_RSP_SIZE).map_err(|e| fail(log, "CREATE_CTX", e))?;
    let amd_ctx = le::u32(&rsp, CTX_RSP_ID);
    if le::u32(&rsp, RSP_RET) != 0 || amd_ctx == 0 {
        return Err(fail(log, "CREATE_CTX", format!("ret {}", le::u32(&rsp, RSP_RET) as i32)));
    }
    let va = gpu_va(&g.probe().dev, BO).ok_or_else(|| fail(log, "the GPU address range", "too small"))?;
    let flags = (AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_EXECUTABLE) as u64;
    let rsp = guest
        .one(ccmd::BO_VA_OP, &body::va_op(va, BO, flags, 0, 0, bo_res, AMDGPU_VA_OP_MAP), RSP)
        .map_err(|e| fail(log, "BO_VA_OP", e))?;
    if le::u32(&rsp, RSP_RET) != 0 {
        return Err(fail(log, "BO_VA_OP", Errno(-(le::u32(&rsp, RSP_RET) as i32))));
    }
    let pages = match import {
        RamImport::Heap => "3 runs of the RAM's dma-buf",
        RamImport::Userptr => "a window userptr BO over 3 runs of the RAM",
        RamImport::Udmabuf => "3 udmabufs",
    };
    pass(log, &format!("renderer: GEM_NEW and a guest blob of {pages}, mapped as one BO at GPU address 0x{va:x}"));
    let ring = gfx_ring(g.probe()).ok_or_else(|| fail(log, "the rings", "no GFX ring"))?;
    let cs = body::cs(
        amd_ctx,
        ring,
        &[
            (AMDGPU_CHUNK_ID_BO_HANDLES, body::bo_list(&[(bo_res, 0)])),
            (AMDGPU_CHUNK_ID_IB, body::ib(va + 2 * PAGE, 32, AMDGPU_HW_IP_GFX, 0)),
        ],
    );
    let rsp = guest.one(ccmd::CS_SUBMIT, &cs, RSP).map_err(|e| fail(log, "CS_SUBMIT", e))?;
    if le::u32(&rsp, RSP_RET) != 0 {
        return Err(fail(log, "CS_SUBMIT", Errno(-(le::u32(&rsp, RSP_RET) as i32))));
    }
    let start = xh_core::time::monotonic_ns();
    g.submit_fence(ctx, ring, 1).map_err(|e| fail(log, "the virtio fence", e))?;
    let got = retired.got.lock().unwrap_or_else(|e| e.into_inner());
    let (got, timeout) = retired
        .cond
        .wait_timeout_while(got, Duration::from_secs(2), |v| !v.contains(&(ctx, ring, 1)))
        .unwrap_or_else(|e| e.into_inner());
    if timeout.timed_out() {
        return Err(fail(log, "the virtio fence", "not retired in 2 s"));
    }
    drop(got);
    pass(
        log,
        &format!(
            "renderer: CS_SUBMIT of the NOP IB on ring {ring} (GFX), its virtio fence retired through the retire callback \
             in {} us",
            (xh_core::time::monotonic_ns() - start) / 1000
        ),
    );
    let _ = guest.one(ccmd::BO_VA_OP, &body::va_op(va, BO, flags, 0, 0, bo_res, AMDGPU_VA_OP_UNMAP), RSP);
    let _ = guest.one(ccmd::CREATE_CTX, &body::create_ctx(amd_ctx, CTX_DESTROY), CTX_RSP_SIZE);
    g.unref(bo_res);
    g.unref(shmem_res);
    g.ctx_destroy(ctx);
    Ok(())
}

/// Both parts on `node`; Err(the FAIL line). `import`: how the RAM reaches the GPU, as in the session ([`RamImport`]).
pub fn run(dev: Arc<dyn Dev>, node: &str, import: RamImport, log: LogFn) -> Result<(), String> {
    raw(&*dev, node, import, log)?;
    renderer(dev, node, import, log)
}

/// One dword of the self-test's RAM, read by the CPU through its (cached) mapping.
fn read_word(ram: &Ram, off: u64) -> u32 {
    assert!(off + 4 <= ram.size);
    // SAFETY: inside our mapping; volatile so the read is not folded into an earlier one.
    unsafe { std::ptr::read_volatile(ram.ptr.add(off as usize).cast::<u32>()) }
}

/// DMA_BUF_IOCTL_SYNC (linux/dma-buf.h): `_IOW('b', 0, struct dma_buf_sync)`, and its flags.
const DMA_BUF_IOCTL_SYNC: u32 = 0x4008_6200;
const DMA_BUF_SYNC_READ: u64 = 1;
const DMA_BUF_SYNC_WRITE: u64 = 2;
const DMA_BUF_SYNC_END: u64 = 4;

/// A cache maintenance step on a dma-buf: START|READ makes the GPU's writes visible to the CPU (invalidate), END|WRITE
/// makes the CPU's writes visible to the GPU (clean). Err(errno text).
fn dma_buf_sync(fd: RawFd, flags: u64) -> Result<(), String> {
    let mut f = flags;
    // SAFETY: the dma-buf ioctl with its u64 argument.
    unsafe { xh_core::ioctl::ioctl(fd, DMA_BUF_IOCTL_SYNC, &mut f) }
        .map(|_| ())
        .map_err(|e| xh_core::sys::error_text(&e))
}

/// PM4 type-3 header (GFX10): opcode `op`, `body` dwords after it.
const fn pkt3(op: u32, body: u32) -> u32 {
    (3 << 30) | (((body - 1) & 0x3fff) << 16) | (op << 8)
}
const PKT3_WRITE_DATA: u32 = 0x37;
const PKT3_COPY_DATA: u32 = 0x40;
/// WRITE_DATA / COPY_DATA control: destination memory (5) with WR_CONFIRM; COPY_DATA's source is memory (1).
const DST_MEM_CONFIRM: u32 = (5 << 8) | (1 << 20);
const SRC_MEM: u32 = 1;

/// `gpuctl amdgpu --coherence`: whether the GPU and the CPU see each other's writes to guest RAM on this phone, the
/// question docs/devices/a56-gpu.md left open ("whether the GPU snoops GTT"). One page of the self-test's RAM (a udmabuf,
/// or with `heap` a /dev/dma_heap/system dma-buf, as a session's ram-heap=1 RAM) is mapped readable, writable and
/// executable. Two IBs, the same bytes each time (so a stale copy of the IB is still the right one):
///   1. after a clean (END|WRITE), WRITE_DATA puts 0x600DF00D at A and COPY_DATA copies S to D. The CPU reads A and D
///      first as they are, then after an invalidate (START|READ): GPU -> CPU visibility, with and without maintenance;
///   2. the CPU writes a new S and new sentinels with no clean, the same IB runs, and after an invalidate the CPU reads
///      D: the old S means the GPU read memory the CPU had not written back yet (CPU -> GPU needs a clean).
///
/// Returns the verdict lines; Err(the FAIL line).
pub fn coherence(dev: &dyn Dev, node: &str, heap: bool, log: LogFn) -> Result<Vec<String>, String> {
    const A: u64 = 1024;
    const S: u64 = 1088;
    const D: u64 = 1152;
    const GOOD: u32 = 0x600D_F00D;
    const SENTINEL: u32 = 0xDEAD_BEEF;
    let ram = Ram::new(2 * PAGE, heap).map_err(|e| fail(log, "the RAM", e))?;
    let chunks = if heap {
        None
    } else {
        Some(
            dev.chunks(ram.fd.as_raw_fd(), PHYS, ram.size, &[Entry::new(PHYS, PAGE as u32)])
                .map_err(|e| fail(log, "a udmabuf of the memfd", e))?,
        )
    };
    let fd = dev.open(node).map_err(|e| fail(log, node, e))?;
    let fd = fd.as_raw_fd();
    let (dmabuf, map_size) = match &chunks {
        Some(c) => (c[0].fd.as_raw_fd(), PAGE),
        None => (ram.fd.as_raw_fd(), 2 * PAGE),
    };
    let handle = prime_import(dev, fd, dmabuf).map_err(|e| fail(log, "PRIME_FD_TO_HANDLE", e))?;
    let mut d = InfoDevice::default();
    info(dev, fd, AMDGPU_INFO_DEV_INFO, [0; 4], &mut d).map_err(|e| fail(log, "AMDGPU_INFO_DEV_INFO", e))?;
    let va = gpu_va(&d, map_size).ok_or_else(|| fail(log, "the GPU address range", "too small"))?;
    let mut m = GemVa {
        handle,
        operation: AMDGPU_VA_OP_MAP,
        flags: AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_WRITEABLE | AMDGPU_VM_PAGE_EXECUTABLE,
        va_address: va,
        map_size,
        ..Default::default()
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_GEM_VA, &mut m).map_err(|e| fail(log, "GEM_VA (writable)", e))?;
    let mut c = Ctx { op: AMDGPU_CTX_OP_ALLOC_CTX, ..Default::default() };
    call(dev, fd, DRM_IOCTL_AMDGPU_CTX, &mut c).map_err(|e| fail(log, "AMDGPU_CTX alloc", e))?;
    let ctx = c.op;
    let mut entry = BoListEntry { bo_handle: handle, bo_priority: 0 };
    let mut list = BoListIn {
        operation: AMDGPU_BO_LIST_OP_CREATE,
        list_handle: 0,
        bo_number: 1,
        bo_info_size: 8,
        bo_info_ptr: (&mut entry as *mut BoListEntry) as u64,
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut list).map_err(|e| fail(log, "AMDGPU_BO_LIST", e))?;
    let list_handle = list.operation;

    let (a, s, dst) = (va + A, va + S, va + D);
    let mut ib = vec![
        pkt3(PKT3_WRITE_DATA, 4),
        DST_MEM_CONFIRM,
        a as u32,
        (a >> 32) as u32,
        GOOD,
        pkt3(PKT3_COPY_DATA, 5),
        SRC_MEM | DST_MEM_CONFIRM,
        s as u32,
        (s >> 32) as u32,
        dst as u32,
        (dst >> 32) as u32,
    ];
    ib.resize(16, NOP);
    let submit = |what: &str| -> Result<(), String> {
        let chunk_ib = CsChunkIb {
            va_start: va,
            ib_bytes: (ib.len() * 4) as u32,
            ip_type: AMDGPU_HW_IP_GFX,
            ..Default::default()
        };
        let chunk =
            CsChunk { chunk_id: AMDGPU_CHUNK_ID_IB, length_dw: 8, chunk_data: (&chunk_ib as *const CsChunkIb) as u64 };
        let ptr = (&chunk as *const CsChunk) as u64;
        let mut cs = Cs {
            ctx_id: ctx,
            bo_list_handle: list_handle,
            num_chunks: 1,
            flags: 0,
            chunks: (&ptr as *const u64) as u64,
        };
        call(dev, fd, DRM_IOCTL_AMDGPU_CS, &mut cs).map_err(|e| fail(log, &format!("AMDGPU_CS ({what})"), e))?;
        let seq = (cs.ctx_id as u64) | (cs.bo_list_handle as u64) << 32;
        let deadline = xh_core::time::monotonic_ns() + 1_000_000_000;
        let mut w =
            WaitCs { handle: seq, timeout: deadline, ip_type: AMDGPU_HW_IP_GFX, ip_instance: 0, ring: 0, ctx_id: ctx };
        call(dev, fd, DRM_IOCTL_AMDGPU_WAIT_CS, &mut w).map_err(|e| fail(log, &format!("WAIT_CS ({what})"), e))?;
        if w.handle != 0 {
            return Err(fail(log, &format!("WAIT_CS ({what})"), "the GPU did not finish it in 1 s"));
        }
        Ok(())
    };
    let sync = |flags: u64| dma_buf_sync(dmabuf, flags);
    let mut out = Vec::new();

    // 1. GPU -> CPU.
    ram.words(0, &ib);
    ram.words(A, &[SENTINEL]);
    ram.words(S, &[0x1234_5678]);
    ram.words(D, &[SENTINEL]);
    let clean1 = sync(DMA_BUF_SYNC_END | DMA_BUF_SYNC_WRITE);
    submit("1")?;
    let (a_plain, d_plain) = (read_word(&ram, A), read_word(&ram, D));
    let inval1 = sync(DMA_BUF_SYNC_READ);
    let (a_sync, d_sync) = (read_word(&ram, A), read_word(&ram, D));
    out.push(format!(
        "1 GPU writes: without maintenance the CPU reads A {a_plain:#010x} D {d_plain:#010x}; after START|READ ({}) A \
         {a_sync:#010x} D {d_sync:#010x} (want A {GOOD:#010x} D 0x12345678; clean before: {})",
        inval1.as_ref().map_or_else(|e| e.as_str(), |_| "ok"),
        clean1.as_ref().map_or_else(|e| e.as_str(), |_| "ok"),
    ));
    let gpu_to_cpu = if a_plain == GOOD {
        "coherent: the CPU sees the GPU's writes without maintenance"
    } else if a_sync == GOOD {
        "NOT coherent: the CPU sees the GPU's writes only after DMA_BUF_IOCTL_SYNC START|READ (an invalidate)"
    } else {
        "the GPU's write never showed: WRITE_DATA did not land (or landed elsewhere)"
    };
    out.push(format!("GPU -> CPU: {gpu_to_cpu}"));

    // 2. CPU -> GPU, without a clean.
    ram.words(A, &[SENTINEL]);
    ram.words(S, &[0x8765_4321]);
    ram.words(D, &[SENTINEL]);
    submit("2")?;
    let _ = sync(DMA_BUF_SYNC_READ);
    let d2 = read_word(&ram, D);
    out.push(format!("2 CPU writes S 0x87654321 with no clean, the GPU copies it to D: D reads {d2:#010x}"));
    out.push(format!(
        "CPU -> GPU: {}",
        match d2 {
            0x8765_4321 => "coherent: the GPU read the CPU's new value without a clean",
            0x1234_5678 => "NOT coherent: the GPU read the old value (the CPU's write was still in its cache)",
            _ => "unclear (the copy did not land)",
        }
    ));
    let mut l = BoListIn { operation: AMDGPU_BO_LIST_OP_DESTROY, list_handle, ..Default::default() };
    let _ = call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut l);
    for line in &out {
        log(1, &format!("gpu: coherence: {line}"));
    }
    Ok(out)
}

/// `gpuctl amdgpu --heap --cs-matrix`: which command submissions the kernel takes, for the S25 FE's
/// "Failed to initialize parser -22" (docs/devices/s25-fe.md, GPU bring-up). One IB of eight dwords (a PKT3 NOP,
/// which GFX and compute both run) in a two-page dma-heap buffer, submitted as each case of
/// {GFX, compute} x {no user fence, a user fence in that two-page buffer, a user fence in a one-page buffer}, and once
/// on compute with IB flag 0x8 (TC_WB_NOT_INVALIDATE, what the guest's radeonsi sets). Each line: the case and
/// "accepted, ran", "accepted, not done in 1 s" or "refused: why". Mainline amdgpu takes a user fence only in a
/// one-page BO (amdgpu_cs_p1_user_fence); a guest's fence lies in a multi-page RAM import. Heap only: importing a
/// udmabuf into the S25 FE's sgpu froze the phone (2026-12-10).
pub fn cs_matrix(dev: &dyn Dev, node: &str, heap: bool, log: LogFn) -> Result<Vec<String>, String> {
    const COMPUTE: u32 = 1;
    const TC_WB_NOT_INVALIDATE: u32 = 1 << 3;
    // PKT3 NOP: type 3, a body of 7 dwords (count 6), opcode 0x10.
    const PKT3_NOP: u32 = (3 << 30) | (6 << 16) | (0x10 << 8);
    if !heap {
        return Err(fail(log, "--cs-matrix", "needs --heap (a udmabuf import froze the S25 FE)"));
    }
    let ram = Ram::new(2 * PAGE, true).map_err(|e| fail(log, "the two-page buffer", e))?;
    let one = Ram::new(PAGE, true).map_err(|e| fail(log, "the one-page buffer", e))?;
    ram.words(0, &[PKT3_NOP, 0, 0, 0, 0, 0, 0, 0]);
    let fd = dev.open(node).map_err(|e| fail(log, node, e))?;
    let fd = fd.as_raw_fd();
    let big = prime_import(dev, fd, ram.fd.as_raw_fd()).map_err(|e| fail(log, "PRIME_FD_TO_HANDLE (two pages)", e))?;
    let small = prime_import(dev, fd, one.fd.as_raw_fd()).map_err(|e| fail(log, "PRIME_FD_TO_HANDLE (one page)", e))?;
    let mut d = InfoDevice::default();
    info(dev, fd, AMDGPU_INFO_DEV_INFO, [0; 4], &mut d).map_err(|e| fail(log, "AMDGPU_INFO_DEV_INFO", e))?;
    let va = gpu_va(&d, 2 * PAGE).ok_or_else(|| fail(log, "the GPU address range", "too small"))?;
    let mut m = GemVa {
        handle: big,
        operation: AMDGPU_VA_OP_MAP,
        flags: AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_WRITEABLE | AMDGPU_VM_PAGE_EXECUTABLE,
        va_address: va,
        map_size: 2 * PAGE,
        ..Default::default()
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_GEM_VA, &mut m).map_err(|e| fail(log, "GEM_VA", e))?;
    let mut c = Ctx { op: AMDGPU_CTX_OP_ALLOC_CTX, ..Default::default() };
    call(dev, fd, DRM_IOCTL_AMDGPU_CTX, &mut c).map_err(|e| fail(log, "AMDGPU_CTX alloc", e))?;
    let ctx = c.op;
    let mut entries =
        [BoListEntry { bo_handle: big, bo_priority: 0 }, BoListEntry { bo_handle: small, bo_priority: 0 }];
    let mut list = BoListIn {
        operation: AMDGPU_BO_LIST_OP_CREATE,
        list_handle: 0,
        bo_number: 2,
        bo_info_size: 8,
        bo_info_ptr: entries.as_mut_ptr() as u64,
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut list).map_err(|e| fail(log, "AMDGPU_BO_LIST", e))?;
    let list_handle = list.operation;
    // (engine, IB flags, the user fence: None, or its BO and offset, the case's name)
    type Case<'a> = (u32, u32, Option<(u32, u32)>, &'a str);
    let cases: [Case; 7] = [
        (AMDGPU_HW_IP_GFX, 0, None, "GFX, no user fence"),
        (COMPUTE, 0, None, "compute, no user fence"),
        (COMPUTE, TC_WB_NOT_INVALIDATE, None, "compute with IB flag 0x8, no user fence"),
        (AMDGPU_HW_IP_GFX, 0, Some((big, PAGE as u32)), "GFX, user fence in the two-page buffer"),
        (COMPUTE, 0, Some((big, PAGE as u32 + 8)), "compute, user fence in the two-page buffer"),
        (AMDGPU_HW_IP_GFX, 0, Some((small, 0)), "GFX, user fence in the one-page buffer"),
        (COMPUTE, 0, Some((small, 8)), "compute, user fence in the one-page buffer"),
    ];
    let mut lines = Vec::with_capacity(cases.len());
    for (ip, flags, fence, name) in cases {
        let ib = CsChunkIb { va_start: va, ib_bytes: 32, ip_type: ip, flags, ..Default::default() };
        let uf = fence.map(|(handle, offset)| CsChunkFence { handle, offset });
        let mut chunks =
            vec![CsChunk { chunk_id: AMDGPU_CHUNK_ID_IB, length_dw: 8, chunk_data: (&ib as *const CsChunkIb) as u64 }];
        if let Some(f) = &uf {
            chunks.push(CsChunk {
                chunk_id: AMDGPU_CHUNK_ID_FENCE,
                length_dw: 2,
                chunk_data: (f as *const CsChunkFence) as u64,
            });
        }
        let ptrs: Vec<u64> = chunks.iter().map(|ch| ch as *const CsChunk as u64).collect();
        let mut cs = Cs {
            ctx_id: ctx,
            bo_list_handle: list_handle,
            num_chunks: ptrs.len() as u32,
            flags: 0,
            chunks: ptrs.as_ptr() as u64,
        };
        let verdict = match call(dev, fd, DRM_IOCTL_AMDGPU_CS, &mut cs) {
            Err(e) => format!("refused: {e}"),
            Ok(()) => {
                let seq = (cs.ctx_id as u64) | (cs.bo_list_handle as u64) << 32;
                let deadline = xh_core::time::monotonic_ns() + 1_000_000_000;
                let mut w =
                    WaitCs { handle: seq, timeout: deadline, ip_type: ip, ip_instance: 0, ring: 0, ctx_id: ctx };
                match call(dev, fd, DRM_IOCTL_AMDGPU_WAIT_CS, &mut w) {
                    Ok(()) if w.handle == 0 => "accepted, ran".into(),
                    Ok(()) => "accepted, not done in 1 s".into(),
                    Err(e) => format!("accepted, WAIT_CS: {e}"),
                }
            }
        };
        lines.push(format!("cs-matrix: {name}: {verdict}"));
    }
    let mut l = BoListIn { operation: AMDGPU_BO_LIST_OP_DESTROY, list_handle, ..Default::default() };
    let _ = call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut l);
    Ok(lines)
}

/// `gpuctl amdgpu --userptr`: whether this kernel's amdgpu takes the guest's RAM as a memfd mapped in xnuhost, by
/// AMDGPU_GEM_USERPTR over xnuhost's own mapping, with no dma-buf at all (the S25 FE: a udmabuf import froze its sgpu,
/// and a dma-heap RAM puts every task's page map through Samsung's dma-buf tracker, docs/devices/s25-fe.md). One RAM
/// chunk's worth (4 MiB) of a memfd, every page touched, is made a userptr BO with each flag set in turn (writable:
/// VALIDATE|REGISTER, REGISTER, VALIDATE; then READONLY|VALIDATE); the first writable one is mapped readable,
/// writable and executable, and two IBs run as in [`coherence`]: WRITE_DATA and COPY_DATA, read by the CPU with no
/// maintenance (a userptr BO has no dma-buf to sync), then the CPU's new value copied by the GPU. Returns the verdict
/// lines; Err(the FAIL line), with the flag attempts in it when none was taken.
pub fn userptr(dev: &dyn Dev, node: &str, log: LogFn) -> Result<Vec<String>, String> {
    const SIZE: u64 = 4 << 20;
    const A: u64 = 1024;
    const S: u64 = 1088;
    const D: u64 = 1152;
    const GOOD: u32 = 0x600D_F00D;
    const SENTINEL: u32 = 0xDEAD_BEEF;
    let ram = Ram::new(SIZE, false).map_err(|e| fail(log, "the RAM", e))?;
    for off in (0..SIZE).step_by(4096) {
        ram.words(off, &[0]);
    }
    let fd = dev.open(node).map_err(|e| fail(log, node, e))?;
    let fd = fd.as_raw_fd();
    let mut out = Vec::new();
    let mut tried = Vec::new();
    let mut taken = None;
    for flags in [
        AMDGPU_GEM_USERPTR_VALIDATE | AMDGPU_GEM_USERPTR_REGISTER,
        AMDGPU_GEM_USERPTR_REGISTER,
        AMDGPU_GEM_USERPTR_VALIDATE,
        AMDGPU_GEM_USERPTR_READONLY | AMDGPU_GEM_USERPTR_VALIDATE,
    ] {
        let mut u = GemUserptr { addr: ram.ptr as u64, size: SIZE, flags, handle: 0 };
        let t0 = xh_core::time::monotonic_ns();
        let r = call(dev, fd, DRM_IOCTL_AMDGPU_GEM_USERPTR, &mut u);
        let us = (xh_core::time::monotonic_ns() - t0) / 1000;
        tried.push(format!(
            "flags 0x{flags:x}: {}",
            r.map_or_else(|e| e.to_string(), |_| format!("handle {} in {us} us", u.handle))
        ));
        if r.is_ok() {
            if flags & AMDGPU_GEM_USERPTR_READONLY == 0 && taken.is_none() {
                taken = Some((u.handle, flags));
            } else {
                gem_close(dev, fd, u.handle);
            }
        }
    }
    out.push(format!("GEM_USERPTR of a 4 MiB memfd mapping: {}", tried.join("; ")));
    let Some((handle, flags)) = taken else {
        return Err(fail(log, "GEM_USERPTR (writable)", tried.join("; ")));
    };
    let mut d = InfoDevice::default();
    info(dev, fd, AMDGPU_INFO_DEV_INFO, [0; 4], &mut d).map_err(|e| fail(log, "AMDGPU_INFO_DEV_INFO", e))?;
    let va = gpu_va(&d, 2 * SIZE).ok_or_else(|| fail(log, "the GPU address range", "too small"))?;
    let mut m = GemVa {
        handle,
        operation: AMDGPU_VA_OP_MAP,
        flags: AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_WRITEABLE | AMDGPU_VM_PAGE_EXECUTABLE,
        va_address: va,
        map_size: SIZE,
        ..Default::default()
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_GEM_VA, &mut m).map_err(|e| fail(log, "GEM_VA of the userptr BO", e))?;
    let mut c = Ctx { op: AMDGPU_CTX_OP_ALLOC_CTX, ..Default::default() };
    call(dev, fd, DRM_IOCTL_AMDGPU_CTX, &mut c).map_err(|e| fail(log, "AMDGPU_CTX alloc", e))?;
    let ctx = c.op;
    let mut entry = BoListEntry { bo_handle: handle, bo_priority: 0 };
    let mut list = BoListIn {
        operation: AMDGPU_BO_LIST_OP_CREATE,
        list_handle: 0,
        bo_number: 1,
        bo_info_size: 8,
        bo_info_ptr: (&mut entry as *mut BoListEntry) as u64,
    };
    call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut list).map_err(|e| fail(log, "AMDGPU_BO_LIST", e))?;
    let list_handle = list.operation;
    let (a, s, dst) = (va + A, va + S, va + D);
    let mut ib = vec![
        pkt3(PKT3_WRITE_DATA, 4),
        DST_MEM_CONFIRM,
        a as u32,
        (a >> 32) as u32,
        GOOD,
        pkt3(PKT3_COPY_DATA, 5),
        SRC_MEM | DST_MEM_CONFIRM,
        s as u32,
        (s >> 32) as u32,
        dst as u32,
        (dst >> 32) as u32,
    ];
    ib.resize(16, NOP);
    let submit_list = |what: &str, ib: &[u32], list_handle: u32| -> Result<u64, String> {
        let chunk_ib = CsChunkIb {
            va_start: va,
            ib_bytes: (ib.len() * 4) as u32,
            ip_type: AMDGPU_HW_IP_GFX,
            ..Default::default()
        };
        let chunk =
            CsChunk { chunk_id: AMDGPU_CHUNK_ID_IB, length_dw: 8, chunk_data: (&chunk_ib as *const CsChunkIb) as u64 };
        let ptr = (&chunk as *const CsChunk) as u64;
        let mut cs = Cs {
            ctx_id: ctx,
            bo_list_handle: list_handle,
            num_chunks: 1,
            flags: 0,
            chunks: (&ptr as *const u64) as u64,
        };
        let t0 = xh_core::time::monotonic_ns();
        call(dev, fd, DRM_IOCTL_AMDGPU_CS, &mut cs).map_err(|e| fail(log, &format!("AMDGPU_CS ({what})"), e))?;
        let us = (xh_core::time::monotonic_ns() - t0) / 1000;
        let seq = (cs.ctx_id as u64) | (cs.bo_list_handle as u64) << 32;
        let deadline = xh_core::time::monotonic_ns() + 1_000_000_000;
        let mut w =
            WaitCs { handle: seq, timeout: deadline, ip_type: AMDGPU_HW_IP_GFX, ip_instance: 0, ring: 0, ctx_id: ctx };
        call(dev, fd, DRM_IOCTL_AMDGPU_WAIT_CS, &mut w).map_err(|e| fail(log, &format!("WAIT_CS ({what})"), e))?;
        if w.handle != 0 {
            return Err(fail(log, &format!("WAIT_CS ({what})"), "the GPU did not finish it in 1 s"));
        }
        Ok(us)
    };
    let submit = |what: &str| submit_list(what, &ib, list_handle);
    ram.words(0, &ib);
    ram.words(A, &[SENTINEL]);
    ram.words(S, &[0x1234_5678]);
    ram.words(D, &[SENTINEL]);
    let us1 = submit("1")?;
    let (a1, d1) = (read_word(&ram, A), read_word(&ram, D));
    out.push(format!(
        "1 (BO flags 0x{flags:x}, CS {us1} us) GPU writes: the CPU reads A {a1:#010x} D {d1:#010x} (want A {GOOD:#010x} D \
         0x12345678)"
    ));
    ram.words(A, &[SENTINEL]);
    ram.words(S, &[0x8765_4321]);
    ram.words(D, &[SENTINEL]);
    let us2 = submit("2")?;
    let (a2, d2) = (read_word(&ram, A), read_word(&ram, D));
    out.push(format!(
        "2 (CS {us2} us) CPU writes S 0x87654321, the GPU copies it: A {a2:#010x} D {d2:#010x} (want A {GOOD:#010x} D \
         0x87654321)"
    ));
    // 3: a window (gpu-userptr's blob windows): 16 pages of the memfd mapped in reverse order into a fresh range, so 16
    // mappings as a blob's scattered guest pages are, and one userptr BO over the range. The GPU writes window pages,
    // the CPU reads the memfd's own pages through the first mapping.
    let w3 = window_check(dev, fd, &ram, handle, va + SIZE, &submit_list).unwrap_or_else(|e| format!("3 window: {e}"));
    let ok3 = w3.ends_with("WORKS");
    out.push(w3);
    let ok = a1 == GOOD && d1 == 0x1234_5678 && a2 == GOOD && d2 == 0x8765_4321 && ok3;
    out.push(format!(
        "userptr: {}",
        if ok {
            "WORKS: the GPU reads and writes the memfd's pages through a userptr BO, coherent both ways with no maintenance"
        } else {
            "does NOT work as the RAM: the values above are wrong"
        }
    ));
    let mut l = BoListIn { operation: AMDGPU_BO_LIST_OP_DESTROY, list_handle, ..Default::default() };
    let _ = call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut l);
    gem_close(dev, fd, handle);
    for line in &out {
        log(1, &format!("gpu: userptr: {line}"));
    }
    if ok {
        Ok(out)
    } else {
        Err(fail(log, "userptr", out.join(" | ")))
    }
}

/// `userptr`'s check 3: one userptr BO over a window of 16 mappings of `ram`'s file pages 512..527 in reverse order,
/// mapped at GPU address `wva`; an IB in `ram`'s BO `handle` writes window pages 0, 7 and 15.
fn window_check(
    dev: &dyn Dev,
    fd: RawFd,
    ram: &Ram,
    handle: u32,
    wva: u64,
    submit: &dyn Fn(&str, &[u32], u32) -> Result<u64, String>,
) -> Result<String, String> {
    const PAGES: u64 = 16;
    const FIRST: u64 = 512;
    const GOOD: u32 = 0x600D_F00D;
    let bytes = (PAGES * 4096) as usize;
    let os = |what: &str| format!("{what}: {}", xh_core::sys::error_text(&std::io::Error::last_os_error()));
    // SAFETY: a fresh reservation, ours; each page below is mapped over it with MAP_FIXED; unmapped at the end.
    let win = unsafe {
        libc::mmap(std::ptr::null_mut(), bytes, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0)
    };
    if win == libc::MAP_FAILED {
        return Err(os("reserve"));
    }
    let unmap = || {
        // SAFETY: the reservation made above.
        unsafe { libc::munmap(win, bytes) };
    };
    for i in 0..PAGES {
        let file_page = FIRST + PAGES - 1 - i;
        // SAFETY: page i of our reservation, replaced by a shared map of ram's file page.
        let p = unsafe {
            libc::mmap(
                win.cast::<u8>().add((i * 4096) as usize).cast(),
                4096,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED | libc::MAP_FIXED,
                ram.fd.as_raw_fd(),
                (file_page * 4096) as libc::off_t,
            )
        };
        if p == libc::MAP_FAILED {
            let e = os("mmap");
            unmap();
            return Err(e);
        }
    }
    let mut u = GemUserptr {
        addr: win as u64,
        size: bytes as u64,
        flags: AMDGPU_GEM_USERPTR_VALIDATE | AMDGPU_GEM_USERPTR_REGISTER,
        handle: 0,
    };
    if let Err(e) = call(dev, fd, DRM_IOCTL_AMDGPU_GEM_USERPTR, &mut u) {
        unmap();
        return Err(format!("GEM_USERPTR over 16 mappings: {e}"));
    }
    let r = (|| {
        let mut m = GemVa {
            handle: u.handle,
            operation: AMDGPU_VA_OP_MAP,
            flags: AMDGPU_VM_PAGE_READABLE | AMDGPU_VM_PAGE_WRITEABLE,
            va_address: wva,
            map_size: bytes as u64,
            ..Default::default()
        };
        call(dev, fd, DRM_IOCTL_AMDGPU_GEM_VA, &mut m).map_err(|e| format!("GEM_VA: {e}"))?;
        let mut entries =
            [BoListEntry { bo_handle: handle, bo_priority: 0 }, BoListEntry { bo_handle: u.handle, bo_priority: 0 }];
        let mut l = BoListIn {
            operation: AMDGPU_BO_LIST_OP_CREATE,
            list_handle: 0,
            bo_number: 2,
            bo_info_size: 8,
            bo_info_ptr: entries.as_mut_ptr() as u64,
        };
        call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut l).map_err(|e| format!("BO list: {e}"))?;
        let lh = l.operation;
        let ks = [0u64, 7, 15];
        let mut ib = Vec::new();
        for k in ks {
            let at = wva + k * 4096 + 16;
            ib.extend([pkt3(PKT3_WRITE_DATA, 4), DST_MEM_CONFIRM, at as u32, (at >> 32) as u32, GOOD + k as u32]);
        }
        ib.resize(16, NOP);
        let file_off = |k: u64| (FIRST + PAGES - 1 - k) * 4096 + 16;
        for k in ks {
            ram.words(file_off(k), &[0xDEAD_BEEF]);
        }
        ram.words(0, &ib);
        let sent = submit("3", &ib, lh);
        let mut d = BoListIn { operation: AMDGPU_BO_LIST_OP_DESTROY, list_handle: lh, ..Default::default() };
        let _ = call(dev, fd, DRM_IOCTL_AMDGPU_BO_LIST, &mut d);
        let us = sent?;
        let got: Vec<u32> = ks.iter().map(|&k| read_word(ram, file_off(k))).collect();
        let good = got == ks.map(|k| GOOD + k as u32);
        Ok(format!(
            "3 window (CS {us} us): one userptr BO over 16 mappings of the memfd's pages in reverse order; the GPU wrote \
             window pages 0, 7, 15 and the CPU reads file pages 527, 520, 512: {got:#010x?}: {}",
            if good { "WORKS" } else { "WRONG" }
        ))
    })();
    gem_close(dev, fd, u.handle);
    unmap();
    r
}
