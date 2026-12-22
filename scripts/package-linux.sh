#!/usr/bin/env bash
# Build the Linux app as an AppImage that updates itself, and the command line tool. Run it on Linux
# with Rust, .NET 8, patchelf, squashfs-tools and the two web targets, after scripts/build-web.sh (see .github/workflows/linux.yml):
#
#   scripts/package-linux.sh <version>
#
# dist/releases-linux holds what Velopack publishes (Lorewright.AppImage and the update), and
# dist/lorewright-linux-x64.tar.gz the tool. They run on systems with a glibc as new as the one here
# or newer, so releases are built on an old one. VPK_VERSION is the version of vpk to use, if not the newest.
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?give a version}"
export PATH="$PATH:$HOME/.dotnet/tools"
for t in cargo dotnet patchelf mksquashfs strip; do
  command -v "$t" >/dev/null || { echo "$t is missing" >&2; exit 1; }
done

# Two runs, not one: built together, the tool takes on the app's features and drags the windows in.
cargo build --release -p lorewright-app
cargo build --release -p lorewright

rm -rf dist/linux dist/releases-linux
app=dist/linux/app cli=dist/linux/cli
mkdir -p "$app" "$cli"
cp target/release/lorewright-app "$app/Lorewright"
cp target/release/lorewright "$cli/"
cp README.md LICENSE "$app/"
# Lorewright's own plugins, compiled, beside each program, which look for them there.
cargo run --release -p lorewright-plugin-host --example pack -- \
  packages "$cli/packages" --compile x86_64-unknown-linux-gnu
cp -r "$cli/packages" "$app/"
"$cli/lorewright" plugins --check
strip "$app/Lorewright" "$cli/lorewright"
# Libraries of the window's that not every desktop has. The two libxkbcommon ones read each other's
# insides, so they go together: one from here with a newer system's other one crashes. Found by a path in the program, not by
# LD_LIBRARY_PATH, which git and the browser would get from it too.
mkdir "$app/lib"
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  cp -L "$(ldconfig -p | awk -v l="$lib" '$1 == l && /x86-64/ {print $NF; exit}')" "$app/lib/"
done
patchelf --set-rpath '$ORIGIN/lib' "$app/Lorewright"
patchelf --set-rpath '$ORIGIN' "$app/lib/"*

tar -czf dist/lorewright-linux-x64.tar.gz -C "$cli" lorewright packages
command -v vpk >/dev/null || dotnet tool install -g vpk ${VPK_VERSION:+--version "$VPK_VERSION"}
vpk pack --packId Lorewright --packVersion "$version" --packDir "$app" --mainExe Lorewright \
  --packTitle Lorewright --packAuthors "Aaron Bostrom" --icon assets/logo-512.png --categories Office \
  --outputDir dist/releases-linux
ls -la dist/*.tar.gz dist/releases-linux
