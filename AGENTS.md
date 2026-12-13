# Rules for working on obviouslydarwin

> **TOP PRIORITY — READ FIRST:**
> 1. **The OneOS Android app (`app/`) is the top priority, never secondary.** It lives directly in `main`. Every change
>    must work inside the app (staging, switches, kernel updates, Switch to iOS, Return to One UI). Never say *"I don't
>    know if it will work in the app."*
> 2. **Upstream has TWO repositories.** Whenever you sync with upstream, you MUST check and sync **both**
>    `https://github.com/akshaynexus/OneiOS` (`main`) **AND** `https://github.com/akshaynexus/OneOS` (`oneios` -> `app/`),
>    and run `sh .github/scripts/check-invariants.sh` afterwards so app branding, reporting, and kernel-update guards
>    never regress.

Read this first, then `README.md` and the `docs/` pages for the area you work on. These rules apply to people and AI
agents alike. `CLAUDE.md` is a symlink to this file: edit `AGENTS.md` only.

## Quick-start S25 FE baseline (read before asking the user)

| Fact | Value |
|---|---|
| Target device | **Samsung Galaxy S25 FE** (`SM-S731B`, codename `r13s`, SoC `s5e9945` / `erd9945`, Exynos 2400) |
| CPU | 10 cores: `cpu0-3` A520, `cpu4-6` A720, `cpu7-8` A720, `cpu9` Cortex-X4; PAC (`paca`/`pacg`) present |
| GPU | Samsung Xclipse 940 (`sgpu` / `amdgpu` 3.42, device `0x73a0`, `/dev/dri/renderD128`); **no KGSL** |
| **CRITICAL GPU HAZARD** | **Never import `udmabuf` into `sgpu`** (`gpuctl amdgpu` without `--heap` or `--userptr` freezes the phone) |
| Panel | `/dev/dri/card1` (`card1-DSI-1`, **not** `card0`), `1080x2340@120/60`, backlight `panel` (max 9180) |
| Root | KernelSU (temporary root on locked bootloader); check `adb shell su -c id` -> `uid=0` before root commands |
| Guest OS | iOS 27.2.1 (`24B156`), XNU `12377.121.6`, hosted in `xnuhost` (2D works to Lock Screen; Metal experimental) |
| Repository | `obviouslyvoid/obviouslydarwin` (fork of `akshaynexus/OneiOS`, MIT). **`app/` lives directly in `main`** (no submodule, no `app` branch) |
| Local paths | Repo: `/home/obviouslyvoid/obviouslydarwin/obviouslydarwin`; Cargo: `$HOME/.cargo/bin`; JDK: `/home/obviouslyvoid/obviouslydarwin/tools-jdk` |

Full hardware measurements, host row defaults, and current Metal blockers are in [docs/devices/s25-fe.md](docs/devices/s25-fe.md).

## The name

- Always **obviouslydarwin** (lowercase) in user-facing text: `README.md`, docs, this file, app UI strings, release titles.
- Keep OneiOS's `oneios` prefix in technical identifiers (`oneios-tool`, crate/binary names, `/data/local/tmp/oneios`,
  `oneios-*` boot args, `oneios-hosted` patches, runtime package names, Android package/class names). They are a shared
  ABI with upstream OneiOS; do not rename them.
- Keep "OneiOS" where referring to the upstream project (credits, upstream links, upstream releases).

## App-first rule (no "I don't know if it works in the app")

- The **OneOS Android app** lives directly in `app/` on `main`. There is no separate `app` branch or submodule.
- You may use `oneios-tool phone` for fast iteration, **but a change is not done until it works inside the OneOS app**
  (runtime staging, kernel update, switches, Switch to iOS, and Return to One UI).
- **Never say "I don't know if it will work in the app."** Inspect the app code (`app/app-android/...`, `oneos/interface.md`,
  `app/app-android/app/src/full/assets/root/oneios_root.sh`), update `app/` in the same branch/commit when behavior or
  contracts change, and verify with `./gradlew test` and APK checks.
- Every runtime staged for testing on the phone **must** carry the pinned `kernel/xnu.macho` and `lib/kb/` for `24B156`
  so the app's **Update the kernel** flow stays functional and never gets stuck on a missing kernel.

## Strict versioning

- **Runtime packages** (`oneios-tool build package VERSION`): strictly SemVer, enforced by `oneios-package`:
  - Releases: `MAJOR.MINOR.PATCH` (e.g. `0.1.84`), tag `vMAJOR.MINOR.PATCH`.
  - Dev / test builds: `MAJOR.MINOR.PATCH-dev.N`, `-rc.N`, `-alpha.N`, or `-beta.N` (e.g. `0.1.84-dev.1`).
  - **Never** use ad-hoc names like `fe6`, `fe3`, `0.1.74-uf1`, or `0.1.74-cslog1` (`oneios-package` refuses them).
- **OneOS APK** (`app/app-android/app/build.gradle.kts`): `versionCode` auto-increments from commits touching `app/`
  since the fold (`312+`); `versionName` is `0.5.<N>-od`. Never manually collide with upstream `0.5.x` names.
- **Kernel:** deterministic build ID `xnu-<xnu>-<profile>-<12-hex>` (`kernel/release-kernel.txt`).

## Hard rules

- **Fix, do not only probe (when debugging runtime/kernel/GPU issues).** Every debugging build and phone boot must test
  a real fix (or a fix plus a lasting tool). Never build a one-boot log-only probe just to "see what happens". Start
  from existing logs (`out/`, `oneios-tool log summary`, `oneios-tool ioslog`), trace the cause in code, and fix it.
- **No Apple files in git or in releases.** IPSWs, cryptexes, kernelcaches, `kernel.kc`, image sets, and device trees
  stay in `out/` and `inputs/` (gitignored). `oneios-tool build package` and `.github/scripts/check-tracked-files.sh`
  refuse them.
- **The way back to One UI must always work.** `xnuhost` and its helpers never grab side keys exclusively, run realtime
  threads, leave their namespace/cgroup, lower their OOM score, write under `/sys/power`, or reboot (`oneos/interface.md`).
- **Fix the cause, no glue and no forcing.** Never hide a check, force a UI element, hard-code a result, or push a
  workaround onto a user toggle. Fix the component that owns it.
- **Device defaults belong in the host row** (`runtime/bridges/hw/host_device.rs`, mirrored in
  `tools/oneios-tool/crates/oneios-phone/src/host.rs`), not in a hand-edited `xnuhost.conf`. `galaxy-s25-fe` is
  `STRICT` (model + codename + SoC must all agree because Exynos S24/S24+ share `s5e9945`). Never change another
  phone's defaults for the S25 FE.
- **Never do single-threaded GPU or frame-path work.** Avoid single-threaded full-frame CPU scans/blits/conversions on
  the display or GPU hot path; use the GPU or multithreaded workers (`COPY_POOL`).
- **No Python** in this repository outside `app/` (upstream OneOS switcher patches) and pinned third-party build
  internals (`external/`). Tools are `oneios-tool` (Rust) or POSIX shell (`oneios-tool json` for JSON).
- **One Rust build interface.** New build steps go into `tools/oneios-tool` as `oneios-tool build <component>`,
  reachable from `oneios-tool build all`.
- **No `sleep`, no polling loops.** Start long jobs in the background and wait for completion notifications; follow live
  logs with `oneios-tool phone log --follow`.
- **Run `cargo fmt --all` after every Rust edit** in each touched workspace (`runtime`, `tools/oneios-tool`,
  `tools/oneios-gui`, `tools/sapd`) and verify `cargo fmt --all --check` before committing.
- **Guard XNU diagnostic hooks before any dereference.** Check the boot-arg gate before evaluating arguments or casting
  any IOKit/XNU pointer (`#if XNU_HOSTED`, numbered patch in `kernel/patches/oneios-hosted/`).
- **No emojis** in `README.md` or docs. Use plain status words (`Works`, `In progress`, `Experimental`, `Not working`).

## Documentation

- **`docs/` is the project's durable memory.** No `STATUS.md`, `NOTES.md`, `TODO.md`, or plan files in git.
- **Write reference docs, not diaries.** Organize by topic (status, how it works, verified facts, blockers), not
  chronological session logs. Rewrite stale sentences in place instead of appending newer paragraphs below old ones.
- **Update matching docs in the same commit:**
  - S25 FE boot/feature status -> `docs/devices/s25-fe.md` and `README.md`
  - Host row (`host_device.rs`) -> `tools/oneios-tool/crates/oneios-phone/src/host.rs`, `profiles/host-*.toml`, `devices.json`, `docs/devices/s25-fe.md`
  - Switches / GPU / hardware / booter / releases -> `docs/switches.md`, `docs/gpu.md`, `docs/hardware.md`, `docs/booter.md`, `docs/releases.md`
  - App / switch ABI -> `app/docs/oneios.md`, `oneos/interface.md`

## Repository layout

| Path | Contents |
|---|---|
| `runtime/` | `xnuhost`, loader, display helper, hardware bridges, switches, packaging |
| `kernel/` | Hosted XNU build, `oneios-hosted` patch series, prelink scripts, `release-kernel.txt` |
| `drivers/` | iOS-side drivers for the host bridges |
| `userland/` | iOS userland tweaks, Metal (`metal/`, `metal-amd/`) and camera plug-ins |
| `tools/` | `oneios-tool` (build and phone CLI), desktop GUI, hardware probes |
| `profiles/` | IPSW manifests and per-device host records |
| `scripts/` | Image assembly, phone helpers, release pipeline |
| `app/`, `oneos/` | The OneOS Android app (in-tree) and the switch ABI |
| `docs/` | Reference documentation (`docs/devices/s25-fe.md` for S25 FE) |
| `out/`, `inputs/` | Gitignored build outputs, phone logs, Apple inputs |

## Building, testing, and phone safety

- Follow [docs/building.md](docs/building.md) for toolchain setup. Put `export PATH="$HOME/.cargo/bin:$PATH"` if `cargo`
  is not on default `PATH`.
- Host checks for Rust/host-row changes:
  - `cargo fmt --all --check` in touched workspaces
  - `cargo test -p oneios-phone -p oneios-package` (`tools/oneios-tool`)
  - `cargo test -p onebridges --lib hw::` and `cargo test -p xnuhost --lib config::` (`runtime`)
  - `sh .github/scripts/check-tracked-files.sh` and `sh .github/scripts/check-invariants.sh`
- Use `oneios-tool phone` when available; use `adb` for root checks or unsupported operations.
- **Ask approval before** installing/uninstalling an APK, staging a runtime or image, starting a switch, rebooting, or
  overwriting phone data. Uninstalling OneOS deletes its app data.
- Report build, host-test, and phone-boot results separately. Never claim hardware verification without a real S25 FE run.

## Git and releases

- Remotes: `origin` is `obviouslyvoid/obviouslydarwin`; `upstream` is `akshaynexus/OneiOS.git`. Merge/cherry-pick
  upstream deliberately: when upstream adapted a commit from us, compare the diffs before deciding — adopt any cleaner
  implementation, rollback flag, or tests if upstream improved on ours, and skip only when our tree is already ahead.
- **Inspect `git status` before starting work.** Never revert, overwrite, discard, or accidentally commit unrelated
  changes made by the user or another agent.
- **Commit your own work** as soon as it is checked, using explicit file paths (never `git add -A`). Verify with
  `git status --short` and `git log -1 --stat`.
- Use the GitHub no-reply commit email; never put a personal email in commits or external requests.
- **Ask before pushing to GitHub** — and always remind the user when local commits are ready to push so nothing is left
  unpushed by accident.
- Every release note and user-facing update summary includes a categorized changelog with commit links and notes what
  was phone-booted vs. host-tested only.
