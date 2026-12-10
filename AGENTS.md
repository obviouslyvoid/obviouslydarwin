# Rules for working on obviouslydarwin

Read this first, then `README.md` and the `docs/` pages for the area you work on. These rules apply to people and AI
agents alike. `CLAUDE.md` is a symlink to this file: edit `AGENTS.md` only.

## What this repository is

- **obviouslydarwin** runs iOS 27 next to One UI on the **Galaxy S25 FE** (`SM-S731B`, `r13s`, Exynos 2400,
  `s5e9945`, Xclipse 940), without flashing: XNU runs as a Linux process (`xnuhost`) on One UI's own kernel, and a
  hold of Volume Up + Volume Down returns to One UI in place. `docs/architecture.md` explains the parts.
- It is **a fork of OneiOS** (`akshaynexus/OneiOS`, MIT), built around the Snapdragon Galaxy S24 Ultra. The
  repository is `obviouslyvoid/obviouslydarwin`. The S25 FE's facts, status and open questions are in
  `docs/devices/s25-fe.md`.
- The **OneOS app** (the Android app that downloads, stages and switches) is the `app/` submodule. Its source lives
  in this same repository, on branch `app` (`.gitmodules`), carrying the history of `akshaynexus/OneOS` (branch
  `oneios`, itself a fork of `fahadalijaved/OneOS`). App changes are committed in `app/` and pushed to branch `app`;
  the main branch then records the new `app/` commit. Do not create a separate GitHub repository for the app.

## The name

- The project's name is **obviouslydarwin**, always lowercase, in everything a person reads: `README.md`, docs
  titles, this file, the app's visible text, release titles.
- Technical identifiers keep OneiOS's `oneios` prefix: `oneios-tool`, crate and binary names, `/data/local/tmp/oneios`,
  `oneios-*` boot arguments, kernel patches (`oneios-hosted`), the runtime package, the app's package and class names.
  They are an ABI shared by the runtime, the kernel and the app; renaming them breaks compatibility with OneiOS's
  releases. Do not rename them.
- "OneiOS" stays where it means the upstream project (credits, upstream links, upstream releases).

## Documentation

- **`docs/` is the project's durable memory.** Keep all project knowledge there. `HANDOFF*.md` files are
  gitignored and optional for starting a new chat, but nothing may depend on or link to them: everything in a
  handoff must already be in `docs/` (or git history). No `STATUS.md`, `NOTES.md`, `TODO.md` or plan files.
- **Write reference documentation, not diaries or session reports.** Explain how things work and what is true now,
  for a reader who was not in the session.
  - Structure by topic (overview, how it works, how to build or run it, verified results, failed approaches, open
    questions), not chronologically.
  - No "the user reported/asked/confirmed", "the previous agent", "next session", "today we tried". State the fact
    and how it was checked ("booted on the S25 FE with runtime 0.1.72").
  - Mark facts as `[F]` read on a phone or in a source, `[I]` inferred, `[U]` unknown until measured. Mark anything
    not verified on hardware.
  - Record failed approaches briefly on the page they belong to, so nobody repeats them.
- **Update docs in the same commit as the work.** A change is not done until the matching page says so:

  | You changed | Update |
  |---|---|
  | How far the S25 FE boots, what works on it | `docs/devices/s25-fe.md` and the `README.md` device row |
  | A host row (`runtime/bridges/hw/host_device.rs`) | its `docs/devices/<device>.md`, `profiles/host-*.toml`, regenerate `devices.json` |
  | A build or run step, a script's options, an output path | `docs/building.md` (and the script's header comment) |
  | How the parts fit together | `docs/architecture.md` |
  | xnuhost, the loader, the device tree, `hostcall.h` | `docs/booter.md` |
  | A kernel patch | `kernel/patches/oneios-hosted/series` comments and its `README.md` |
  | The image set, an IPSW profile | `docs/image-format.md` |
  | Root tweaks, daemon policy, device identity, guest helpers | `docs/userland.md` |
  | A hardware bridge or driver | `docs/hardware.md` and the bridge's `README.md` |
  | The GPU path | `docs/gpu.md` |
  | A runtime or xnuhost switch | `docs/switches.md` |
  | The runtime package, releases, CI, the `app/` submodule | `docs/releases.md` (and `oneos/interface.md` for the switch ABI) |
  | `oneios-tool` | `tools/oneios-tool/README.md` and `docs/building.md` |
  | A reference repo or pin | `docs/references.md`, `scripts/setup/get-references.sh` |

- **Edit the page, do not append to it.** When a fact changes, rewrite the sentence that states it and delete what it
  replaces; never add a newer paragraph below an older one that now contradicts it. Before adding a section, look
  for the one that already covers the topic and fold the new fact into it. Remove anything that is no longer true or
  no longer useful (a superseded result, a workaround for a fixed bug, a device this repository dropped). Merge two
  pages that cover the same area; split a page only when it holds two distinct areas. A page should read as written
  in one go for today's state, not as a log of edits.
- Keep pages focused and link between them instead of duplicating. Device pages live in `docs/devices/`; general
  pages stay in `docs/`. Add a page only for a distinct area.
- `docs/history.md` lists the working notes removed from upstream's `docs/` and how to read them from git. Do not
  add new notes there or restore them; move a still-true fact into the right reference page instead.
- No emojis in `README.md` or docs. Plain status words: `Works`, `In progress`, `Not working`.

## Where things go

| What | Where |
|---|---|
| Runtime: xnuhost, loader, display helper, hardware bridges, switches | `runtime/` |
| Hosted XNU build, kernel patch series, prelink | `kernel/` |
| iOS-side drivers for the host bridges | `drivers/` |
| iOS userland tweaks, Metal and camera plug-ins | `userland/` |
| `oneios-tool` (the one build and phone CLI), probes | `tools/` |
| IPSW manifests and host-device records | `profiles/` |
| Shell helpers: image assembly, phone, release | `scripts/` |
| The OneOS app (submodule) and its switch ABI | `app/`, `oneos/` |
| Build output, phone logs, baselines | `out/` (gitignored) |
| Apple inputs (IPSW pieces, kernelcaches) | `inputs/` (gitignored) |

No new top-level folders, no session-named or date-named files or folders, no duplicate copies of the repository:
use git branches.

## Hard rules

- **No Apple files in git or in releases.** IPSWs, cryptexes, kernelcaches, `kernel.kc`, the image set, device
  trees and anything built from them stay in `out/` and `inputs/`. `oneios-tool build package` refuses them.
- **The way back to One UI must always work.** xnuhost and its helpers never grab the side keys exclusively, run
  realtime threads, leave their namespace or cgroup, lower their OOM score, write under `/sys/power`, or reboot
  (`oneos/interface.md`). Phone tools restore what they change.
- **Fix the cause, no glue and no forcing.** Never make something "work" by hiding a check, forcing a UI element to
  appear, hard-coding a result, or adding a setting the user must toggle. Find why it fails and fix that in the
  component that owns it (a host row, the app, a bridge). If the real fix is large, say so and say what it takes.
- **Device defaults belong in the host row** (`runtime/bridges/hw/host_device.rs`, mirrored in
  `tools/oneios-tool/crates/oneios-phone/src/host.rs`), not in a hand-edited `xnuhost.conf`. A row holds only
  settings that already exist as options. A row whose SoC is shared with another phone is `STRICT` (model, codename
  and SoC must all agree); the S25 FE's is, because the Exynos S24 / S24+ share `s5e9945`.
- **Do not change another phone's defaults** to make the S25 FE work. Scope every device change to its row.
- **No Python.** Tools are `oneios-tool` (Rust) or plain POSIX shell; JSON in a script goes through
  `oneios-tool json`. Pinned third-party build internals (Mesa, UniXNU) are the only exception.
- **One Rust build interface.** New build steps go into `tools/oneios-tool` as `oneios-tool build <component>`, also
  reachable from `oneios-tool build all`. No second way to build the same thing.
- **Run `cargo fmt --all` after every Rust edit** in each touched workspace (`runtime`, `tools/oneios-tool`,
  `tools/oneios-gui`, `tools/sapd`) and check `cargo fmt --all --check` before committing.
- **Guard XNU diagnostic hooks before any dereference.** In `kernel/patches/oneios-hosted/`, a hook checks its
  boot-arg gate before evaluating arguments or casting an IOKit/XNU pointer. Kernel changes go under
  `#if XNU_HOSTED` as a numbered patch; never silence an assert without a written reason.

## Building on this machine

- Linux (Fedora), 12 cores. **Limit builds to 8 jobs at low priority** so the desktop stays usable:
  `CARGO_BUILD_JOBS=8 nice -n 19 cargo ...`, `nice -n 19 ./gradlew --max-workers=8 ...`. All 12 cores makes the
  machine unusable; 4 is needlessly slow.
- Long jobs (builds, host tests) run in the background with their output in a log file; read the log when the job
  ends. No `sleep` or polling loops.
- Host tests for a host-row change: `cargo test -p oneios-phone` (in `tools/oneios-tool`),
  `cargo test -p onebridges --lib hw::` and `cargo test -p xnuhost --lib config::` (in `runtime`),
  `sh scripts/port/test-verify-host.sh`, `git diff --check`. `kb::tests::every_build_has_its_records` needs the
  XnuPrelink reference checkout (`scripts/setup/get-references.sh`) and fails without it.
- The OneOS app needs JDK 21 (Fedora 45 ships only 25; use a local Temurin 21 via `JAVA_HOME`) and a GitHub token
  with `read:packages` for the One UI design libraries (`GH_PACKAGES_USER`, `GH_PACKAGES_TOKEN`, e.g. from
  `gh auth token`). Build the guest manager first: `scripts/build-guest-manager.sh --debug`, then
  `./gradlew assembleFullDebug` in `app-android/`.
- The Android runtime (`oneios-tool build runtime STAGE`) needs the NDK at `~/Android/Sdk/ndk/28.2.13676358`, the
  Rust targets `aarch64-linux-android` and `aarch64-unknown-none`, the pinned GPU renderer
  (`scripts/setup/get-references.sh virglrenderer`, into `external/`), and `javac` on `PATH` (the same local JDK 21)
  for the display helper's dex.
- Check a new `xnuhost` on the phone without staging it: push it to a temporary path and run
  `xnuhost --host-info` as root; it prints the host row it picks (`device=galaxy-s25-fe`). Delete the copy after.
- No qemu boots to check a change: the phone is the test.

## The phone

- Galaxy S25 FE, `SM-S731B`, firmware `S731BXXU9CZIF`, locked bootloader. Root is **KernelSU in jailbreak mode:
  temporary**. A reboot clears it, and only the user can re-root.
- **Before any phone step, check root:** `adb shell su -c id` must answer `uid=0`. If `su` is missing, the phone
  rebooted: ask the user to re-root. Never run the root exploit tools in `/data/local/tmp`, never reboot the phone
  without asking.
- Phone work goes through `oneios-tool phone` (`status`, `hw`, `cpu`, `stage`, `switch`, `return`, `conf`, `log`,
  `pull-log`). Use plain `adb` only where the CLI has no command yet.
- Ask before installing or uninstalling the app, staging a runtime or image, starting a switch, or anything
  destructive. Uninstalling the app deletes its data.
- `/dev/kvm` works with root on this phone (a Fedora guest booted to a serial console), so the opt-in
  `vm-backend=kvm` path (`docs/gunyah.md`) is a later option. Hosted (`vm-backend=xnuhost`) comes first.
- Report what was verified on the phone separately from what was only built or host-tested.

## Git

- Remotes: `origin` is `obviouslyvoid/obviouslydarwin`. Add upstream as `upstream`
  (`https://github.com/akshaynexus/OneiOS.git`) to pull its changes; merge them deliberately, never automatically.
- **Commit your own work, without being asked.** Every logical change (code, docs, or both) is committed by the
  agent that made it, as soon as it is done and checked, not left in the working tree for the user. A turn or task
  is not finished while `git status` shows changes you made: before reporting, commit them, then run
  `git status --short` and `git log -1 --stat` and check that every file you edited, docs pages included, is in a
  commit. Do not say a page was updated unless that commit contains it. If something must stay uncommitted (a
  half-done experiment, a file under `out/`), say which files and why.
- Commit every logical change with a message saying what changed and why, and what was tested (host-tested or
  booted). Commit with explicit paths, never `git add -A`. Commit before moving or deleting tracked files.
- In the `app/` submodule, commit there first and push branch `app` when you push `main`, so the recorded `app/`
  commit exists on GitHub.
- Commits use the GitHub no-reply address; never put a personal email in a commit or any request to an outside
  service.
- Work on a branch (`port/s25-fe`, ...) and merge into `main` once it is tested. Push only when the user asks.

## Working with the user

- Be concise. Check anything inspectable over adb or in the code yourself instead of asking, and do the work
  yourself instead of handing the user commands to run.
- Before claiming a cause, read the code that decides it. Say plainly when an earlier statement was wrong.
- Do not shrink or defer the task asked for. If a step needs the user (a sign-in, a permission, re-rooting), say
  exactly what and why in one go.
