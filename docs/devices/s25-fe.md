# Galaxy S25 FE (SM-S731B)

> **Verified release:** v0.1.74 boots iOS 27.2.1 (24B156) to the Lock Screen in 2D and returns to One UI in place. Metal composition is experimental.

Marks: `[F]` observed on the phone or confirmed in source, `[I]` inferred, `[U]` unverified.

## Facts read on the phone (2026-12-10)

Read on an SM-S731B with `oneios-tool phone status`, `phone hw` and `phone cpu`, plus a few named sysfs reads over
`adb shell su -c`. Root was KernelSU on a locked bootloader (verified boot green).

| What | Value |
|---|---|
| Model, codename | `SM-S731B`, `r13s` `[F]` |
| Firmware, kernel | `S731BXXU9CZIF`, Android 17, `6.1.162-android14-11` `[F]` |
| SoC | `ro.soc.model` `s5e9945`, `ro.board.platform` `erd9945` `[F]`. [Samsung SM-S731B specification](https://www.samsung.com/uk/smartphones/galaxy-s/galaxy-s25-fe-jetblack-256gb-sm-s731bzkgeub/) names Exynos 2400. |
| CPU | 10 cores, all online: cpu0-3 Cortex-A520 (capacity 253, to 1959 MHz), cpu4-6 Cortex-A720 (653, to 2592 MHz), cpu7-8 Cortex-A720 (730, to 2900 MHz), cpu9 Cortex-X4 (`0xd82`, 1024, to 3207 MHz) `[F]`. Features include `paca`/`pacg`, `sve2`, `bti` `[F]`, so `non-pac-emu=auto` stays off |
| RAM | `MemTotal 7377324 kB` `[F]` |
| GPU | No KGSL. Xclipse 940 on the `sgpu` module; `/dev/dri/card0`, `renderD128`, `renderD129` `[F]`. `/dev/udmabuf` and `/dev/dma_heap/system` present `[F]` |
| Panel | `card1-DSI-1` (exynos_drm, not card0): `1080x2340@120hs`, `1080x2340@60hs`, `1080x2340@60phs` `[F]`; backlight `panel`, `max_brightness` 9180 `[F]` |
| Input | `sec_touchscreen` (event6), `gpio_keys_flex` (event0) and `s2mps27-power-keys_flex` (event1) for the side keys, `sec_vibrator_inputff` (event5, force feedback) `[F]` |
| Kernel options | `CONFIG_KVM=y`, `CONFIG_UDMABUF=y`, `CONFIG_SECCOMP=y`, `CONFIG_USERFAULTFD=y` `[F]`; `/dev/kvm` present, no `/dev/gunyah` `[F]` |

The baseline's `drm.txt` is blank because `phone hw` reads `card0-DSI-1` only; the panel is on `card1`.
`phone cpu` printed cpu0-7 only, though all ten are online and in `/sys` `[F]`.

## The host row

`runtime/bridges/hw/host_device.rs` (the source of truth), its mirror in
`tools/oneios-tool/crates/oneios-phone/src/host.rs`, `devices.json`, and the record
`profiles/host-galaxy-s25-fe-s5e9945.toml`.

- A `STRICT` row (as the S22+'s): matched only when model prefix `SM-S731`, codename `r13s` and SoC `s5e9945` all
  agree. The Exynos Galaxy S24 / S24+ (`e1s` / `e2s`) use the same `s5e9945` / `erd9945`; tests pin both as unknown.
  The SoC is listed because the OneOS app offers iOS only on a `devices.json` row whose model and SoC both match
  (`OneiosSystem.hostDeviceFor`).
- `gpu=2d` `[F]`: the release uses CPU composition. See [GPU bring-up](#gpu-bring-up) for the experimental Metal results.
- `width=720`, `height=1560`, `scale=2`, and `hz=60` set the guest mode. The host scales it to the 1080×2340 panel. `panel-fallback=1080x2340@120` applies when mode discovery fails. `[F]`
- `return-graceful-ms=4000`, `astc=0`: as the other 2D rows.
- `gpu-userptr=1` `[F]`: the guest's RAM is a memfd, and in a 3D session the amdgpu renderer makes each blob one
  userptr BO over a window of the blob's own pages ([gpu.md](../gpu.md#galaxy-s25-fe-xclipse-940)). Neither a udmabuf (an import
  into `sgpu` blocked and froze the phone) nor dma-heap RAM (`ram-heap=1`, the row from 2026-12-10 to 2026-12-12; see
  [Heat and boot time](#heat-and-boot-time)).
- `ram-split=1`: the memfd RAM is one memfd per 4 MiB chunk, so the tasks' maps do not all queue on one file's
  mapping lock ([Heat and boot time](#heat-and-boot-time)).
- Haptics: the default evdev search, since `sec_vibrator_inputff` is a force-feedback device `[F]`.
- The row requests `oneios-fault-run=1 oneios-page-runs=1` (hosted 0135). The pinned 529782de4370 kernel
  ignores both and maps on demand. The old eight-page speculative window is off in either case.
  The new kernel reverses descending physical runs within CPU free-page refills and maps neighbours only
  when the faulting page and its neighbours fit one equally protected range in one RAM file.
- [F] At 30–60 s in B1, 975,261 demand maps had 1,933,457 additional neighbour maps with
  `oneios-fault-around=8`. At about 90 s, 222 live tasks coincided with 1041 MiB SUnreclaim and 441 MiB
  PageTables. After 96 trims those fell to 1001 and 281 MiB. Earlier 2048 MiB sessions without fault-around
  had 803–816 MiB SUnreclaim at 218 tasks. Builds and workloads differ.
  B1 reached the first frame with content 80.3 s after RAM selection. The preceding and following 30 s
  thermal samples showed 415% and 407% system CPU. The 90 s memory sample had 1923 MiB available.
  First content and a responsive Lock Screen are separate milestones.
- [U] Compare at similar task counts and boot milestones. Check `memory: host slab` active objects and allocated
  MiB before and after trim, PageTables, MemAvailable, `0135 totals`, queue joins, fault count and latency,
  system CPU, battery and SoC temperatures, time to Lock Screen, touch response and Return to One UI.
  See [booter §2.6](../booter.md) for counter meanings. No higher RAM default until verified.
- The RAM headroom stays the default 1536 MiB (iOS gets about 2304 MiB). `[F]` With `ram-session-reserve=1280M`
  (2026-12-13 evening) iOS got 2816 MiB (MemAvailable was 5427 MiB at the switch), and the phone rebooted about 100 s
  into the boot, with no return: host MemAvailable fell 2825 -> 2503 -> 1681 -> 1252 MiB in 90 s while the host's
  unreclaimable slab grew 374 -> 1214 MiB and page tables 43 -> 515 MiB for 249 iOS tasks
  (`out/s25-fe-b2-logs/`). Combined system-wide growth was 1312 MiB at boot, above the 850 MiB `ram=auto` assumes; with
  2304 MiB the same boot settled at 1858 MiB available. What is not iOS's either: Android's userspace holds about
  340 MiB (zygote is stopped in every session), the rest is kernel memory (slab, vmalloc, Samsung's RBIN 400 MiB, CMA
  380 MiB) that no service stop frees.
- `ONEIOS_CPU_FAST_FIRST=1` selects fast-first vCPU placement. `[F]`
- `takeover: false`.

An earlier unbooted S25 FE row is in the fork `i72882055-beep/OneiOS` (`d18be2a`, `OneiOS docs/forks.md`); this row
starts from the same idea (hosted, 2D, 1080x2340@120) and adds the phone's measured facts and the tighter match.

## Verified on the phone

- `[F]` The published v0.1.74 runtime reached the iOS 27.2.1 Lock Screen with the CFMS stand-in active (195 posts in 10 seconds) and returned to One UI in place. See [release verification](../releases.md#obviouslydarwin-releases).
- `[F]` A runtime built from this repository (`oneios-tool build runtime`, NDK 28.2) picks this row on the
  SM-S731B: `xnuhost --host-info` prints `device=galaxy-s25-fe takeover=no (matched by ro.product.model=SM-S731B)`
  (2026-12-10). This check identifies the host row without starting a session.
- `[F]` The OneOS app (in-tree at `app/` on `main`) shows the "iOS 27" card on this phone, offered by this row in
  `devices.json` fetched from this repository's `main`.
- `[F]` The app's "Make iOS image" made an iOS 27.2.1 (`24B156`) image set on this phone (18.3 GB, 2026-12-10), with
  OneiOS runtime 0.1.72 staged; obviouslydarwin `v0.1.73` carries the same iOS kernels, so the set fits it.
- `[F]` With runtime 0.1.73, two logged sessions reached the first frame with content 83 and 81 seconds after
  `xnuhost` started. That marker can be the Apple logo. The longer session logged SpringBoard and backboardd,
  touch HID reports, power and volume events going to iOS, speaker periods, and an iOS battery power source.
- `[F]` On the test boot with OneOS 0.5.156, the rebuilt boot screen posted in 490 ms and the lock screen was seen
  on the panel. USB ADB to the Android host stayed online after `system_server` stopped. A `phone return` request
  restored One UI in place in 58 seconds, with the same boot ID and KernelSU root still available.
- `[F]` Holding Volume Up + Volume Down for about 3 seconds ended a Metal session and restored One UI in place
  (2026-12-12, runtime `0.1.74-uf1`), with USB adb back afterwards.

## Display: the 5-second SurfaceFlinger stall (fixed)

- `[F]` Cause: Samsung's SurfaceFlinger (its GPIS client) looks up `CustomFrequencyManagerService` (CFMS), which only
  One UI's `system_server` registers. Once the switch stops the framework, every lookup waits libbinder's full 5 s
  and SurfaceFlinger stalls with it. The display helper then waited up to 5.01 s for each buffer (mean buffer wait
  4,999 ms, about two posts per 10 s) and its AHardwareBuffer presenter timed out. Switching to
  `display-present=window` or forcing Android GPU composition did not help: both still go through SurfaceFlinger.
- Fix: the display helper registers a CFMS stand-in on One UI's servicemanager when the name is missing
  (`runtime/display/src/cfms.rs`). It answers every call at once with "no boost", the same answer OneOS's
  `OneOSCfmsStub` gives its Android guests. The helper's exit removes it, before One UI's framework starts again.
- `[F]` Verified with runtime 0.1.73 plus the new helper (2026-12-10): `CFMS stand-in: registered`, the
  AHardwareBuffer presenter came up without a timeout, and under touch load the helper posted 44 to 96 frames per 10 s
  with a 0.1 ms mean buffer wait and posts of 3.8 ms at most. `phone return` restored One UI in place in 53 s, with
  KernelSU root and USB adb still available.
- The remaining limit is the guest's own frame rate under CPU composition (see GPU bring-up below).
- Direct KMS scanout (`display=drm`) bypasses SurfaceFlinger entirely. Card discovery finds the connected panel on
  `/dev/dri/card1`; that path is not yet tested on this phone `[U]`.

## GPU bring-up

Default sessions run `gpu=2d` (CPU composition). Where the GPU path stands, from the host up:

- `[F]` The GPU: kernel module `sgpu`, DRM driver `amdgpu` 3.42.0, family 147, device `0x73a0`, external revision
  `0x02600200`, GFX version 10.0 as the driver reports it, `GB_ADDR_CONFIG=0x142`, seven rings
  (`gpuctl amdgpu-info` on `renderD128`). The kernel's `gpu_model` names Xclipse 940. The A56 reuses device ID
  `0x73a0` with another external revision.
- `[F]` Transport: `gpuctl amdgpu --heap` imports and maps a system DMA-heap buffer, runs a GFX no-op and waits for it;
  through the native-context renderer the virtio fence retires in about 260-430 µs.
- `[F]` Coherence: `gpuctl amdgpu --heap --coherence` (2026-12-10) shows the GPU and the CPU coherent both ways on
  system DMA-heap memory, the memory of a `ram-heap=1` session: a GPU `WRITE_DATA` is visible to the CPU, and a
  CPU write is visible to a GPU `COPY_DATA`, with no `DMA_BUF_IOCTL_SYNC`. Cache maintenance is not what blank Metal
  frames need.
- `[F]` udmabuf is unusable and dangerous: importing a udmabuf into `sgpu` (`gpuctl amdgpu` without `--heap`)
  blocks forever in `drm_gem_prime_fd_to_handle`, and the phone froze some minutes later and had to be restarted
  (2026-12-10). Never run `gpuctl amdgpu` without `--heap` on this phone. Sessions use the DMA heap (`ram-heap=1`).
- The guest's Metal: Mesa patch `0008-amdgpu-xclipse940.patch` accepts DRM 3.42 for this GPU over virtio and gives
  the address library Van Gogh's GFX10.3 rules. Patch 0009 selects the
  [MGFX2 graphics path](../gpu.md#xclipse-940-graphics-state) on the 940. An experimental `24B156` build of the Radeon Metal plug-in
  (`oneios-tool build guest radeon --build 24B156`) is not in releases.
- `[F]` Metal boot, system UI on the CPU (`gpu=3d ram-heap=1`, that plug-in merged into the boot add-on with
  `oneios-tool ios addon --merge`, staged with `phone addon`, 2026-12-10): xnuhost picks AMDGPU
  (`oneios-gpu-amd=1`), iOS publishes the accelerator, and `cameracaptured` opens a Metal device on radeonsi
  (`screen Samsung Xclipse 940 (73a0) (radeonsi, rembrandt ...)` since 2026-12-11; the name alone does not
  identify the shader encoding). No GPU fault or reset. Two compute pipelines are refused (`DeepZoomStandardTile`,
  `VCPRender`). The lock screen shows as in 2D.
- `[F]` Metal boot, compositor on Metal (the same plus `boot-args-add=oneios-gpu-amd-cpu=`): backboardd,
  SpringBoard, chronod and the posters open Metal devices (backboardd 36 MiB of GPU buffers). With runtime
  `0.1.74-uf1`, patch 0009 and the plug-in of commit `981f8e6` or later, backboardd's first Metal-composited frame
  reaches the panel about 4 minutes after the switch (the last result below). Earlier builds stopped at step 10, for
  the reasons recorded below in order. Build the
  combined add-on with `oneios-tool ios addon OUT --merge <runtime kernel/gpuaddon> --metal OneiOSRadeonMetal.bundle`.
  The following results distinguish earlier failures from the current blocker.
  - Fixed: SpringBoard aborted on every launch in `+[MTLLoader sliceIDForDevice:legacyDriverVersion:airntDriverVersion:]`
    (line 700, from `+[_MTLBinaryArchive deserializeBinaryArchiveHeader:...]`): iOS 27 asks the device for
    `-targetDeviceArchitecture` and reports a failure on nil, which is `_MTLDevice`'s own answer. The plug-in now
    answers it as Apple's AGX driver does, but with `CPU_TYPE_AMDGPU` and subtype 0, so no Apple-GPU archive slice
    matches. Booted: one SpringBoard for the whole boot.
  - Fixed: SpringBoard's drawables are `MTLPixelFormatBGR10A2Unorm` (94), which the AIR library refused
    (`E SURF no drawable`). They are served as Gallium `B10G10R10A2_UNORM` (blue in bits 0-9, CoreVideo `l10r`).
    `[F]` Booted 2026-12-11: no `SURF` line in the session, and SpringBoard submits GPU work.
  - `[F]` Before the one-page fence fix, compute submissions were refused by the phone's kernel. The rings are `GFXx4 COMPUTEx3` (virtio rings
    1-4 GFX, 5-7 compute). The kernel logs `[drm:amdgpu_cs_ioctl [sgpu]] *ERROR* Failed to initialize parser -22!`
    for each, so `sgpu` rejects the command stream while parsing its chunks (`amdgpu_cs_pass1`), before anything
    reaches the GPU. Two boots on 2026-12-11: 18 submissions accepted and 34 refused (runtime 0.1.74), then 2
    accepted and 9 refused (0.1.74 plus the chunk log, `0.1.74-cslog1`). Every refused one is on ring 5, the first
    compute ring, from backboardd and SpringBoard, and carries the same chunks (xnuhost's failure line lists them):
    the BO list (about 100-420 BOs), a user fence in a GEM object of the shared RAM import (a 4 MiB chunk with
    `ram-heap=1`), one compute IB (`ip_type 1`, `ip_instance 0`, `ring 0`, flags `0x8` =
    `AMDGPU_IB_FLAG_TC_WB_NOT_INVALIDATE`, 224 bytes) and xnuhost's syncobj. Which engine the accepted ones used
    is not logged.
  - `[F]` Cause: the user fence's BO. `gpuctl amdgpu --heap --cs-matrix` (2026-12-11, on the phone without a
    session) submits a NOP IB on GFX and on compute: both run without a user fence, compute also with flag `0x8`,
    and both run with a user fence in a one-page dma-heap buffer; both are refused (`Invalid argument`, and dmesg's
    `Failed to initialize parser -22`) with the fence in a two-page buffer. So `sgpu` keeps mainline amdgpu's rule
    (`amdgpu_cs_p1_user_fence`: the fence BO must be exactly one page, and not a userptr BO), compute queues work,
    and with `ram-heap=1` every guest submission that carries a user fence is refused: the guest's fence page lies
    in a 4 MiB RAM-chunk import. The guest's radeonsi sends one with every GFX, compute and SDMA submission.
  - `[I]` The guest's fence page cannot be handed over as its own one-page GEM object: the RAM is one dma-heap
    buffer (no sub-range export), a udmabuf import froze this phone, and a userptr BO is refused as a user fence.
    radeonsi only reads the user fence as a fast path (`amdgpu_fence_wait`: a value below the fence's sequence
    falls back to its syncobj wait), so a host-owned one-page fence BO whose values xnuhost copies into the guest's
    fence page is enough for correctness; until a copy lands, zero-timeout checks report "busy".
  - Fixed: xnuhost serves each guest fence page that lies in a multi-page shared import with a one-page dma-heap
    BO of its own (`runtime/xnuhost/src/gpu3d_amdgpu/userfence.rs`), names it in the submission at the guest's
    offset in the page and in the BO list, and copies each used slot's sequence number into the guest's page, never
    backwards: after each CS_SUBMIT, after a CS_QUERY_FENCE_STATUS the kernel answered done, and in the fence thread
    before a virtio fence retires. The log says `the guest's user fence page (RAM chunk N +0x...) is served by a
    one-page host BO` once per page. `[F]` Booted 2026-12-11 (runtime `0.1.74-uf1`: 0.1.74 plus this alone): 3 guest
    fence pages served (backboardd 1, SpringBoard 2), 0 submissions refused, fences retired in 14 us on average, no
    GPU fault, reset or timeout in the kernel log. The boot still stops at step 10 with no frame.
  - `[F]` Before the frontend fixes, AIR refused SpringBoard's render pipelines (`userland/metal-amd/air`), so it
    drew nothing (`E PSO this render pipeline is refused`, iOS's log, 2026-12-11):
    - "interface: an inline sampler whose state is not a constant" (most of them; also `cameracaptured`'s
      `resampleDisparity` compute pipeline);
    - "instruction: a phi of pointers whose operand comes in over a loop edge, so which resource it is depends on
      the iteration" (one).
    `cameracaptured`'s `DeepZoomStandardTile` and `VCPRender` stay refused as before.
  - Fixed in the frontend (`air_to_nir.c`) and verified on the phone:
    - The samplers: iOS 27's compiler writes every `constexpr sampler` in AIR 2.6's two-word form,
      `[2 x i64] [state, bias]`, where the iOS 16 corpus the frontend was first checked on had only the one-word
      `i64`. The first word has the one-word layout (all 143 of QuartzCore's decode to the header's defaults:
      lod range [0, 65504], compare `never`); the second, a LOD bias, is 0 in all of them, and a non-zero one is
      refused by name. `air2nir --report` over the AIR slice of QuartzCore's `default.metallib` (from
      `systemos.img` with `oneios-tool image apfs-copy`; the file is fat, AIR64 plus an Apple GPU slice):
      101 of 249 functions translated before, 177 after, none crashed.
    - The pointer phi: `path_distance_vertex`/`_fragment` are RenderBox's (SwiftUI's renderer, in the OS
      cryptex, not on the host), specialised by Metal with function constants. A pointer phi whose operands
      name one memory resource at different byte offsets (a pointer stepped through a loop) now carries the
      offset in a register like a value phi; each back-edge operand is checked to name the same resource once
      it is translated. Textures, samplers, function constants and argument buffers stay refused.
      `air/tests/ptrloop.ll` covers it in `host-test.sh` (needs `llvm-as`, Fedora's `llvm`).
  - `[F]` Booted 2026-12-11 with those two (runtime `0.1.74-uf1`, add-on rebuilt): SpringBoard's sampler and
    loop-edge refusals are gone; 4 of its 10 pipelines compiled (`plane_color`, `filter_blur`), and the next
    refusals in the same shaders showed: RenderBox's `uber` (CoreAnimation's main shader, 4 pipelines) "a phi of
    a struct", and `path_distance` "a phi of pointers one of whose operands is itself a pointer chosen at run
    time". Still step 10. The plug-in writes a refused pipeline's AIR to `/var/mobile/tmp/redwood-glir-PID-*.bin`;
    the runtime's own `oneios-tool image apfs-copy --newest STAGE/data/data.img /mobile/tmp/... OUT`, run on the
    phone as root, copies one out of the live Data store without pulling it.
  - Fixed from that AIR and verified on the phone: `uber_vertex` and `uber_fragment` both translate
    (4530 and 15782 NIR instructions). What it took, in order: a phi of a struct or array (a register per
    member); a struct or array argument passed by value to a function of the module (a parameter per member);
    `select` between two places in one memory buffer (the offset is selected, so the pointer stays resolved --
    RenderBox's gradient-stop search, and the same shape as `path_distance`'s); `air.fmax3`/`fmin3` (and
    `max3`/`min3`/`median3`); `nir_lower_returns` before inlining a callee that returns from several places;
    insertvalue into a member of a poison nested array. `air/tests/aggphi.ll` covers them (`host-test.sh`:
    10 of 10).
    - [F] With [read sampler support](../gpu.md#shader-compile-cost) and `llvm.umax.i32`, 201 of 249 QuartzCore functions
      translated through the host radeonsi resource pass, up from 183. The sampler added 16 and
      unsigned maximum added both `stroke_arc_instanced_vert` variants. With compute imageblocks, null
      textures and function-constant folding ([Shader compile cost](../gpu.md#shader-compile-cost)) and image
      slots per mip level, 245 translate; the 4 left are null-pointer loads that only the host check's all-zero
      function constants make. `[U]` Not booted.
  - `[F]` Booted 2026-12-11 with those (runtime `0.1.74-uf1`, add-on rebuilt): every SpringBoard pipeline compiles
    (`uber` in all its variants `ok`); the only refusals left are `cameracaptured`'s `VCPRender` (imageblock) and
    `DeepZoomStandardAssembleResidual` (`air.get_read_sampler`). No GPU fault, reset or refused submission. Still
    step 10: xnuhost flushes about 6.5 guest frames/s, but the guest's GPU report counts `frames +0` and only a
    few submissions every 10 s, and backboardd's Metal lines stop at 18:34:49 after one burst of 776x24 passes,
    before SpringBoard starts. One fence took 3-6 s to retire. The phone reached 43 °C (battery) within about
    4 minutes of the session.
  - Cause found in that boot's log: CoreAnimation in backboardd refused its own swap surfaces, 136 times:
    `Failed to allocate MTLTexture from IOSurface 0x2. Row bytes (5760) not 256 aligned.` They are 720 'RGhA'
    pixels (8 bytes each); the guest kernel's IOSurface aligns rows to 64 (MiniIOSurface `MINISURF_ROW_ALIGN`,
    and `rowAlignMask` 63 to IOSurface.framework), and the plug-in answered 256 for
    `iosurfaceTextureAlignmentBytes`, which CoreAnimation checks first. Fixed in the plug-in, `[U]` not yet
    booted: it answers 64, and such surfaces are served as copies written back after each command buffer (a CPU
    copy a frame). Surfaces whose rows are a multiple of 256 bytes are now drawn in place instead
    ([Textures over buffers](../gpu.md#textures-over-buffers-and-the-framebuffer-format), `[U]` not booted).
  - `[F]` Booted 2026-12-11 with that: the alignment refusal is gone (`W SURF surface 2 is 720x1560 at 5760 bytes
    a row ... served as a copy`), and the guest's GPU report counted its first frames (`frames +35` in 10 s).
    Then backboardd ended on its first commit, and again after each restart (pids 63, 229, 254):
    `NSInvalidArgumentException: -[RedwoodMetalCommandBuffer setResponsibleTaskIDs:count:]: unrecognized
    selector`, a selector of iOS 27's IOGPUMetalCommandBuffer (GPU time accounting). The plug-in now
    takes and drops `setResponsibleTaskIDs:count:` and `setResponsibleTaskIDs:`.
  - The miss was an ABSTRACT STUB: `-[_MTLCommandBuffer setResponsibleTaskIDs:count:]` is `mov x2, x1; b` to a
    trampoline that sends `doesNotRecognizeSelector:`, so the method exists, `respondsToSelector:` says yes, and a
    call aborts naming our subclass. `external/Jesvi-iOS/tools/metal/owesclass.py` (with `ipsw` 3.1.761, and its
    A11 class names changed to `AGXG18PFamily`) counts such a base method as answered and finds no send sites in
    iOS 27's QuartzCore, so it misses this. Scanning `ipsw dyld disass` of Metal.framework directly listed them instead:
    383 stubs in 24B156, of which our classes left 60 un-overridden
    (none on the device). Checked against each framework's selector references (`ipsw dyld objc sel`):
    QuartzCore, RenderBox, CoreImage, UIKitCore and SpringBoard reference none of the 60; MPSCore references
    residency sets, `barrierAfterQueueStages:beforeStages:` and the attribute-stride binds. The plug-in now
    answers the residency-set and queue-stage-barrier stubs (every allocation is resident and
    work runs in commit order on one ring). The attribute-stride binds are left to abort,
    since ignoring a stride would draw wrong.
  - `[F]` Booted 2026-12-11 with those (runtime `0.1.74-uf1`, add-on of the same day): no unrecognized-selector
    exception, backboardd composites (guest GPU report: `frames +52` and 80 submissions in 10 s), and the boot
    still stops at step 10 because backboardd crashes about 20 s in and is respawned (pid 63, then 221), which
    restarts SpringBoard too. Logs: `out/s25-fe-metal-air5/` (not committed). The phone's battery reached 42 °C
    within about 4 minutes, as in every Metal session.
  - `[F]` The 2026-12-11 backboardd crash was a null **image** descriptor index during compilation
    of a CoreAnimation pipeline (`fixed_frag_lph_cph`). In that build of libOneiOSRadeonAir.dylib,
    +0x562198 returns from the texture lookup in `lower_resource_tex`, before the optional sampler lookup.
    +0x563c60 returns from shifting the index in `load_sampler_desc`. AIR supplied numeric slots alone,
    so Mesa took the bindless path with no handle. See [AIR texture bindings](../gpu.md#air-texture-bindings).
  - `[F]` On Linux, running the pinned Mesa's `si_nir_lower_resource` on `argbuf_direct.ll` reproduced
    the fault at line 404 with `AC_DESC_IMAGE`, `bindless=true` and a null index. With the dereferences,
    the pass produced handles for both samples and the fetch. For 24B156 QuartzCore's AIR slice, 183 of
    249 functions translated and passed resource lowering (926 texture handles, 866 sampler handles).
    The 66 translation refusals include the generic `fixed_frag_lph_cph`. The phone supplies specialized
    bitcode, so the host corpus does not reproduce that exact pipeline.
  - `[F]` Booted on 2026-12-12 (24B156, runtime `0.1.74-uf1`, texture dereferences). backboardd[63]
    survived pipeline 2 (`TimgA3Xhfu_Isrc`) and submitted a two-draw pass. No backboardd crash through
    the return request, about 23 seconds after pipeline 2. The display helper still waited for `session/ready`.
    The plug-in reported three two-second draw timeouts. The host logged repeated `gfx_0.0.0` timeouts
    for xnuhost and successful GPU resets. A retired fence after a reset does not prove a successful draw.
    One UI returned in place.
  - `[F]` With patch 0009, the Linux screen test compiles a textured blit and submits it to a fake
    host. The 1499-dword stream contains a draw and the mapped color and shader stage registers.
    Separate checks cover the preamble, split viewport ranges and ordinary GFX10.3 offsets.
    The fake host cannot check pixel values or detect a GPU hang.
  - `[F]` Patch 0009 on the same 24B156 runtime reached backboardd pipeline 2 at guest log time
    78966.720. Buffer texture errors bracketed it at 78966.454 and 78967.586. The last ten-second
    report counted 51 submissions, 25 fenced, zero fence timeouts. The display helper still waited
    for `session/ready`. No GPU reset was observed before the requested stop at 78973.669, only
    seven seconds after pipeline 2. This short window cannot establish that the previous hang is fixed.
    One UI returned in place. The previous add-on and trust file were restored and verified.
  - Fixed: CoreAnimation's 129x158 BGRA8Unorm texture over a 94208-byte buffer (usage 0x1, offset 0,
    576 bytes a row) was refused, and the GPU hung on backboardd's draws soon after. radeonsi cannot lay
    those rows over the buffer: on GFX9 to GFX11 `ac_surface_get_pitch_align` (`ac_surface.c`) takes a
    linear pitch of 256-byte multiples only (576 / 4 = 144 texels, not a multiple of 64), and GFX10.3's
    descriptor carries a custom pitch only at that granularity (`ac_descriptors.c`). Metal lets a caller
    pick such rows, so the plug-in now serves the texture as a copy, as it does an IOSurface whose rows
    the GPU cannot import. A texture of its own is filled from the buffer's memory when a command buffer
    uses it (at commit). When the GPU may write it, the result goes back into the buffer after the command
    buffer. A GPU write to the buffer earlier in the same command buffer is not seen `[I]`.
  - `[F]` Booted on 2026-12-12 with that (24B156, runtime `0.1.74-uf1`, patch 0009): 6 such textures
    `served as a copy`, none refused. In 270 s no fence timeout, GPU reset or backboardd crash. backboardd
    compiled and drew CoreAnimation's pipelines (up to 69 frames and 180 submissions in 10 s), and SpringBoard
    and iconservicesagent compiled `uber`. The boot screen still stayed at step 10. The phone was returned
    with Volume Up + Volume Down after USB adb dropped. The rest of that boot's log:
    - backboardd swaps half-float `RGhA` (`oneios-display: the compositor swaps format 'RGhA' ... narrowed
      to 8-bit sRGB by the CPU`), where CPU composition swaps `BGRA`. The guest's display writes narrowed
      frames into the boot framebuffer, which xnuhost never counts as a frame of the guest's own
      ([booter.md](../booter.md) 2.8, the ready rule). No `guest ready` line came, so the display helper
      held the boot screen and copied 0 frames. The Adreno plug-in avoids `RGhA` on the S24 Ultra by holding
      QuartzCore's EDR headroom at 1, its FP16 threshold at 1e30, EDR mirroring off and its IsVirtualDevice
      answer at 0. The Radeon plug-in now does the same in backboardd (`rw_ca_framebuffer_bgra`), with the
      addresses of `userland/metal/hooks/iPhone18,2-24B156.json` passed by `air/build.sh`. It writes nothing
      unless QuartzCore holds the hooks file's word at `framebuffer_pixel_format`'s branch, and nothing with
      `oneios-display-wide=1`. Its log line is `I DISP framebuffer: 8-bit BGRA asked ...`.
      `[F]` Booted 2026-12-12 (two sessions, about 3 and 6 minutes): the line said all four writes were
      made. backboardd's swap surface became 720x1560 at 3072 bytes a row, so 8-bit, and its pipelines are
      `PBGRA...` and `P0071...` where they were `PRGhA...`. No swap came in either session, because backboardd
      never committed a command buffer before it crashed.
    - backboardd refused textures with usage bit `0x10000` (74 times). Metal's `MTLTextureUsageString` names
      bit 14 `MTLTextureUsageNoConcurrentAccess` and bit 16 `MTLTextureUsageBlockWritesOnly`. Both only
      narrow how the caller uses the texture, so the AIR library now accepts them. `[F]` No such refusal
      in the BGRA boots.
    - `SBRendererService` got no GPU screen (`IOAcceleratorES: CONTEXT_INIT failed (0xe00002ca)`) and
      aborted `[U]` why.
  - `[F]` With BGRA, CoreAnimation compiles other shader variants (`...A3Xghfc`, a 93 KB fragment shader,
    1 to 3 s each in ACO: 31 pipelines took 23.8 s, where the RGhA boot's 66 took 2.7 s). Then backboardd
    aborts (signal 6) about 160 s after it starts, and again after each restart (pids 63, 336, 377). The
    plug-in's crash line, symbolized with the unstripped `libOneiOSRadeonAir.dylib`, is `abort` from ACO's
    `visit_intrinsic` (`aco_select_nir_intrinsics.cpp`, `isel_err(..., "Unimplemented intrinsic instr")`) in
    `aco_compile_shader`. The pipeline it was compiling is `TimgA3Xhf_Isrc` with `fc_framebuffer_fetch=1`.
    ACO's message goes to stderr, which is `/dev/null` for backboardd, so the intrinsic was not logged.
    - Of the intrinsics the AIR frontend emits, `load_point_coord` is the one that nothing in radeonsi,
      amd/common or ACO handles. radeonsi takes the point coordinate as the input `VARYING_SLOT_PNTC`
      (`PT_SPRITE_TEX`, no `fs_point_is_sysval`), so `finalize_for_gallium` now lowers it to that varying
      as it does `[[position]]`. `[F]` Booted 2026-12-12 (24B156, runtime `0.1.74-uf1`, about 5 minutes):
      backboardd compiled 49 pipelines and did not crash. It swapped `BGRA` 720x1560 frames (`oneios-display:
      the compositor swaps format 'BGRA' ...: taken`), xnuhost logged `guest ready: first frame with content`
      about 4 minutes after the switch, and the display helper posted that frame to the panel (`first frame
      posted (720x1560 ... BGRA_8888 ...; held 228.6 s for session/ready)`). This is the first Metal-composited
      guest frame on this phone. backboardd still committed few command buffers (0 to 3 every 5 s), each
      swap surface use costing a 4.5 MB CPU copy of about 280 ms, and the battery passed 48 °C, so the session
      was returned after the frame. `cameracaptured` aborted in Apple's portrait renderer (`CCPortrait`
      `rootTexture` -> `err`) `[I]` because its compute pipelines are refused.
      `[I]` ACO's unimplemented intrinsic was `load_point_coord`: both BGRA boots without the lowering lost
      backboardd at about 160 s, and this one did not. No stderr file was needed to confirm it.
    - `[F]` What the 4 minutes are (boots of 2026-12-12 with stage timings): backboardd's first command buffer
      waits 85 to 94 s for ACO to compile CoreAnimation's general fill shader, after about 25 s of creating its
      pipelines ([Shader compile cost](../gpu.md#shader-compile-cost)). The frames posted after it are dark: in a
      330 s boot SpringBoard made its first Metal call about a minute after backboardd's first frame, and the
      wallpaper renderer (`MercuryPosterExtension`) 13 s after that, so the Lock Screen had not been drawn when
      the session ended. Sharing driver stages between pipelines cut the first frame from 228 s to 218 s, and radeonsi's disk
      cache, filled by an earlier boot, to 142 s (boots started at 32 °C; that wait fell from 80.7 s to 30.3 s; the rest is not a cache miss, [Shader compile cost](../gpu.md#shader-compile-cost)).
      Boots started at 38 °C reached 46.5 °C in about 190 s, before the first frame.
    - `[F]` A 12-minute session with the cache filled (add-on built from commit f182d8bb, started by hand,
      returned by hand at 46.7 °C) never reached the Lock Screen. A boot spinner appeared after about 5 minutes.
      At 6 min 47 s backboardd aborted (SIGABRT) right after CoreAnimation's compute pipeline
      `compute_average_luma` was refused (that build lacked `air.get_read_sampler`) and CoreAnimation logged
      `Metal failed to build compute pipeline`. SpringBoard restarted with it, and the second backboardd had not
      brought the UI back when the session ended. The same refusal (`lkt_solver_prepare_matrices`, `reciprocal`,
      `DeepZoomStandardAssembleResidual`) appeared in all 16 cameracaptured processes that launchd
      recorded exiting with SIGABRT in the saved iOS log. Many ran for 12 to 18 s and recreated
      pipelines on restart. All 16 also refused `VCPRender` for a separate reason (`input air.imageblock`).
      SBRendererService stopped with SIGTRAP in CoreImage after the wallpaper's prominent-colour analysis
      timed out. The cause is unknown.
    - `[F]` In the 12-minute session iconservicesagent's CoreImage render pipelines were refused for
      `custom_fn.MTL_VISIBLE_FN_REF`, a linked function (`MTLLinkedFunctions`). The plug-in and AIR library now
      pass and resolve linked functions ([Shader compile cost](../gpu.md#shader-compile-cost)); `[U]` not booted.
    - `[F]` In that log, iconservicesagent reported 40 slow commits totalling 114.2 s. Of that, 81.0 s
      was inside `mesa.finish` (flush and wait, not a measurement of GPU busy time). In 23 commits the wait
      was at least 2 s, peaking at 5.6 s. A separate slow draw for `plane_color` spent 5.0 s in Gallium.
      `[U]` The share of battery heating
      attributable to each workload and whether fixing the [texture read](../gpu.md#shader-compile-cost)
      alone will stop either crash are unverified.
    - [F] On 24B156 with the original kernel, 0.1.74-fe1 and the read-sampler plug-in,
      `DeepZoomStandardAssembleResidual` compiled on the Xclipse 940. Two camera pipelines still
      require imageblocks (`DeepZoomStandardReduceLowFreqDiffYUV`, `VCPRender`). Both are compute kernels, which
      the AIR library now gives threadgroup-memory imageblocks; `[U]` not yet run on the phone. Tile dispatch in
      the render encoder is still missing. The old crash in
      `CCPortrait` followed private unified-rendering errors. Its exact cause is unconfirmed.
    - [F] With fragment reuse enabled and optional shader variants disabled, the first accepted swap came
      at 117 s and first content at 121 s from the thermal bridge opening, against 146 s and 147 s
      in the preceding 0.1.74-uf1 log. The first swap was black. The session reached the iOS logo.
      The return was requested at the first battery sample over 42 °C (42.2 °C, 152 s after invoking
      the switch). xnuhost exited 0 and One UI returned in place. The session ended before the earlier
      Lock Screen failure point. Initial temperature and charging state differed across runs.
    - `[F]` The 0.1.74-uf1 image's `kernel.kc` digest matches the build record for 24B156
      `53fdcda649a7`. Its XNU input matches the 0.1.74 release manifest. The first kernel listed in
      `runtime.conf` (24A446) is not the one used by this image. The [release pins](../../kernel/release-kernel.txt)
      select 24B156 `529782de4370` for new builds. Changing the Metal sidecar leaves the kernel collection intact.
    - The plug-in now replaces the C library's `stderr` in each Metal process whose fd 2 is a character
      device with an unbuffered file, `<temporary folder>/oneios-radeonmetal-<process>-<pid>.stderr`
      (backboardd's is `/var/mobile/tmp/com.apple.backboardd/`), removed at a normal exit when empty.
      A first version called `dup2` onto fd 2: fd 2 is guarded in backboardd, which was killed at once
      (exit reason namespace 25) about every 10 s until the session ended. Do not touch fd 2.

## Heat and boot time

How the guest's RAM reaches the GPU decides most of the host's CPU time in a Metal session, and so the heat. Test
runs use an on-phone guard (`/data/local/tmp/oneios-guard.sh`, not in the repository): it returns the session at a
47.0 °C battery cell or after 540 s and takes a 20 s system-wide `simpleperf` profile 90 s in. The phone is on its
charger, and every run starts at a battery of 34 to 36 °C.

- `[F]` dma-heap RAM (`ram-heap=1`, the row until 2026-12-12): every iOS task maps guest pages into its own process,
  and each `mmap`/`munmap` of a dma-buf goes through Samsung's `samsung_heap_mmap` and `dmabuf_trace_track_buffer`
  under one global mutex. The profiles showed that path and its lock spinning as the top host cost (about 5 host
  cores busy at boot). Sessions reached 47 °C in 500 s or less (the 17:14 boot: 47.4 °C at 504 s).
- `[F]` `ram=3072M` (session config, 2026-12-12): the host swapped (up to 37 MB/s) and the screen stayed black. Do not
  give iOS more than `ram=auto`'s size on this phone.
- `[F]` One memfd with userptr BOs (runtime 0.1.74-fe3): the dma-buf path is gone. The battery went from 34.5 to
  46.4 °C over the full 540 s (41.8 °C at 122 s, 44.9 °C at 304 s), and the guard never fired. Top of the profile:
  `finish_task_switch` 5.4 %, `vma_interval_tree_insert` 4.3 %, `rwsem_spin_on_owner` 2.7 %, `task_defex_enforce`
  (Samsung DEFEX, on every syscall) 2.6 %. The last three come from every task mapping pages of the same file, under
  one `i_mmap_rwsem` and into one interval tree. The screen stayed black: every user-fenced submission was refused
  (the fence page lookup assumed chunk files), so the GPU did almost no work in this run.
- `[F]` `ram-split=1` and the user fence through the RAM files (0.1.74-fe5): no submission refused. The battery went
  from 35.8 to 45.1 °C over 543 s (peak 45.3 °C). `rwsem_spin_on_owner` fell below 1.5 % and
  `vma_interval_tree_insert` to 3.5 %. The screen stayed black: with one userptr BO per 4 MiB chunk per context, each
  GPU process pinned most of the RAM, and from the fourth one on `GEM_USERPTR` failed with `ENOMEM`
  ([gpu.md](../gpu.md#galaxy-s25-fe-xclipse-940)).
- `[U]` Per-blob userptr windows (0.1.74-fe6): built and host-tested, not booted. Whether the GPU's real work keeps the
  curve under 47 °C is the measurement that is still missing.
- `[I]` What is left: context switches from the trap hand-offs (`finish_task_switch`, each fault or syscall is two
  hand-offs between an iOS thread and its vCPU) and Samsung's DEFEX check on every syscall, which xnuhost cannot
  change. Fewer speculative mappings can increase fault traps. Measure both costs together.
## Open questions

- `[I]` backboardd commits few command buffers at first because they wait for ACO (above). `[F]` Once the wait is over its commits take 7 to 15 ms (cached boot). In those boots every IOSurface was served as a copy, so each frame drawn into the swap surface was uploaded (about 170 to 280 ms for 4.5 MB through `texture_subdata`), waited for and read back (`redwoodWriteBackCopy`), and the processor and the GPU took turns. Single-plane surfaces with 256-byte rows are now drawn in place over their own pages ([Textures over buffers](../gpu.md#textures-over-buffers-and-the-framebuffer-format)); `[U]` not booted, so the effect on heat and frame time is unmeasured.
- `[F]` In the 12-minute Metal session, the battery rose from 30.7 °C to 41.4 °C in 210 s.
  The first cameracaptured abort was at 238 s. At 90 s the host used 816% of 1000% CPU, with 469%
  in system time and 376% attributed to xnuhost (overlapping counters). The peak 30 s battery
  sample was 46.9 °C. `[I]` Repeated camera restarts cannot explain the initial rise.
- `[F]` The 0.1.74-uf1 Samsung thermal backend reported zero SoC zones. The SM-S731B exposes `BIG`, `MIDH`,
  `MIDL`, `LITTLE` and `G3D` with live temperatures. The S26 Exynos change alone matches `CPUCL0` through
  `CPUCL2` and `MIF` in `Group::of`, missing all five. Case and battery readings worked. At 46.1 °C
  case and 45.8 °C battery the guest received `trapping` by case while the host stayed at CPU step 0.
  The runtime's `cap_for` applies its CPU limit at 50 °C case or battery under the default thresholds.
  SoC readings inform the guest separately. This log does not establish how Android throttled the hardware.
- [F] The updated Samsung backend found all five CPU/GPU zones on SM-S731B. In the 0.1.74-fe1
  experiment, the battery rose from 33.3 °C to 42.2 °C. A trial scheduler clamp at 41 °C applied
  to all eight vCPUs at 41.2 °C. Heating continued. The clamp and threshold override were removed.
  The 0.1.74-fe2 host binary with fault-around passed host detection and the staging checks.
  The battery still read 43.1 °C after returning to One UI. The staged Metal add-on includes read
  samplers and unlinked fragment reuse. The later linked fragment lookup and unsigned maximum
  have only run on the host.
  `[F]` Booted 2026-12-12 17:14 with fe2 and the add-on of commit `e98c62db` (linked functions,
  compute imageblocks, image derefs, level slots; IOSurfaces still copied, see below): no pipeline refused for
  translation, no GPU fault, reset or fence timeout, about 30 frames in 10 s at the end, and the Lock Screen began to
  draw (status bar with the charging battery, then the clock) before the screen went black. The test guard returned the
  session at a 47.4 °C cell, 504 s after xnuhost started (SoC 88 °C two minutes in, case 46.4 °C at the end). adb
  stops answering about 60 s into a session (One UI stops), so a test needs a guard that runs on the phone.
- `[F]` With the disk cache filled the battery rose as fast in the first 132 s (32.0 to 40.1 °C,
  against 32.1 to 40.2 °C while filling it) and more slowly after it (1.6 °C in 51 s against 2.7 °C
  in 61 s).
- `[F]` Where the CPU goes (the 17:14 boot, `xnuhost.log` `perf:` and the guest's `oneios-top`, `oneios-mem`,
  `tasks: trim` lines): heat and boot time come from the hosted memory path, not from the GPU.
  - Page faults: 567,305 task faults in the first 30 s (about 19,000 a second, mean 57 µs, p99 1.6 ms, max 207 ms),
    and about 10,000 a second for the rest of the session. The sampled processes spent 123 s of CPU in `vm_fault`
    (637,747 faults; UserEventAgent alone 6,752 faults in 2.3 s) against 404,724 cheap fills. Each fault or syscall is
    two hand-offs between an iOS thread and its vCPU (680,435 futex sleeps in 30 s), and vCPUs waited 15 to 22 % of
    their time for a host CPU. iOS's kernel_task used 40 to 74 % of a core throughout.
  - Memory: `ram=auto` gave iOS 2048 MiB (what fits beside a 1792 MiB headroom and 850 MiB for 400 tasks). Free memory
    fell to 15 MiB about 2.5 minutes in and the compressor then held about 400 MiB of pages, so iOS kept reclaiming,
    compressing and faulting pages back; the host's lowest MemAvailable in the same session was still 1942 MiB. `ram=3072M` failed (see [Heat and boot time](#heat-and-boot-time)).
  - The task trim: 20 to 35 s of CPU a minute unmapping idle tasks during boot (up to 3.4 s for one task) to give back
    20 to 67 MiB of page tables, then refaults when those tasks wake. `task-trim=0` is no answer on this phone: each
    16 KiB guest page is its own host mapping (`docs/booter.md` 2.6), about 2 to 4 MiB of host page tables and VMAs a
    task. `[I]` The structural fix is mapping guest memory into a task in larger runs (contiguous guest pages, or a
    task's RAM window mapped once), which removes most fills and makes a trim one cheap unmap; it needs the hosted
    kernel's `task_map` and xnuhost's task processes.
  - Surfaces: every IOSurface texture was still a CPU copy in that boot (`wired IOSurface 0`), because the buffer
    handoff was refused (456 `no dma-bufs on Darwin`). Fixed since (in-process handoff, [gpu.md](../gpu.md#textures-over-buffers-and-the-framebuffer-format)),
    staged, `[U]` not booted.
- `[F]` Booted 2026-12-13 with runtime `0.1.84-dev.1` (kernel `529782de4370`, OneOS `0.5.185-od`, per-blob userptr windows,
  Metal enabled): reached the iOS 27.2.1 (`24B156`) Lock Screen and Settings with working touch for the first time under
  Metal. Before the session ended in a full phone reboot when opening Settings -> General, the Lock Screen clock showed
  rendering glitches, the screen repeatedly went black and returned, and performance lagged 2D.
  - `power_off_reset_reason.txt` and `lastkmsg.log` identified a `DP` `SError` (`ITMON Report (READ) CPU4 -> G3D_P1`)
    during `GPU reset(273)` after 39 consecutive `sgpu` resets in 130 s: 37× `gfx_v10_0_priv_reg_irq` (`Illegal register
    access in command stream`) halting at `PKT3_SET_SH_REG` for `R_00B21C_SPI_SHADER_PGM_RSRC3_GS` (`0x087 -> 0x08a`) and
    `R_00B204_SPI_SHADER_PGM_RSRC4_GS` (`0x081 -> 0x08b`) from `SpringBoard` and `iconservicesagent`, plus 3×
    `GCVM_L2_PROTECTION_FAULT` (`TCP`, `RW: 1`) when spilling shaders such as RenderBox `uber_vertex` ran without
    `SPI_GFX_SCRATCH_BASE_LO/HI` programmed.
  - `userland/metal-amd/patches/mesa/0011-amdgpu-xclipse940-scratch-and-sh-guards.patch` suppresses both GS CU-mask SH
    writes on `gfx11_shader_core`, enables `has_scratch_base_registers` (emitting `SPI_GFX_SCRATCH_BASE_LO/HI` and
    dropping the GFX10 `scratch_offset` SGPR in `si_shader_args.c`), disables `has_kernelq_reg_shadowing` and
    `v_permlane64_b32`, and restores 12-bit signed (`-2048..2047`) ACO scratch/global immediate offsets (matching
    `JimVulkan/radv-xclipse`). Host-tested (`metal-amd/host-test.sh`, `air/host-test.sh`) and staged for verification;
    `[U]` on-device retest pending.
- `[F]` A Fedora 45 guest reached its serial console using `/dev/kvm` with root. Hosted XNU is the supported configuration. `[U]` The optional [KVM backend](../gunyah.md) has yet to boot XNU on the S25 FE.
