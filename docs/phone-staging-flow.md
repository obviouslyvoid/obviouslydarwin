# Stage a release on the Galaxy S25 FE

With One UI running, install the [OneOS APK](https://github.com/obviouslyvoid/obviouslydarwin/releases/latest), grant root,
and open **iOS 27**. Use **Make iOS image** to build the S25 FE image, or import a matching image set. The commands
below use adb, GitHub CLI, and the [host CLI](building.md#build-from-one-cli) on `PATH`.

```sh
adb shell su -c id
oneios-tool phone status
```

The root check must report `uid=0`. Re-establish temporary root after a restart. If multiple devices are attached, set `ANDROID_SERIAL` to the S25 FE's adb serial.

## Stage the runtime

In OneOS, select **Get the runtime**. To stage the runtime over adb, use `sha256sum` or `shasum` and tar with
zstd support. This example selects the latest release. Set `release_tag` to a specific published tag to stage that release.

```sh
(
  set -e
  repo=obviouslyvoid/obviouslydarwin
  if [ -z "${release_tag:-}" ]; then
    release_tag=$(gh release view --repo "$repo" --json tagName --jq .tagName)
  fi
  version=${release_tag#v}
  asset="oneios-runtime-$version-arm64.tar.zst"
  work=$(mktemp -d)
  gh release download "$release_tag" --repo "$repo" \
    --pattern "$asset" --pattern "$asset.sha256" --dir "$work"
  cd "$work"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "$asset.sha256"
  else
    shasum -a 256 -c "$asset.sha256"
  fi
  mkdir runtime
  tar --zstd -xf "$asset" -C runtime
  oneios-tool phone stage runtime "$work/runtime"
)
```

## Kernel updates and rollback

If the staged runtime changes the XNU binary for the image’s iOS build, use **Update the kernel**, then
**Activate the phone-built kernel** in OneOS. Prelinking uses the staged runtime’s XNU and matching pairing records with Apple’s
kernelcache. A reused build ID can still refer to a changed binary. The app keeps the previous kernel in
`kernel.prev/` and offers **Restore the kept kernel set**. Use `oneios-tool phone image-check` again after
activating or restoring. If the check reports a mismatch for `kernel.kc.hashes`, stop before switching.
Activation updates `image.sha256` for that file. If the image manifest lists the file, it can still carry the previous
hash. Run `oneios-tool phone sums` to inspect the staged hashes, and use the kept kernel set to roll back. See
[image format](image-format.md) and [runtime contents](releases.md).

## Verify, switch, and return

```sh
oneios-tool phone status
oneios-tool phone image-check
```

Check that the host is `galaxy-s25-fe` and the image check passes. The S25 FE boot record covers `24B156`.

```sh
oneios-tool phone switch
oneios-tool phone log --markers --follow
```

A first-frame marker can be the Apple logo. Confirm the Lock Screen on the panel. Stop following the log with Ctrl+C and request the in-place return.

```sh
oneios-tool phone return
oneios-tool phone status
```

### Collect logs

Use `oneios-tool phone log --save xnuhost.log` for the host log and `oneios-tool log summary xnuhost.log` for
boot markers and panic counts. Use `oneios-tool phone pull-log OUT_DIR` after returning if the live iOS Data
store has not checkpointed the current boot yet.

See the [S25 FE device reference](devices/s25-fe.md#verified-on-the-phone) for on-device verification and [the CLI reference](../tools/oneios-tool/README.md) for command details.
