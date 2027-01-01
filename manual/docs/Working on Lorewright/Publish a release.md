---
components: [guide]
status: done
summary: Build the Windows installer on Linux and publish it, with or without GitHub Actions
area: "[[Working on Lorewright]]"
audience: developer
uses:
  - "[[Updates]]"
covers:
  - scripts/release-local.sh
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Publish a release

Normally nothing needs doing: the release workflow builds and publishes a pre-release (the
"latest" channel) on every push to main, and a stable release on every `v*` tag, to
[ABostrom/lorewright](https://github.com/ABostrom/lorewright/releases). To cut a stable release,
push a tag such as `v2.1.0` on a commit of main whose own build went through: the build takes its version from the tag. The same run makes the Microsoft Store package, which is uploaded by
hand: `packaging/store/README.md` has the steps. The script below is the fallback for when Actions can't run.

The Linux app and command line tool are built by `scripts/package-linux.sh` on Ubuntu 22.04
(`.github/workflows/linux.yml`), opened once with `scripts/try-linux-app.sh`, and added to the release
after the Windows app. The script below doesn't make the Linux app.

Before tagging, see whether plugins can use anything new since the last release. If so, raise the version of
the plugin interface, as the end of `docs/Packages.md` says.

## Steps

1. `scripts/release-local.sh --setup` once: MinGW, Wine, .NET and vpk, wasm-bindgen.
2. `scripts/release-local.sh` builds what the release workflow builds (the Velopack installer and
   update package, the zip, the Linux CLI) and publishes it to `ABostrom/lorewright` as the
   "latest" pre-release. `--stable` publishes the version in `Cargo.toml` as a stable release.
3. Where the machine can build but not publish: `--no-publish` builds into `dist/`; copy `dist/` and
   the script to a machine signed in to `gh` and run `--publish-only` there.

The Mac app has its own workflow, `mac.yml`: when a release is out it builds the app with
`scripts/package-mac.sh`, installs it, opens it on this manual, and adds it to that release. If that
fails, the release simply has no Mac app. `scripts/package-mac.sh` says how to sign it once there is
an Apple Developer ID.

The Windows app is cross-compiled for `x86_64-pc-windows-gnu`; GPUI's Direct3D shaders are compiled
by Microsoft's `fxc.exe` under Wine and cached.
