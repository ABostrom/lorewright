#!/usr/bin/env bash
# Build Lorewright's releases on this machine and publish them, without GitHub Actions.
# Normally release.yml does this on every push to main; this is the fallback.
# Runs on Linux (or WSL): the Windows app is cross-compiled with MinGW, and GPUI's Direct3D
# shaders are compiled with Microsoft's own fxc.exe under Wine, so they come out byte for byte
# the same as on a Windows runner.
#
#   scripts/release-local.sh --setup        # install what it needs (Ubuntu/Debian, once)
#   scripts/release-local.sh                # build, then publish a pre-release ("latest" channel)
#   scripts/release-local.sh --no-publish   # build only; everything lands in dist/
#   scripts/release-local.sh --stable       # publish the version in Cargo.toml as a stable release
#   scripts/release-local.sh --publish-only # publish what an earlier --no-publish run left in dist/
#
# Claude's cloud sessions may build but not create releases, so there the build runs with
# --no-publish and dist/ is copied to a machine signed in to gh (Git Bash on Windows works), which
# runs --publish-only.
#
# What it publishes, the same as release.yml did on main:
#   - a Velopack release v<version> (Setup.exe, Portable.zip, the update package) that installed
#     copies update to; pre-releases are v<a>.<b>.<c+1>-pre.<n>, just above the newest v* tag (2.0.0-pre.<n> until v2.0.0)
#   - Lorewright-windows-x64.zip and lorewright-linux-x64.tar.gz on the "latest" pre-release
#
# Where: $RELEASES_REPO (default ABostrom/lorewright, where the app looks for updates).
# GitHub access goes through `gh api`, so sign in with `gh auth login` (or set GH_TOKEN) first.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD

REPO="${RELEASES_REPO:-ABostrom/lorewright}"
OLD_REPO=ABostrom/lorewright-releases # where releases went before the repo was public
TARGET=x86_64-pc-windows-gnu
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/lorewright-release"
SDK_VERSION=10.0.28000.3231 # Microsoft.Windows.SDK.CPP on nuget.org, for fxc.exe
WASM_BINDGEN=0.2.130

publish=1 stable=0 setup=0 only=0
for a in "$@"; do
  case "$a" in
    --no-publish) publish=0 ;;
    --stable) stable=1 ;;
    --setup) setup=1 ;;
    --publish-only) only=1 ;;
    -h|--help) sed -n '2,25p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

step() { echo; echo "==> $*"; }
die() { echo "error: $*" >&2; exit 1; }

if [ "$setup" = 1 ]; then
  step "Installing the tools (needs sudo)"
  sudo apt-get update -q
  sudo apt-get install -y -q mingw-w64 wine64 dotnet-sdk-8.0 zip unzip curl \
    libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libx11-xcb-dev libxcb1-dev \
    libfontconfig-dev libfreetype-dev
  rustup toolchain install stable
  rustup target add "$TARGET" wasm32-unknown-unknown wasm32-wasip2
  cargo install --locked wasm-bindgen-cli --version "$WASM_BINDGEN"
  dotnet tool install -g vpk || dotnet tool update -g vpk
  echo "Done. Add ~/.dotnet/tools to PATH if vpk is not found."
  exit 0
fi

if [ "$only" = 1 ]; then
  command -v gh >/dev/null || die "gh is missing (needed to publish)"
  v=$(sed -n 's/.*"Version": *"\([^"]*\)".*/\1/p' dist/releases/releases.win.json 2>/dev/null | head -1)
  [ -n "$v" ] || die "no build in dist/releases: run with --no-publish first"
  case "$v" in *-pre.*) ;; *) stable=1 ;; esac
  echo "Publishing the build in dist/: $v"
else
export PATH="$PATH:$HOME/.dotnet/tools:$HOME/.cargo/bin"
for t in cargo rustup x86_64-w64-mingw32-gcc wasm-bindgen vpk zip unzip curl; do
  command -v "$t" >/dev/null || die "$t is missing: run scripts/release-local.sh --setup"
done
[ -x /usr/lib/wine/wine64 ] || command -v wine64 >/dev/null || die "wine64 is missing: run --setup"
for t in "$TARGET" wasm32-wasip2; do
  rustup target list --installed | grep -q "$t" || die "rustup target $t is missing: run --setup"
done
if [ "$publish" = 1 ]; then command -v gh >/dev/null || die "gh is missing (needed to publish)"; fi

# ---------------------------------------------------------------------------------------------
step "GPUI's Direct3D shaders (fxc.exe under Wine)"
# gpui_renderer_d3d11's build script embeds precompiled shaders; off Windows it takes them from
# GPUI_SHADERS_DIR. They depend only on its shaders.hlsl, so they are cached per crate version.
cargo fetch -q
d3d=$(cargo metadata --format-version 1 | python3 -c '
import json, sys
for p in json.load(sys.stdin)["packages"]:
    if p["name"] == "gpui_renderer_d3d11":
        print(p["version"], p["manifest_path"]); break')
[ -n "$d3d" ] || die "gpui_renderer_d3d11 not found in the dependency graph"
d3d_version=${d3d%% *}
hlsl="$(dirname "${d3d#* }")/src/shaders.hlsl"
SHADERS="$CACHE/shaders/$d3d_version"
if [ ! -f "$SHADERS/polychrome_sprite_ps.cso" ]; then
  fxc="$CACHE/fxc/$SDK_VERSION"
  if [ ! -f "$fxc/fxc.exe" ]; then
    echo "Fetching fxc.exe from Microsoft.Windows.SDK.CPP $SDK_VERSION (nuget.org, ~160 MB, once)"
    mkdir -p "$fxc"
    curl -fsSL -o "$fxc/sdk.nupkg" \
      "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.cpp/$SDK_VERSION/microsoft.windows.sdk.cpp.$SDK_VERSION.nupkg"
    unzip -q -j -o "$fxc/sdk.nupkg" "c/bin/${SDK_VERSION%.*}.0/x64/fxc.exe" \
      "c/bin/${SDK_VERSION%.*}.0/x64/d3dcompiler_47.dll" -d "$fxc"
    rm "$fxc/sdk.nupkg"
  fi
  wine=/usr/lib/wine/wine64; [ -x "$wine" ] || wine=$(command -v wine64)
  mkdir -p "$SHADERS.tmp" "$CACHE/wineprefix"
  cp "$hlsl" "$SHADERS.tmp/shaders.hlsl"
  for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in vertex:vs fragment:ps; do
      suffix=${stage#*:}
      # A clean environment: Wine 9 crashes on start with some proxy and agent variables set.
      (cd "$SHADERS.tmp" && env -i HOME="$HOME" PATH=/usr/bin:/bin WINEPREFIX="$CACHE/wineprefix" WINEDEBUG=-all \
        "$wine" "$fxc/fxc.exe" /nologo /T "${suffix}_4_1" /E "${module}_${stage%%:*}" \
        /Fo "${module}_${suffix}.cso" /O3 shaders.hlsl >/dev/null) \
        || die "fxc failed on ${module}_${stage%%:*}"
    done
  done
  rm "$SHADERS.tmp/shaders.hlsl"
  mv "$SHADERS.tmp" "$SHADERS"
fi
export GPUI_SHADERS_DIR="$SHADERS"
echo "    $SHADERS"

# ---------------------------------------------------------------------------------------------
step "Version"
if [ "$stable" = 1 ]; then
  v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
else
  git fetch --tags --force --quiet origin 2>/dev/null || true
  last=$(git tag -l 'v[0-9]*' --sort=-v:refname | head -1)
  # The build number carries on from the newest pre-release already published (Actions' run
  # numbers, then these), so installed copies always see the new one as newer.
  n=$( { gh api "repos/$REPO/releases?per_page=100" --jq '.[].tag_name' 2>/dev/null
         gh api "repos/$OLD_REPO/releases?per_page=100" --jq '.[].tag_name' 2>/dev/null || true; } \
    | sed -n 's/.*-pre\.\([0-9]*\)$/\1/p' | sort -n | tail -1)
  n=$(( ${n:-0} + 1 ))
  coming=2.0.0 # as COMING in release.yml: until it is tagged, builds are its pre-releases
  if [ -z "$(git tag -l "v$coming")" ]; then
    v="$coming-pre.$n"
  elif [ -z "$last" ]; then
    v="0.1.$n"
  else
    IFS=. read -r a b c <<< "${last#v}"; c="${c%%-*}"
    v="$a.$b.$((c + 1))-pre.$n"
  fi
fi
echo "    $v"
# Stamp it into the build so the app's log and file details match the installer, and put the
# manifest back afterwards.
cp Cargo.toml "$CACHE/Cargo.toml.bak"; cp Cargo.lock "$CACHE/Cargo.lock.bak"
restore() { cp "$CACHE/Cargo.toml.bak" "$ROOT/Cargo.toml"; cp "$CACHE/Cargo.lock.bak" "$ROOT/Cargo.lock"; }
trap restore EXIT
sed -i "0,/^version = \".*\"/s//version = \"$v\"/" Cargo.toml

# ---------------------------------------------------------------------------------------------
step "The core as WebAssembly (for \`lorewright site\`)"
sh scripts/build-web.sh

# Stripped: MinGW keeps DWARF in the .exe itself (MSVC puts it in a .pdb), which would double its
# size. Two cargo runs, not one: built together, the CLI picks up the app's features and drags
# GPUI in, which GNU ld cannot drop the way MSVC's linker does (20 MB CLI instead of 68 MB).
export CARGO_PROFILE_RELEASE_STRIP=symbols
step "Windows app ($TARGET)"
cargo build --release --target "$TARGET" -p lorewright-app
step "Windows CLI ($TARGET)"
cargo build --release --target "$TARGET" -p lorewright

step "Linux CLI"
cargo build --release -p lorewright

# ---------------------------------------------------------------------------------------------
step "Packaging"
rm -rf dist && mkdir -p dist/Lorewright
cp "target/$TARGET/release/lorewright-app.exe" dist/Lorewright/Lorewright.exe
cp "target/$TARGET/release/lorewright.exe" dist/Lorewright/lorewright-cli.exe
cp README.md LICENSE dist/Lorewright/
# Lorewright's own plugins as packages, compiled for each system, beside its programs. The Linux CLI
# starts every one of them; the Windows ones are the same code.
mkdir dist/linux && cp target/release/lorewright dist/linux/
pack() { cargo run --release -p lorewright-plugin-host --example pack -- packages "$1" --compile "$2"; }
pack dist/linux/packages x86_64-unknown-linux-gnu
dist/linux/lorewright plugins --check
pack dist/Lorewright/packages "$TARGET"
(cd dist && zip -qr Lorewright-windows-x64.zip Lorewright)
tar -czf dist/lorewright-linux-x64.tar.gz -C dist/linux lorewright packages
vpk '[win]' pack --packId Lorewright --packVersion "$v" --packDir dist/Lorewright --mainExe Lorewright.exe \
  --packTitle Lorewright --packAuthors "Aaron Bostrom" --icon assets/lorewright.ico --outputDir dist/releases
ls -l dist dist/releases

fi

[ "$publish" = 1 ] || { echo; echo "Built $v in dist/ (not published)."; exit 0; }

# ---------------------------------------------------------------------------------------------
# Uploads go to uploads.github.com through `gh api`, which takes a full URL.
upload() { # release-id file
  local name; name=$(basename "$2")
  gh api -X POST "https://uploads.github.com/repos/$REPO/releases/$1/assets?name=$name" \
    -H "Content-Type: application/octet-stream" --input "$2" --jq .name >/dev/null
  echo "    uploaded $name"
}

step "Publishing Lorewright $v to $REPO"
pre=true; [ "$stable" = 1 ] && pre=false
gh api "repos/$REPO/releases/tags/v$v" >/dev/null 2>&1 && die "release v$v already exists in $REPO"
id=$(gh api -X POST "repos/$REPO/releases" -f tag_name="v$v" -f name="Lorewright $v" \
  -F prerelease=$pre -F draft=true --jq .id)
# What `vpk upload github` sends: everything vpk made but its own list of them.
for f in dist/releases/*; do [ "$(basename "$f")" = assets.win.json ] || upload "$id" "$f"; done
# Published only once every file is there, so no installed copy sees a half-uploaded release.
gh api -X PATCH "repos/$REPO/releases/$id" -F draft=false --jq .html_url

if [ "$stable" = 0 ]; then
  step "Refreshing the \"latest\" pre-release"
  latest=$(gh api "repos/$REPO/releases/tags/latest" --jq .id 2>/dev/null || true)
  if [ -z "$latest" ]; then
    latest=$(gh api -X POST "repos/$REPO/releases" -f tag_name=latest -f name="Latest build" -F prerelease=true \
      -f body="Built from the newest commit on main. Download the zip, unzip it anywhere and run Lorewright.exe." --jq .id)
  fi
  for f in Lorewright-windows-x64.zip lorewright-linux-x64.tar.gz; do
    old=$(gh api "repos/$REPO/releases/$latest/assets" --jq ".[] | select(.name == \"$f\") | .id")
    [ -n "$old" ] && gh api -X DELETE "repos/$REPO/releases/assets/$old"
    upload "$latest" "dist/$f"
  done
fi
echo; echo "Published Lorewright $v."
