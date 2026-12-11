// SPDX-License-Identifier: MIT
//! The host's user fence pages. The kernel takes a CS_SUBMIT's user fence only in a BO of exactly one page
//! (amdgpu_cs_p1_user_fence: `size != PAGE_SIZE` is -EINVAL, "Failed to initialize parser -22"; the S25 FE's sgpu
//! keeps the rule, `gpuctl amdgpu --heap --cs-matrix`, docs/devices/s25-fe.md). With ram-heap=1 the guest's fence page
//! lies in a RAM chunk's import of many pages, and it cannot become a one-page GEM object of its own: the RAM is
//! dma-heap buffers (no sub-range export), a udmabuf import froze the S25 FE, and a userptr BO is refused as a user
//! fence too. So each guest fence page gets a host page: one page of DMA-able memory the renderer owns, imported into
//! the context, which the kernel's submissions name instead, at the same offset in the page. The kernel writes each
//! finished submission's sequence number there; `mirror` copies every slot a submission named into the guest's page,
//! never backwards. The guest's radeonsi reads the user fence only as a fast path (amdgpu_fence_wait: below the
//! fence's sequence number it waits on its syncobj), so a copy that comes later costs only that fast path. The
//! renderer mirrors after each CS_SUBMIT, after a CS_QUERY_FENCE_STATUS the kernel answered done, and in the fence
//! thread before a virtio fence retires (fences.rs), so the guest sees its fences done when it is told its work is.
use std::collections::HashMap;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::sync::Mutex;
use xh_core::thread::lock;

use crate::gpu3d::Errno;

/// The kernel's page, and so the size a user fence BO must have.
pub const PAGE_BYTES: u64 = 4096;

/// One page of a file, mapped shared, read and write.
struct Map(*mut u8);

// SAFETY: the mapping is plain shared memory; every access goes through volatile 8-byte reads and writes.
unsafe impl Send for Map {}

impl Map {
    fn new(fd: RawFd, offset: u64) -> Result<Map, Errno> {
        // SAFETY: a shared map of one page of the caller's file, unmapped in Drop.
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                PAGE_BYTES as usize,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                offset as libc::off_t,
            )
        };
        if p == libc::MAP_FAILED {
            return Err(Errno::last());
        }
        Ok(Map(p.cast()))
    }

    fn read(&self, slot: u32) -> u64 {
        // SAFETY: an 8-byte-aligned slot inside the page (Page::add checks it).
        unsafe { std::ptr::read_volatile(self.0.add(slot as usize).cast::<u64>()) }
    }

    fn write(&self, slot: u32, v: u64) {
        // SAFETY: as read.
        unsafe { std::ptr::write_volatile(self.0.add(slot as usize).cast::<u64>(), v) }
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        // SAFETY: our mapping, one page.
        unsafe { libc::munmap(self.0.cast(), PAGE_BYTES as usize) };
    }
}

/// A guest fence page and the host page that stands for it.
struct Page {
    host: Map,
    guest: Map,
    /// the host page's GEM handle in the context's DRM file (closed with the file)
    handle: u32,
    /// the offsets in the page a submission named
    slots: Vec<u32>,
    _buf: OwnedFd,
}

/// One context's host fence pages, by the guest page they stand for.
#[derive(Default)]
pub struct Pages {
    pages: Mutex<HashMap<u64, Page>>,
}

impl Pages {
    /// The host page for the guest's page `key`, made with `make` the first time (the page's dma-buf, the guest's page
    /// as a file and its offset there, the host page's GEM handle), and `slot` recorded as one to mirror. Returns the
    /// host page's handle and whether it was made now.
    pub fn get(
        &self,
        key: u64,
        slot: u32,
        make: impl FnOnce() -> Result<(OwnedFd, RawFd, u64, u32), Errno>,
    ) -> Result<(u32, bool), Errno> {
        if !slot.is_multiple_of(8) || u64::from(slot) + 8 > PAGE_BYTES {
            return Err(Errno(libc::EINVAL));
        }
        let mut g = lock(&self.pages);
        let made = !g.contains_key(&key);
        if made {
            let (buf, guest_fd, guest_off, handle) = make()?;
            let host = Map::new(buf.as_raw_fd(), 0)?;
            let guest = Map::new(guest_fd, guest_off)?;
            for s in (0..PAGE_BYTES as u32).step_by(8) {
                host.write(s, 0);
            }
            g.insert(key, Page { host, guest, handle, slots: Vec::new(), _buf: buf });
        }
        let p = g.get_mut(&key).expect("the page");
        if !p.slots.contains(&slot) {
            p.slots.push(slot);
        }
        Ok((p.handle, made))
    }

    /// Copies each slot's sequence number from the host page into the guest's, where it is newer.
    pub fn mirror(&self) {
        for p in lock(&self.pages).values() {
            for &s in &p.slots {
                let v = p.host.read(s);
                if v > p.guest.read(s) {
                    p.guest.write(s, v);
                }
            }
        }
    }
}
