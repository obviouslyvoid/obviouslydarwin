# The Galaxy S25 FE (SM-S731) port

> **Status: released, not booted.** The host row `galaxy-s25-fe` is in release `v0.1.73` and picked on an SM-S731B;
> the app offers iOS there and made an iOS 27.2.1 image. No iOS session has run on an S25 FE yet. The first goal is a hosted iOS 27 session composited on the CPU (2D), with touch and a clean
> return to One UI.

Marks: `[F]` read on the phone, `[I]` inferred, `[U]` unknown until measured.

## Facts read on the phone (2026-12-10)

Read on an SM-S731B with `oneios-tool phone status`, `phone hw` and `phone cpu`, plus a few named sysfs reads over
`adb shell su -c`. Root was KernelSU on a locked bootloader (verified boot green).

| What | Value |
|---|---|
| Model, codename | `SM-S731B`, `r13s` `[F]` |
| Firmware, kernel | `S731BXXU9CZIF`, Android 17, `6.1.162-android14-11` `[F]` |
| SoC | `ro.soc.model` `s5e9945`, `ro.board.platform` `erd9945` (Exynos 2400e) `[F]` |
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

## Open questions

- `[U]` Whether the Volume Up + Volume Down return chord works with `gpio_keys_flex` / `s2mps27-power-keys_flex`.
- `[U]` Whether the switch's zygote stop leaves KernelSU's root usable for the return (the stock OneOS app 0.5.23
  switches Androids on this phone).
- `[U]` 3D: whether this phone's `sgpu` has the A55's PRIME import fault with udmabufs (`docs/a55.md`); if so,
  `ram-heap=1` applies.
- Later: `/dev/kvm` works with root on this phone (the owner booted a Fedora 45 guest to a serial console), so the
  opt-in `vm-backend=kvm` path (`docs/gunyah.md`) is a candidate once hosted boots work. Not tried with XNU.
