# READ BELOW BEFORE PROCEEDING!

This project is deprecated. Due to how hosted XNU works, how complicated this project is, and the many issues it has, I have decided to focus on another implementation. I am currently working on iOS booting through KVM on the S25 FE. A new repository will appear soon, and that repository will be linked here. Anything below may be outdated, and no support is provided anymore.

# obviouslydarwin

Run **iOS 27** alongside One UI on a rooted **Samsung Galaxy S25 FE** (`SM-S731B`, `r13s`, Exynos 2400 / Xclipse 940).
Nothing is flashed: the iOS image lives in a folder beside One UI and Samsung's Linux kernel keeps running.

[![Latest Release](https://img.shields.io/github/v/release/obviouslyvoid/obviouslydarwin?label=Download&style=flat-square&logo=github&color=brightgreen)](https://github.com/obviouslyvoid/obviouslydarwin/releases/latest)
![Device](https://img.shields.io/badge/Device-Galaxy%20S25%20FE%20%7C%20Exynos%202400-555555?style=flat-square)
![iOS](https://img.shields.io/badge/iOS-27.2.1%20(24B156)-007AFF?style=flat-square&logo=apple&logoColor=white)
![Runtime](https://img.shields.io/badge/Runtime-Rust%20%2B%20Xclipse%20940-DEA584?style=flat-square&logo=rust&logoColor=white)
[![License](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)

**Fork of [OneiOS](https://github.com/akshaynexus/OneiOS)** (MIT), ported specifically to the Galaxy S25 FE. For other
Galaxy devices, see the [OneiOS device list](https://github.com/akshaynexus/OneiOS#devices).

[Status](#status) · [How it works](#how-it-works) · [Requirements](#requirements) · [Install](#install) · [Known issues](#known-issues) · [Build from source](#build-from-source) · [Repository layout](#repository-layout) · [Credits](#credits) · [License](#license)

---

## Status

**In development.** iOS 27.2.1 (`24B156`) boots to the Lock Screen on the Galaxy S25 FE with CPU composition (2D) and
returns to One UI in place. Experimental Xclipse 940 Metal GPU acceleration also reaches the Lock Screen and Settings
with working touch.

| Area | Status | Notes |
|---|---|---|
| Device profile (`galaxy-s25-fe`) | Works | Strict `SM-S731` / `r13s` / `s5e9945` match; 2D display defaults, 10-core Exynos CPU placement & cluster thermals |
| OneOS Android app (`app/`) | Works | In-tree in `main`; offers the **iOS 27** card on `SM-S731B`, downloads releases from this repo, includes in-app updater |
| iOS 27.2.1 image (`24B156`) | Works | Built on the phone directly from Apple's servers (18.3 GB on disk) |
| 2D boot (CPU-composited) | Works | Reaches the Lock Screen on `SM-S731B`; CFMS stand-in fixes Samsung's 5-second SurfaceFlinger stall (< 4 ms posts) |
| Touch, side buttons, audio, battery | Works | Activity verified in session logs; One UI audio volume restored on return |
| Return to One UI | Works | In-place return via **Volume Up + Volume Down** (3 s) or `oneios-tool phone return`; temporary KernelSU root survives |
| Metal GPU (Xclipse 940 / radeonsi) | Experimental | Reaches the Lock Screen and Settings with working touch; `memfd` + `gpu-userptr` + `ram-split`, shader stage reuse & disk cache, and Xclipse 940 MGFX2 SH/scratch fixes in `main` |

Full hardware measurements, chosen defaults, and GPU bring-up details: [docs/devices/s25-fe.md](docs/devices/s25-fe.md).

---

## How it works

iOS userland requires Apple's XNU kernel. obviouslydarwin runs a source-built **XNU 12377** as an ordinary Linux
userspace process (`runtime/xnuhost`, written in Rust) on top of One UI's kernel:

- **Zero flashing:** The iOS image set lives in a directory beside One UI; One UI's kernel and partitions stay untouched.
- **Hardware bridges:** `xnuhost` exposes a virtual machine backed by the S25 FE's real hardware: display (with Samsung
  CFMS stand-in), evdev touch and side keys, AAudio, Wi-Fi, Bluetooth, haptics, and experimental Xclipse 940 (`sgpu` /
  `amdgpu` + Mesa `radeonsi`) GPU acceleration.
- **Safe return to One UI:** Hold **Volume Up + Volume Down** for 3 seconds to return in place to One UI. `xnuhost`
  never grabs side keys exclusively, never runs realtime threads, and never writes `/sys/power`.

[Architecture](docs/architecture.md) · [Runtime switches & boot-args](docs/switches.md) · [GPU stack](docs/gpu.md) · [Hardware bridges](docs/hardware.md)

---

## Requirements

- **Phone:** Samsung Galaxy S25 FE (`SM-S731B`, `r13s`, Exynos 2400).
- **Root:** KernelSU on the running One UI system (temporary root on a locked bootloader works; root must be active when switching).
- **Storage:** About 36 GB free while building the image; the finished iOS 27.2.1 (`24B156`) image set uses ~18.3 GB.
- **Setup:** Wi-Fi and a charger for the initial download and prelink.

iOS system files are downloaded directly from Apple's CDN on the phone. **No Apple files are distributed in this
repository or its releases.**

---

## Install

1. Download `OneOS-oneios-*-od-debug.apk` from the [latest release](https://github.com/obviouslyvoid/obviouslydarwin/releases/latest)
   and install it on your rooted S25 FE (grant root).
2. Open the **iOS 27** card in OneOS, tap **Get the runtime**, then **Make iOS image** (downloads iOS 27.2.1 from
   Apple and prelinks XNU locally on the phone).
3. When a newer runtime ships an updated XNU kernel, run **Update the kernel** in the app.
4. Tap **Switch to iOS**. Hold **Volume Up + Volume Down** for 3 seconds at any time to return to One UI.

Runtime and kernel options can be tuned in the OneOS **Switches** screen or `/data/local/tmp/oneios/config/xnuhost.conf`
([docs/switches.md](docs/switches.md)). Release packaging details: [docs/releases.md](docs/releases.md).

---

## Known issues

- **Metal GPU acceleration is experimental:** Xclipse 940 (`radeonsi` + `metal-amd`) reaches the Lock Screen and
  Settings with working touch, and is under active bring-up for rendering accuracy, stability, and performance. Default
  sessions stay on `gpu=2d` (CPU composition) until Metal is fully stable.
- **Heat and boot time:** Sessions run warm and cold boots take longer than on Snapdragon/KGSL devices. Ongoing work
  (`memfd` + `ram-split` + `gpu-userptr`, shader disk cache, Exynos cluster thermals, `oneios-fault-around=8`) targets
  both.
- **Direct DRM/KMS takeover (`display=drm`):** The S25 FE panel lives on `/dev/dri/card1` (`exynos_drm`) and has not
  yet been verified on hardware; sessions use the SurfaceFlinger display helper with the CFMS stand-in.

---

## Build from source

Linux x86_64 with Rust 1.95+, Android NDK `28.2.13676358`, and the `aarch64-linux-android` and `aarch64-unknown-none`
targets. See [docs/building.md](docs/building.md) for the full setup.

```sh
cargo build --release --manifest-path tools/oneios-tool/Cargo.toml
T=tools/oneios-tool/target/release/oneios-tool

# Everything: kernel, runtime, guest helpers, package, and image
$T build all --profile 24B156

# Or one stage at a time: fetch, kernel, runtime, guest, helpers, package, image
$T build package --help
```

To build the Android app (`app/`):

```sh
cd app && scripts/build-guest-manager.sh --debug && cd app-android && ./gradlew assembleFullDebug
```

Tools, phone paths, and protocol names keep OneiOS's `oneios` prefix (`oneios-tool`, `/data/local/tmp/oneios`,
`oneios-*` boot args) to preserve ABI compatibility with OneiOS.

---

## Repository layout

| Path | Contents |
|---|---|
| [`runtime/`](runtime) | `xnuhost`, loader, display helper (with CFMS stand-in), hardware bridges, switches, packaging |
| [`kernel/`](kernel) | Hosted XNU build, `oneios-hosted` patch series, prelink scripts |
| [`drivers/`](drivers) | iOS-side drivers for the host bridges |
| [`userland/`](userland) | iOS userland tweaks, Metal (`metal/`, `metal-amd/`) and camera plug-ins |
| [`tools/`](tools) | `oneios-tool` (build and phone CLI), desktop GUI, hardware probes |
| [`profiles/`](profiles) | IPSW manifests and per-device host records |
| [`scripts/`](scripts) | Image assembly, phone helpers, release pipeline |
| [`app/`](app), [`oneos/`](oneos) | The OneOS Android app (in-tree) and the switch ABI |
| [`docs/`](docs) | Reference documentation; S25 FE page in [`docs/devices/s25-fe.md`](docs/devices/s25-fe.md) |

Read [AGENTS.md](AGENTS.md) before contributing (applies to both humans and AI agents).

<details>
<summary>Other devices kept in the tree for upstream merge compatibility</summary>

obviouslydarwin focuses exclusively on the **Galaxy S25 FE**. Other phones' host rows remain so upstream OneiOS
changes merge cleanly; for releases and status on those devices, see [OneiOS](https://github.com/akshaynexus/OneiOS#devices).
Reference device notes kept here for S25 FE work:
[Galaxy S24 Ultra](docs/hardware.md) (reference defaults),
[Galaxy A55 / A56](docs/devices/a56-gpu.md) (other Xclipse GPUs),
[Galaxy S25](docs/devices/s25.md) (same-generation Samsung services).

</details>

---

## Credits

obviouslydarwin is built on **[OneiOS](https://github.com/akshaynexus/OneiOS)** by akshaynexus and contributors, which
builds on [OneOS](https://github.com/fahadalijaved/OneOS), [UniXNU](https://github.com/UniXNU/UniXNU),
[Droid-VM](https://github.com/Droid-VM), [metal2vulkan](https://github.com/steelbrain/metal2vulkan),
[Mesa](https://gitlab.freedesktop.org/mesa/mesa), and community ports. Full attribution is in [CREDITS.md](CREDITS.md);
upstream pins and licenses are in [docs/references.md](docs/references.md).

## License

The project's own code is under the **MIT License** ([LICENSE](LICENSE)). Third-party and upstream components,
including the XNU patches under APSL-2.0 in `kernel/` and the drivers/renderers listed in
[docs/references.md](docs/references.md) and [kernel/NOTICE.kernel](kernel/NOTICE.kernel), keep their own licenses.

obviouslydarwin is an independent open-source project, not affiliated with Apple Inc., Samsung Electronics, or the
OneiOS project.
