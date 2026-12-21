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
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Publish a release

## Steps

1. `scripts/release-local.sh --setup` once: MinGW, Wine, .NET and vpk, wasm-bindgen.
2. `scripts/release-local.sh` builds what the release workflow builds (the Velopack installer and
   update package, the zip, the Linux CLI) and publishes it to `ABostrom/lorewright-releases` as the
   "latest" pre-release. `--stable` publishes the version in `Cargo.toml` as a stable release.
3. Where the machine can build but not publish: `--no-publish` builds into `dist/`; copy `dist/` and
   the script to a machine signed in to `gh` and run `--publish-only` there.

The Windows app is cross-compiled for `x86_64-pc-windows-gnu`; GPUI's Direct3D shaders are compiled
by Microsoft's `fxc.exe` under Wine and cached. The release workflow runs only on `v*` tags or by
hand.
