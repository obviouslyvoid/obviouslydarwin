# Releases

## Unreleased reporting changes

- [OneOS app](https://github.com/akshaynexus/OneOS/commit/2f859b5b) streams verified private ZIP uploads.
  Local exports have no default size cap. Tracker uploads allow 100 MB compressed and 256 MiB expanded.
- The app pin includes clearer tracker errors, a 180-second upload read timeout, and a send-without-logs
  option for reports with notes when an older runtime refuses the selected log. [OneOS report fix](https://github.com/akshaynexus/OneOS/commit/ad1be88a255307fe536e084815476d36aac322d8)
- The runtime trims sensor string padding at the source and removes stray NUL bytes from existing UTF-8 session
  logs before redaction. [OneiOS runtime fix](https://github.com/akshaynexus/OneiOS/pull/276)
- [Tracker](https://github.com/akshaynexus/iOSOnAnd/commit/3d86c8a) shows admins up to 300 samples per
  opt-in session series and a fault breakdown. Public responses keep aggregate metrics.
- The tracker key (`ONEIOS_TRACKER_KEY`) is optional for fork builds. Without it the APK offers the GitHub
  fallback and cannot upload reports or opt-in telemetry to the tracker.

## obviouslydarwin releases

obviouslydarwin publishes its own releases on `obviouslyvoid/obviouslydarwin`. The OneOS app (in-tree at `app/` on
`main`) reads runtime packages, kernels and app updates from there (`OneiosReleases.REPO`) and the device list from
`main`'s `devices.json`. A release holds:

| Asset | Built from |
|---|---|
| `oneios-runtime-VERSION-arm64.tar.zst` (+ `.sha256`) | `oneios-tool build package VERSION` on this repository |
| `oneios-tool-VERSION-android-arm64` (+ `.sha256`) | the same run |
| `OneOS-oneios-VERSIONNAME-debug.apk` (+ `.sha256`) | `app/`: `scripts/build-guest-manager.sh --debug`, then `./gradlew assembleFullDebug` |

OneOS `0.5.155` bundled a boot-screen DEX that rejected the iOS supervisor's third argument. The rebuilt
DEX in a full debug build of `0.5.156` posted the boot screen on SM-S731B.
[App boot screen documentation](../app/docs/boot-status.md).

CI builds the Android runtime from this repository. It takes source-built XNU from the checksummed archives in
[`kernel/release-kernel.txt`](../kernel/release-kernel.txt) and the prebuilt guest add-ons from the OneiOS runtime
pinned in [`.github/release-guest-pin.txt`](../.github/release-guest-pin.txt). The
[staging script](../.github/scripts/stage-release-runtime.sh) verifies the checksums and checks that the guest seed
contains the pinned kernel builds. Local package builds can supply their own guest binaries using the packager’s
[build options](building.md#8-releases).

The packager reads licence texts from the pinned source checkouts: `scripts/setup/get-references.sh` for
`XnuPrelink NativeMetal metal2vulkan mesa-droidvm NativeAdreno AdrenoPM4 NativeMobileDisplay Jesvi-iOS virglrenderer`,
`kernel/fetch.sh Droid-VM-UniXNU UniXNU`, and `git -C external/UniXNU submodule update --init kits/XnuPrelink` (its
matcher fixtures include `fileset-26C5035r`). Use a Rust toolchain with the Android target installed. The package's version must be above the staged one so the app offers it as an update.

| Release | Base | Contents | Tested |
|---|---|---|---|
| `v0.1.73` | OneiOS 0.1.72 | the Galaxy S25 FE host row; the app's iOS card fix; releases from this repository | release check passed; package files equal to OneiOS 0.1.72's except the S25 FE profile; booted on the S25 FE to the lock screen and returned in place (it has the 5-second display stall the CFMS stand-in fixes) |
| `v0.1.74` | OneiOS 0.1.72 | the CFMS stand-in in the display helper (no 5-second display stalls); OneOS app 0.5.156 (boot screen fix) | release check passed; the published package booted on the S25 FE to the lock screen (CFMS stand-in registered, 195 posts in 10 s) and returned in place |

## What a release is

The fork publishes the following assets and their checksums at [obviouslydarwin releases](https://github.com/obviouslyvoid/obviouslydarwin/releases). Release CI verifies the upstream guest and kernel inputs against [the staging script](../.github/scripts/stage-release-runtime.sh) before building the fork package:

```
oneios-runtime-<version>-arm64.tar.zst             the runtime package (this repository's code)
oneios-runtime-<version>-arm64.tar.zst.sha256      one sha256sum line: "<64 hex>  <file name>"
oneios-tool-<version>-android-arm64                the package's bin/oneios-tool by itself, with the runtime (from
oneios-tool-<version>-android-arm64.sha256         the release after v0.1.9; for a developer's adb push)
OneOS-oneios-<versionName>-debug.apk               the OneOS app: the fork (submodule app/) at the head of its branch
OneOS-oneios-<versionName>-debug.apk.sha256        one sha256sum line
```

A tag push releases both. A dispatch can release the runtime only or the APK only; a release without the runtime is
never marked latest, because the app's runtime download reads `releases/latest` and refuses a release that has no
`oneios-runtime-*-arm64.tar.zst` (the fork's `OneiosReleases.parse`). The APK's names match none of the app's
runtime patterns, so the app ignores them. A release from `scripts/release/release.sh` (since 2026-12-01) has
only a changelog in its notes: every commit since the last `v` tag, each linked, plus the full-diff link. A line is
added only when the release is unusual: no runtime, no APK, no Metal plug-in, or the legacy `624bab3` Metal runtime.
The asset descriptions, CDHashes and the APK's SHA-256 and signing key are no longer repeated there: GitHub lists
the assets beside their `.sha256` files, and `runtime.json` holds the rest. After publishing, the commit list is
rewritten by hand into a categorised changelog that says for each item whether it was phone-booted (and on which
phone) or host-tested only (CLAUDE.md). A release made by CI still writes the older, longer notes.

The runtime package:

The format is the one the OneOS fork reads (`oneos/interface.md` section 1): a zstd frame (level 19, 8 MiB
window) around a ustar archive of regular files, `runtime.json` first, no top folder.

| In the package | What |
|---|---|
| `runtime.json` | manifest, below |
| `bin/xnuhost`, other `bin/*` | the booter and its helpers, arm64 Android, built from the Rust workspace `runtime/Cargo.toml` by `oneios-tool build runtime` (cargo, linked by NDK 28.2.13676358's clang; [runtime/RUST.md](../runtime/RUST.md)). Without a runtime workspace: a placeholder (`runtime/package/placeholder-xnuhost.rs`, built by rustc alone, 1104 bytes; the C one was 968) that prints `xnuhost: not built yet ...` and exits 2. Optional `bin/oneios-gunyah` (static, built when `runtime/gunyah/Cargo.toml` is present or required with `oneios-tool build package --with-gunyah`, [gunyah.md](gunyah.md)) is included when staged and recorded as `"gunyah_runner": "bin/oneios-gunyah"` in `runtime.json` (omitted when absent) |
| `bin/gpuctl`, `bin/bridgectl`, `bin/wifictl`, `bin/brightctl`, `bin/batteryctl`, `bin/thermalctl`, `bin/sensorctl`, `bin/displayctl, `bin/camctl`, `bin/encctl` | the phone checks, each a tool of its own that runs as root with One UI up (`docs/gpu.md`, `runtime/bridges/README.md`, `runtime/bridges/brightness/README.md`, `runtime/bridges/battery/README.md`, `runtime/bridges/thermal/README.md`, `runtime/bridges/sensors/README.md`, `runtime/display/README.md`, `runtime/bridges/camera/README.md`, `runtime/bridges/encoder/README.md`). The fork's **Hardware checks** screen runs them from the staged runtime (`oneios_root.sh check <id>`, the fork's `docs/oneios.md`) |
| `bin/oneios-tool` | the Rust tools (`tools/oneios-tool`) for `aarch64-linux-android`, linked for API 30 by the NDK's clang and stripped (`oneios-tool build package` step 1b, [building.md](building.md) section 4). The OneOS app runs it as root from the staged runtime, one `oneios-tool serve` per flow (`oneios_root.sh tool`, [../oneos/interface.md](../oneos/interface.md) section 9) |
| `lib/profiles/*.toml` | this repository's IPSW profiles (`profiles/`: the members' names, sizes and hashes, no Apple file), and its host records (`profiles/host-*.toml`: what is known of each host phone, read by no code; the S24 Ultra's names every model number, the SM-S928W too), for the phone's `oneios-tool serve` `fetch`: the OneOS app's Make iOS image fetches the IPSW's members with `$STAGE/runtime/lib/profiles/ios-27.0.1-iPhone18-2.toml`, and on a Galaxy A56 with `ios-16.5-a56.toml` (iOS 16.5 20F66, Apple's pins since 2026-11-23; docs/devices/a56.md; `runtime/package/test.sh` checks it is packed) (a package path has no comma; `oneios-tool build package` step 1c) |
| `lib/switches.json` | (since 2026-11-25) xnuhost's switch catalog, `oneios-tool switches --json` of the tree the package is made from (`oneios-tool build package` step 1d; the list is `runtime/switches`, from which xnuhost's `switches:` line is made): every switch of [switches.md](switches.md) with its rule, default, off value, group, title, help and phone state, and every other key of xnuhost.conf with its rule. The OneOS app's Switches screen reads it with `bin/oneios-tool switches --json --runtime DIR` and changes the image's `overlay/userland/xnuhost.conf` with `bin/oneios-tool conf` ([tools/oneios-tool/README.md](../tools/oneios-tool/README.md) "switches and conf"); `runtime/package/test.sh` checks it is packed, version 1, and reads back as the tree's catalog. About 38 KB |
| `lib/devices.json` | (since 2026-12-03, enriched 2026-12-07) host-phone manifest (`oneios-tool devices --json`): per-device models, SoCs, platforms, `takeover`, `tested`, user-facing `note`, supported `images`, and top-level `images` catalog (`24A446`, `24B156`, `20F66`). Also committed at the repo root (`devices.json`) for offline/pre-stage fetch |
| `lib/checks.json` | (since 2026-12-07) hardware-check catalog (`oneios-tool checks --json`), paired with `oneios-tool checks classify <id> --exit N\|--timeout S --kv` invoked by `oneios_root.sh check` so tool-specific stdout parsing stays in OneiOS |
| `lib/kb/<build>/*` | (since 2026-12-07) prelink pairing files (`kb.json`, `profile.toml`, `reviewed.json`, `pairs.json`, `stubs.json`, `lead.json`, `user.json`, `match/fixtures/*`) for each supported Apple build (`24A446`, `24B156`), indexed in `runtime.json` under `"kbs"`. Replaces the ~42k lines previously bundled inside the OneOS APK (`assets/kb*`) so runtime updates carry their own pairing updates |
| `scripts/*` | `runtime/scripts/*` (`scripts/oneios_switch.sh` and `scripts/oneios_return.sh`, mode `0755`), installed atomically into `$STAGE/` by `oneios_root.sh` on runtime staging/switch |
| `kernel/xnu.macho`, `kernel/xnu.macho.build.json` | the XNU that `kernel/` builds from Apple's open source, and its build record. Only when a kernel was built |
| `kernel/gpuaddon`, `kernel/<build>/gpuaddon` and their `.cdhashes` | (since 2026-11-28, issue #86; `METAL_BOOT_ADDON=1` given to `oneios-tool build package`, which `scripts/release/release.sh` sets) each Metal plug-in of `lib/guest/` plus `camera/H9ISP.mediacapture` plus the three in-tree `BSD-2-Clause-Patent` compatibility shims and FairPlay companion (`addons/liboneios-appleid.dylib`, `addons/liboneios-activation.dylib`, `addons/liboneios-location.dylib`, `addons/liboneios-fairplay.dylib`, built via `oneios-tool build guest compat` and signed with `oneios-tool ios sign`) as a boot addon (`oneios-tool ios addon --metal ... --camera ... --compat ...`, NGPUADD2, about 9.7 MB) with its `.cdhashes` list (including all four companion CDHashes): xnuhost hands the one for the image set's build to the kernel when the set has no `kernel.kc.gpuaddon` and trusts all listed CDHashes automatically, so a runtime update replaces the Metal plug-in, capture plug-in, and compatibility shims atomically ([gpu.md](gpu.md), "A runtime update brings its plug-in"; hosted `0031`, `0090`) |
| `lib/guest/NativeAdrenoMetal.bundle/*`, `lib/guest/NativeAdrenoMetal.build.json`, `lib/guest/camera/H9ISP.mediacapture`, `lib/guest/NOTICE` | the guest's own iOS plug-ins (since 2026-11-24, when `oneios-tool build package` is given `METAL_DIR` and `CAMERA_DIR`; `scripts/release/release.sh` builds them from HEAD): the Metal plug-in as `userland/metal/build.sh` leaves it, with its build record (target, CDHashes, the sources' pins), and the capture plug-in. Our builds from source, linked against stubs of the SDK, signed ad hoc; no Apple code (the check below). The phone's Make iOS image seeds them into the image it makes when the bundle's `oneios-target` is that image's ([image-format.md](image-format.md), "The Metal plug-in of an image made on the phone"). `lib/guest/NOTICE`: the licences of the sources (metal2vulkan GPL-2.0-or-later or LGPL-3.0-or-later, Mesa MIT and the rest of its LICENSING.md, NativeMetal, NativeAdreno, AdrenoPM4 MIT, Droid-VM-UniXNU, NativeMobileDisplay BSD-2-Clause-Patent; their texts from `external/`) and where their source is (URL and commit). About 36 MB unpacked |
| `lib/guest/OneiOSRadeonMetal.bundle/*`, `lib/guest/OneiOSRadeonGL.bundle/*` and their `.build.json` | the Galaxy A56's GPU plug-ins for iOS 16.5 (since 2026-11-25, when `oneios-tool build package` is given `METAL_AMD_DIR`, step 3c; `scripts/release/release.sh` builds them from HEAD, or `--metal-amd-dir DIR`, or leaves them out with `--no-metal-amd`): the Metal layer of Jesvi-iOS on Mesa radeonsi and the OpenGL ES layer (iOSPlus10's NegroniGL), each with its build record (`oneios-tool ios bundle-record`: target `iPhone10,3 20F66`, the CDHash of each Mach-O, the sources' pins). Beside the Adreno plug-in, never instead of it; checked by the same rule (our own ad hoc signed iOS code only, each file the CDHash its record lists). `lib/guest/NOTICE` adds Mesa's, Jesvi-iOS's (MIT), iOSPlus10's NegroniGL (MIT) and libdrm 2.4.133's (MIT) notices and sources. On the phone, Update the kernel (and Make iOS image) puts them into an iOS 16.5 set as `kernel.kc.gpuaddon` with their CDHashes in its `owner-trust.json` ([a56-gpu.md](devices/a56-gpu.md) 6). About 37 MB unpacked |
| `NOTICE`, `LICENSE` | licences; with a kernel, the APSL notice (`kernel/NOTICE.kernel`) |

## What is never in a release

Nothing of Apple's: no IPSW, no kernelcache, no cryptex or disk image, no trust cache, no kext, and no kernel
collection (the source-built XNU prelinked with Apple's kexts). Those are the **image set**, which each owner
builds on their own machine from Apple's restore files (`scripts/image/`), and which the app imports from a file.

`oneios-tool package` (`tools/oneios-tool/crates/oneios-package/src/pack.rs`; it was `runtime/package/pack.py` until
2026-11-13, and refuses exactly what that script refused: 91 frozen cases, `tools/oneios-tool/tests/packagepy`)
enforces this on every package, and `runtime/package/test.sh` tests it:

- by name: `kernelcache*`, `*cryptex*`, `.ipsw`, `.dmg`, `.aea`, `.img`, `.im4p`, `.img4`, `.kc`, `.trustcache`,
  `BuildManifest.plist` and the rest of `.gitignore`'s firmware names; plus Linux kernel modules (`*.ko`, `*.ko.gz`,
  `*.ko.xz`, `*.ko.zst`), so out-of-tree GPL host modules (such as Gunyah helper modules, [gunyah.md](gunyah.md)) can
  never be bundled into the MIT runtime package;
- by content: IMG4/IM4P containers, AEA archives, disk images, dyld caches, and **every Mach-O**;
- the one Mach-O allowed is our own XNU: an arm64 `MH_EXECUTE` with a build record next to it
  (`<name>.build.json`) written by `oneios-tool kernel build-record`: `builder` is `oneios-kernel`, `sha256` is the file's,
  `prelinked` and `kernelcache_kexts_added` are false, `apple_binary_inputs` is empty. A kernel collection
  (`MH_FILESET`) is refused with or without a record.
- the other Mach-Os allowed are under `lib/guest/` only: our iOS plug-ins. Each must be a thin arm64 `MH_DYLIB` or
  `MH_BUNDLE` (an executable, a kext, a kernel collection or a fat file is refused), signed ad hoc for iOS (Apple's
  own code is never ad hoc signed) with an identifier that is not `com.apple.*`; a file of `NAME.bundle` must have the
  CDHash that `NAME.build.json` beside the bundle lists for it. The Metal bundle goes whole (its `oneios-target`
  and a record of the same target), the capture plug-in only with it. On the bundle the laptop built on
  2026-11-24 (main c62f974) and on the capture plug-in the check passes; `oneios-package`'s tests and
  `runtime/package/test.sh` part 5 refuse a `com.apple.*` library that is not ad hoc, an executable, an unsigned
  library, a bundle file whose CDHash is not its record's, and a bundle without its record or target.

A refusal ends with exit code 3 and no package. CI also refuses firmware-like names, Mach-O files and files over
5 MiB in git (`.github/scripts/check-tracked-files.sh`), and a package with a member outside `runtime.json`,
`NOTICE`, `LICENSE`, `bin/`, `lib/`, `scripts/` and `kernel/xnu.macho` with its record (the runtime job, which never
checks out the fork's tree `app/`).

**The APK** carries no package set, no system image and no firmware: nothing of Apple's, Samsung's, Google's or
OPPO's. The build packs the Android package sets only with `-Poneos.packSets=true`, which CI never passes; the app
downloads them by SHA-256, and the iOS image set is imported by its owner. The APK keeps its files
content-addressed (`assets/oneos/files/<sha256>`) and names them in its own lists (`assets/oneos/sets/<set>.sha256`,
and `scripts.sha256` for the session scripts). `.github/scripts/check-apk.sh APK app/app-android/packages` (the apk
job, before the upload) unpacks every entry of the APK, prints its `assets/` with their sizes and, for a
content-addressed file, the name its hash has in those lists, and refuses it (exit 3) when an entry:

- has the SHA-256 of a package set's file (the fork's `app-android/packages/<set>.sha256` lists, 373 files on
  2026-11-15; `OneOSGuest.apk`, the fork's own in-guest app, excepted);
- has, itself or by its hash in the APK's lists, a firmware, image or OTA name: Apple's (as above), `.img`,
  `.simg`, `.erofs`, `.ext4`, `payload.bin`, `.new.dat`, Samsung's `.tar.md5`, `.pit`, `.lz4`, `sboot*.bin`, OPPO's
  `.ozip`, `.ofp`, `.ops`, an image's `.apex`, `.odex`, `.vdex`, `.oat`, or a `.tar`. The sole exception is the
  model-card asset `oneos_devpics.tar`, pinned to SHA-256
  `8fc2c066c9a92862e1c1fad73ca1849144e824be44ecfecbbdecfb76d4b6b03c`; it contains only 66 PNG/WebP device
  pictures. A changed archive hash stays blocked until its contents are reviewed;
- is a Mach-O, an IMG4 container, an AEA archive, a dyld cache or an Android sparse image, or from 1 MiB an ext4,
  erofs or APFS volume or a `.dmg`. A `CAFEBABE` file is a fat Mach-O only when its next word is under 45; a Java
  class has its version there (kotlinx-coroutines' `DebugProbesKt.bin` at the APK's top, which the first run
  refused, is one);
- is over 64 MiB (the largest real entry, the debug `guest_manager.apk`, was 45,548,812 bytes in the first run;
  the first version of the check had 32 MiB and refused it).

Tested on stand-in APKs (2026-11-15, Linux): one made of the fork's `switcher/assets` and root scripts passes, and
so do a Java class, a 45 MB file and a file with `OneOSGuest.apk`'s listed hash; one each with a `system.img`, a
sparse image, a Mach-O, a fat Mach-O, an AEA file, an Odin `.tar.md5`, an `.ozip`, an ext4 volume, a 70 MB file, a
file whose hash a set list names, and a file that the APK's own list names `vendor_boot.img` is refused. On the
real APK (fork 0.5.14, versionCode 143, 2026-11-15): the first run (43705081715) refused it for the two
false refusals above; with the fix, run 43710905603 passes it: 3310 entries, every content-addressed file named
by the APK's `scripts.sha256` (the largest `guest_manager.apk`, 45,548,812 bytes), no set file among them.

## What a release must be able to load

A package with a library or a dynamic helper that Android's linker would refuse is refused too (exit code 3, no
package). `oneios-tool build package` runs `runtime/package/elf-check.sh` on the stage, after `oneios-tool build runtime` (which runs
it on its own stage, and fails when the check does) and before the manifest: every NEEDED library of every dynamic arm64 ELF file
(`bin/liboneios-display.so`, `bin/oneios-audio`, `bin/oneios-camera`, `bin/camctl`) must be one of the NDK's API 30
stubs or a library in the package, and every undefined symbol must be defined by one of the file's NEEDED libraries
([building.md](building.md) section 4 has the rule, the check and its tests). The host tests also verify that
`bin/oneios-drm-blit` uses `/system/bin/linker64`, reading the full program header before matching the interpreter.
The package refusal names the file, the symbol and the library that has it:

```
bin/liboneios-display.so: symbol ANativeWindow_getBuffersDataSpace is in none of its NEEDED libraries (NEEDED: libandroid.so, libm.so, libdl.so, libc.so); it is in libnativewindow.so
package: refused: Android cannot load a file of the package (the lines above; runtime/package/elf-check.sh, docs/releases.md)
```

That is the library of `1f7dd1f` (PR #15): it linked, and the phone could not load it (2026-11-14: the display helper
ended with `UnsatisfiedLinkError`, the panel stayed on the OneOS splash). No tagged release has that commit
(`git tag --contains 1f7dd1f` is empty; the last tag is v0.1.8); the phone ran a build of `main`.
`runtime/package/test.sh` makes such a library (`runtime/package/elf-fault.rs`, built by rustc as a cdylib with the
NDK's clang, without `-z defs` and without `libnativewindow`), puts it in the display helper's place and expects the refusal. The check reads the files only: what it
cannot see is in [building.md](building.md) section 4.

## runtime.json

```json
{
  "format": 1, "name": "oneios-runtime", "version": "0.1.0", "arch": "arm64",
  "session_abi": 1, "image_formats": [1], "xnuhost": "bin/xnuhost",
  "git": { "commit": "<40 hex>", "dirty": false },
  "min_oneos_fork": "0.4.74",
  "placeholder": false,
  "kernel": { "path": "kernel/xnu.macho", "build_id": "...", "sha256": "...", "xnu": "xnu-12377.121.6",
              "profile": "ios-27.2.1-24B156", "record": "kernel/xnu.macho.build.json" },
  "files": [ { "path": "bin/xnuhost", "size": 1234567, "sha256": "<64 hex>", "mode": "0755" } ]
}
```

The first seven keys and `files` are the fork's format 1. When optional `bin/oneios-gunyah` is staged (`oneios-tool build package --with-gunyah`, [gunyah.md](gunyah.md)), `"gunyah_runner": "bin/oneios-gunyah"` is also emitted right after `"xnuhost"` (omitted completely when absent so existing manifests stay backward-compatible). Added by this repository: `git` (the commit the
package was built from; `dirty` when `runtime/` or `kernel/` had uncommitted changes), `min_oneos_fork`
(`runtime/package/min-oneos-fork`: the lowest version of the fork that can run this package; the oneos agent
raises it when the session ABI or the package layout changes), `placeholder` (true while `bin/xnuhost` is the
placeholder), `kernel` (null without one), `metal` (`{"bundle": "lib/guest/NativeAdrenoMetal.bundle", "record":
"lib/guest/NativeAdrenoMetal.build.json", "target": "iPhone18,2 24B156", "cdhashes": [...]}`, null without one) and `camera`
(`{"path": "lib/guest/camera", "cdhash": "..."}`, null without one): what the phone's `serve make-image` takes; and `metal_a56`
(since 2026-11-25: `{"target": "iPhone10,3 20F66", "metal": {"bundle": "lib/guest/OneiOSRadeonMetal.bundle", "record": ...},
"gl": {"bundle": "lib/guest/OneiOSRadeonGL.bundle", "record": ...}, "cdhashes": [...]}`, null without them): the Galaxy A56's
GPU plug-ins, of which the phone makes an iOS 16.5 image's `kernel.kc.gpuaddon` ([a56-gpu.md](devices/a56-gpu.md) 6). `files` lists every file except `runtime.json`.

Two iOS builds in one package (supported since 2026-11-25): `kernels` lists every kernel, the default's
first, each the `kernel` object plus `build`. In the current layout this is
`[{"path": "kernel/xnu.macho", ..., "build": "24B156"}, {"path": "kernel/24A446/xnu.macho", ...,
"record": "kernel/24A446/xnu.macho.build.json", "build": "24A446"}]` (`[]` without a kernel).
`metals` and `cameras` list every plug-in target, the default's first; the secondary files are
`lib/guest/24A446/NativeAdrenoMetal.bundle` and `lib/guest/24A446/camera`, each `cameras` entry
with its bundle's `target`. `kernel`, `metal` and `camera` name the default (24B156); consumers must
read these records instead of assuming the older 24A446-default layout. Selecting 20F66 preserves
its 24A446 kernel and pairing files. `oneios-tool build package` takes the others
from `KERNEL_MORE_DIRS` and `METAL_MORE_DIRS` (its header); `scripts/release/release.sh` passes them (below).

## Versions

- `MAJOR.MINOR.PATCH` (strict semantic versioning, enforced by `oneios-package`) for releases, and
  `MAJOR.MINOR.PATCH-(dev|rc|alpha|beta).N` for pre-releases/dev builds (`0.1.84-dev.1`, `0.1.84-rc.1`; `-ci`/`-test`
  for CI/tests only); the tag is `v` + version. Ad-hoc names (`fe6`, `0.1.74-uf1`) are refused at package time.
- A tag push is the whole release: the tag fires `release.yml` and every job after it runs by itself; a hand
  `workflow run` dispatch only picks the runtime or the APK alone.
- The APK's versionName and versionCode need no hand bump: `app/app-android/app/build.gradle.kts` counts commits
  touching `app/` since the in-tree fold (`fd12d801`) on top of 312 for `versionCode`, and formats `versionName` as
  `0.5.<183 + count>-od` (`AppUpdate` compares codes and accepts `-od` assets).
- The CI caches the pinned NDK, the Rust toolchain and cargo between runs (`actions/cache`): the first run after a
  change to the pin or `Cargo.lock` saves them, the next runs restore in seconds and skip the installs.
- 0.x while nothing boots. The minor number goes up when the session ABI, the image format or the kernel-to-booter
  interface changes; the patch number for everything else.
- `session_abi` and `image_formats` are what the fork checks at run time. A package with a new `session_abi` needs a
  new fork: raise `runtime/package/min-oneos-fork` in the same commit.
- The kernel has its own identity, the **build id** `xnu-<xnu version>-<profile>-<first 12 hex of the series hash>`
  (`oneios-tool kernel build-record`). The same sources, patches and configuration give the same id on any machine.

For the OneOS APK, the archive-name check permits the hash-pinned `oneos_devpics.tar` PNG and WebP
illustrations asset at its content-addressed path. Package-set hash checks and content checks
still apply.

