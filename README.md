# obviouslydarwin

**iOS 27 next to One UI on the Samsung Galaxy S25 FE.** No flashing: the iOS image lives in a folder, One UI's
kernel keeps running, and a hold of Volume Up + Volume Down brings you back to One UI.

obviouslydarwin is **a fork of [OneiOS](https://github.com/akshaynexus/OneiOS)** (MIT), which runs iOS 27 on the
Snapdragon Galaxy S24 Ultra. This fork ports it to the Galaxy S25 FE (Exynos 2400) and keeps the rest of OneiOS's
work, credits and licenses.

## Status

**In development. iOS 27.2.1 boots on the S25 FE with CPU composition.**

| Area | State |
|---|---|
| Device profile (`galaxy-s25-fe`) | Done, host-tested: detection, 2D display defaults, CPU placement |
| Hardware baseline | Read on an `SM-S731B`: CPU, GPU, panel, input, kernel features ([details](docs/devices/s25-fe.md)) |
| OneOS app offers iOS on the S25 FE | Works: the "iOS 27 (obviouslydarwin)" card on an SM-S731B |
| Runtime release | `v0.1.73` on this repository; the app installs it with "Get the runtime" |
| iOS 27.2.1 image | Made on the phone by the app (24B156) |
| Boot (2D, CPU-composited) | Works: lock screen on SM-S731B; posts in under 4 ms since the CFMS stand-in |
| Touch, side buttons, audio, battery | Activity verified in the session logs |
| Return to One UI | In-place return verified by request; temporary root survived |
| GPU acceleration (Xclipse 940) | In progress: AMDGPU transport and guest self-test pass; no Metal renderer yet |

The device page, [docs/devices/s25-fe.md](docs/devices/s25-fe.md), has the measured facts, the chosen defaults and
the open questions.

## How it works

iOS needs Apple's XNU kernel, so obviouslydarwin runs a source-built **XNU 12377** as an ordinary Linux process
(`xnuhost`, written in Rust) on top of One UI's kernel:

- **Nothing flashed.** The iOS image set is a folder beside One UI; One UI's kernel and partitions stay as they are.
- **Hardware bridges.** `xnuhost` gives iOS a virtual machine backed by the phone's real hardware: display, touch,
  audio, Wi-Fi, Bluetooth and haptics.
- **Safe way back.** Hold **Volume Up + Volume Down** to return to One UI in place. `xnuhost` never grabs the side
  keys, never runs realtime threads and never touches power management.

More: [architecture](docs/architecture.md), [runtime switches](docs/switches.md), [GPU stack](docs/gpu.md),
[hardware bridges](docs/hardware.md).

## Requirements

- Galaxy S25 FE (`SM-S731B` / `r13s`, Exynos 2400). Other phones: use [OneiOS](https://github.com/akshaynexus/OneiOS).
- Root with KernelSU on the running stock system. A locked bootloader is fine; temporary (jailbreak-mode) root works,
  but root has to be active whenever you switch.
- About 36 GB free on the phone while the iOS image is built (about half of that afterwards), Wi-Fi, and a charger.

The iOS system files are downloaded directly from Apple's servers on the phone. **No Apple files are in this
repository or its releases.**

## Install

1. Download `OneOS-oneios-*-debug.apk` from the [latest release](https://github.com/obviouslyvoid/obviouslydarwin/releases/latest)
   and install it on the rooted S25 FE (grant it root).
2. Open the **iOS 27 (obviouslydarwin)** card, then **Get the runtime** and **Make iOS image** (downloaded from
   Apple on the phone).
3. **Switch to iOS**. Hold **Volume Up + Volume Down** to return to One UI.

How releases are made: [docs/releases.md](docs/releases.md).

## Build from source

Linux x86_64 with Rust 1.95+, Android NDK 28.2 and the `aarch64-linux-android` target. Full guide:
[docs/building.md](docs/building.md).

```sh
cargo build --release --manifest-path tools/oneios-tool/Cargo.toml
T=tools/oneios-tool/target/release/oneios-tool

# Everything: kernel, runtime, guest helpers, package and image.
$T build all --profile 24B156

# Or one stage at a time: fetch, kernel, runtime, guest, helpers, package, image.
$T build image --help
```

Tools, phone paths and protocol names keep OneiOS's `oneios` prefix (`oneios-tool`, `/data/local/tmp/oneios`,
`oneios-*` boot arguments), so obviouslydarwin stays compatible with OneiOS's runtime, kernel and app.

## Repository layout

| Path | Contents |
|---|---|
| [`runtime/`](runtime) | `xnuhost`, the loader, the display helper, hardware bridges, switches and packaging |
| [`kernel/`](kernel) | Hosted XNU build, the `oneios-hosted` patch series, prelink scripts |
| [`drivers/`](drivers) | iOS-side drivers for the host bridges |
| [`userland/`](userland) | iOS userland tweaks, Metal and camera plug-ins |
| [`tools/`](tools) | `oneios-tool` (build and phone CLI), desktop GUI, hardware probes |
| [`profiles/`](profiles) | IPSW manifests and per-device host records |
| [`scripts/`](scripts) | Image assembly, phone helpers, release pipeline |
| [`app/`](app), [`oneos/`](oneos) | The OneOS app (submodule) and the switch ABI |
| [`docs/`](docs) | Reference documentation; device pages in [`docs/devices/`](docs/devices) |

[AGENTS.md](AGENTS.md) has the rules for working on this repository, for people and AI agents.

## Other devices

**obviouslydarwin is for the Galaxy S25 FE only.** For any other phone, use **[OneiOS](https://github.com/akshaynexus/OneiOS)**:
its releases, its device pages and its porting guide. Ports and device requests for other phones belong there, not
here. The other phones' host rows stay in this code only so that OneiOS's changes merge cleanly; they are not tested
here.

This repository keeps the pages of three other phones because the S25 FE work uses them:

| Device | Why it is here |
|---|---|
| Galaxy S24 Ultra (Snapdragon), OneiOS's main device | The reference for the runtime's defaults: [hardware.md](docs/hardware.md), [s24u-firmware-mining.md](docs/devices/s24u-firmware-mining.md), [performance](docs/devices/s24-ultra-performance-validation.md), [display and thermals](docs/devices/s24-fps-heat-camera.md) |
| Galaxy A55, A56 (Exynos, Xclipse 530 / 540) | The other Xclipse GPUs; a contributor reports the A55 reaching the UI with Metal over Vulkan: [a55.md](docs/devices/a55.md), [a56.md](docs/devices/a56.md), [a56-gpu.md](docs/devices/a56-gpu.md) |
| Galaxy S25 (Snapdragon) | The same generation of Samsung services and display stack: [s25.md](docs/devices/s25.md) |

## Credits

obviouslydarwin is built on **[OneiOS](https://github.com/akshaynexus/OneiOS)** by akshaynexus and its
contributors, which in turn builds on [OneOS](https://github.com/fahadalijaved/OneOS),
[UniXNU](https://github.com/UniXNU/UniXNU), [Droid-VM](https://github.com/Droid-VM),
[metal2vulkan](https://github.com/steelbrain/metal2vulkan), [Mesa](https://gitlab.freedesktop.org/mesa/mesa) and
many community ports. The full list, with commit-by-commit attribution, is in [CREDITS.md](CREDITS.md); upstream pins
and licenses are in [docs/references.md](docs/references.md).

## License

The project's own code is under the **MIT License** ([LICENSE](LICENSE)). Third-party and upstream components,
including the XNU patches under APSL-2.0 in `kernel/` and the drivers and renderers listed in
[docs/references.md](docs/references.md) and [kernel/NOTICE.kernel](kernel/NOTICE.kernel), keep their own licenses.

obviouslydarwin is an independent open-source project, not affiliated with Apple Inc., Samsung Electronics or the
OneiOS project.
