#!/usr/bin/env bash
# Build the Linux app as an AppImage that updates itself, and the command line tool. Run it on Linux
# with Rust, .NET 8 and the two web targets, after scripts/build-web.sh (see .github/workflows/linux.yml):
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

tar -czf dist/lorewright-linux-x64.tar.gz -C "$cli" lorewright packages
command -v vpk >/dev/null || dotnet tool install -g vpk ${VPK_VERSION:+--version "$VPK_VERSION"}
vpk pack --packId Lorewright --packVersion "$version" --packDir "$app" --mainExe Lorewright \
  --packTitle Lorewright --packAuthors "Aaron Bostrom" --icon assets/logo-512.png --categories Office \
  --outputDir dist/releases-linux
ls -la dist/*.tar.gz dist/releases-linux
