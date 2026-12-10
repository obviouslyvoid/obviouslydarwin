# The Galaxy S25 FE (SM-S731) port

> **Status: iOS 27.2.1 boots in 2D.** Runtime `0.1.73` on the SM-S731B reaches the lock screen and returns to
> One UI in place. CPU composition works, with multi-second stalls in the Android display helper.

Marks: `[F]` read on the phone, `[I]` inferred, `[U]` unknown until measured.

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
- `gpu=2d` `[I]`: the Xclipse Metal plug-in exists for iOS 16.5 on the A56 and is untested on this GPU and on iOS 27.
- `width=720`, `height=1560`, `scale=2`, `hz=60` `[I]`: the A55's and the Mi A3's guest frame (the Mi A3 booted iOS
  27 in 2D with it), scaled to the 1080x2340 panel. `panel-fallback=1080x2340@120` `[F]`.
- `return-graceful-ms=4000`, `astc=0`: as the other 2D rows.
- Haptics: the default evdev search, since `sec_vibrator_inputff` is a force-feedback device `[F]`.
- `ONEIOS_CPU_FAST_FIRST=1` `[I]`: the same core kinds as the S24 Ultra, where an A/B boot proved it.
- `takeover: false`.

An earlier unbooted S25 FE row is in the fork `i72882055-beep/OneiOS` (`d18be2a`, `docs/forks.md`); this row
starts from the same idea (hosted, 2D, 1080x2340@120) and adds the phone's measured facts and the tighter match.

## Verified on the phone

- `[F]` A runtime built from this repository (`oneios-tool build runtime`, NDK 28.2) picks this row on the
  SM-S731B: `xnuhost --host-info` prints `device=galaxy-s25-fe takeover=no (matched by ro.product.model=SM-S731B)`
  (2026-12-10). Nothing staged, no session.
- `[F]` The OneOS app (branch `app`) shows the "iOS 27 (obviouslydarwin)" card on this phone, offered by this row in
  `devices.json` fetched from this repository's `main`.
- `[F]` The app's "Make iOS image" made an iOS 27.2.1 (`24B156`) image set on this phone (18.3 GB, 2026-12-10), with
  OneiOS runtime 0.1.72 staged; obviouslydarwin `v0.1.73` carries the same iOS kernels, so the set fits it.
- `[F]` With runtime 0.1.73, two logged sessions reached the first frame with content 83 and 81 seconds after
  `xnuhost` started. That marker can be the Apple logo. The longer session logged SpringBoard and backboardd,
  touch HID reports, power and volume events going to iOS, speaker periods, and an iOS battery power source.
- `[F]` On the test boot with OneOS 0.5.156, the rebuilt boot screen posted in 490 ms and the lock screen was seen
  on the panel. USB ADB to the Android host stayed online after `system_server` stopped. A `phone return` request
  restored One UI in place in 58 seconds, with the same boot ID and KernelSU root still available.
- `[F]` The Android helper timed out in its AHardwareBuffer presenter on both boots. On the native-window fallback,
  a post took up to about 5 seconds, with the earlier log spending about 4.9 seconds waiting for a buffer and
  approximately 0.3 ms copying it. Over one 8.9-second interval in that session, the guest's scanout count went
  from 17 to 513. The Android present stall can occur while the guest is actively sending frames.
  The test boot reproduced the roughly 5-second post and the live SurfaceFlinger state dump timed out.

## GPU bring-up

- `[F]` The runtime logs `gpu: 2D` for this host and the staged `24B156` image has no Radeon Metal GPU add-on.
  The available Radeon bundle targets `iPhone10,3 20F66` (A56, iOS 16.5). The runtime checks its target build
  before selecting AMDGPU.
- `[F]` `gpuctl amdgpu-info` queries succeeded on `renderD128`. The kernel module is `sgpu` and reports
  DRM driver `amdgpu` 3.42.0, family 147, device `0x73a0`, external revision `0x02600200`, GFX version 10.0
  as reported by the driver, `GB_ADDR_CONFIG=0x142`, and seven rings. The kernel's `gpu_model` names Xclipse 940.
  The A56 reuses device ID `0x73a0` with a different external revision.
- `[F]` The on-phone AMDGPU self-test passed using `gpuctl amdgpu /dev/dri/renderD128 --heap` while One UI was
  running. It imported and mapped a system DMA-heap buffer, submitted a GFX no-op and waited for its completion.
  The same submission through the native-context renderer reached the virtio fence callback in 426 µs.
- Mesa patch `0008-amdgpu-xclipse940.patch` accepts DRM 3.42 for the measured Xclipse 940 identity over virtio and
  maps its raw external revision to valid GFX10.3 address-library inputs. The [Xclipse RADV port](https://github.com/JimVulkan/radv-xclipse/tree/1fb017b)
  also adjusts the register map, shader ISA and descriptors. Screen initialization and an empty command buffer
  do not establish that radeonsi can draw with the correct registers or shader ISA.
- The experimental `24B156` Radeon build uses the guest's own stubs and builds for arm64e. Its Metal bundle and
  AMDGPU probe are for development. The A56's build-specific OpenGL ES plug-in is omitted. Accelerated iOS
  composition still needs a compatible compositor path.
- `[F]` With the test sidecar staged, iOS 27.2.1 negotiated AMDGPU capset 6 (context type 2). The guest's
  `vgpu-selftest=1` returned `AMDGPU ACCEL_WORKING ret 0 value 1` and reached stage 9 with status 0.
  The test used `gpu=3d` and `ram-heap=1`. The boot set `oneios-gpu-amd=0` and `sheng-gpu-addon=0`
  to exercise the transport without exposing the Metal renderer. The guest reached the lock screen with CPU
  composition and logged its first non-black frame 85.6 seconds after `xnuhost` started.
- `[F]` Starting with `display-present=window` skipped the AHardwareBuffer timeout, but the native window
  still took up to 5.01 seconds to post a frame. After the stall began, the helper commonly posted two
  frames per 10 seconds. Copying averaged 0.5 ms in the interval with a 4,999 ms mean buffer wait.
  Switching presenters does not resolve the stall.
- `[F]` Android's SurfaceFlinger log shows its Samsung GPIS client repeatedly waiting 5 seconds for
  `CustomFrequencyManagerService` after the Android framework stops. Forcing Android GPU composition
  while the session ran did not stop those waits. Direct KMS scanout avoids SurfaceFlinger. Card discovery
  now checks for the connected internal panel on the Samsung path, where the S25 FE places it on
  `/dev/dri/card1`. Direct scanout and recovery still need to be tested on the S25 FE.

## Open questions

- `[U]` Whether the Volume Up + Volume Down return chord works with `gpio_keys_flex` / `s2mps27-power-keys_flex`.
- `[U]` PRIME import from udmabuf is unverified. The system DMA heap is the tested transport on this phone.
- Later: `/dev/kvm` works with root on this phone (the owner booted a Fedora 45 guest to a serial console), so the
  opt-in `vm-backend=kvm` path (`docs/gunyah.md`) is a candidate once hosted boots work. Not tried with XNU.
