#!/usr/bin/env bash
# Build Lorewright.app, for Apple and Intel Macs both, and its installer. Run it on a Mac with Rust,
# .NET, and the two web targets (see release.yml):
#
#   scripts/package-mac.sh <version> [--no-installer]
#
# dist/mac/Lorewright.app is the app; dist/releases-mac holds what Velopack publishes (the installer,
# a zip of the app, and the update). VPK_VERSION is the version of the vpk tool to use, if not the newest.
#
# Without an Apple Developer ID the app is signed "ad hoc": it says nothing of who made it, so macOS
# asks people to allow it in System Settings the first time, but the app's files are sealed. Unsealed,
# a downloaded app is called damaged, and nothing in System Settings lets it open. To sign and notarize it,
# set MAC_SIGN_APP and MAC_SIGN_INSTALLER ("Developer ID Application: ...", "Developer ID
# Installer: ...") and MAC_NOTARY_PROFILE (a `notarytool store-credentials` profile), with the
# certificates in the keychain.
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?give a version}"
installer=1; [ "${2:-}" = "--no-installer" ] && installer=0

# The oldest macOS that the window toolkit's shaders are made for.
export MACOSX_DEPLOYMENT_TARGET=12.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
# Two runs, not one: built together, the tool takes on the app's features and drags the windows in.
for p in lorewright-app lorewright; do
  cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin -p "$p"
done

app=dist/mac/Lorewright.app
rm -rf dist/mac dist/releases-mac
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
both() { lipo -create -output "$2" "target/aarch64-apple-darwin/release/$1" "target/x86_64-apple-darwin/release/$1"; }
both lorewright-app "$app/Contents/MacOS/Lorewright"
both lorewright "$app/Contents/MacOS/lorewright-cli"
cp assets/lorewright.icns README.md LICENSE "$app/Contents/Resources/"
# Lorewright's own plugins, compiled for each kind of Mac, which looks for its own: compiling them at
# the first start would keep the window away for minutes.
for arch in aarch64 x86_64; do
  cargo run --release --target "$(rustc -vV | sed -n 's/^host: //p')" -p lorewright-plugin-host --features cross --example pack -- \
    packages "$app/Contents/Resources/packages-$arch" --compile "$arch-apple-darwin"
done

# CFBundleShortVersionString takes numbers only.
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Lorewright</string>
  <key>CFBundleDisplayName</key><string>Lorewright</string>
  <key>CFBundleIdentifier</key><string>io.github.abostrom.lorewright</string>
  <key>CFBundleExecutable</key><string>Lorewright</string>
  <key>CFBundleIconFile</key><string>lorewright.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version%%-*}</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist"

if [ "$installer" = 0 ]; then
  codesign --force --deep --sign - "$app"
else
  dotnet tool install -g vpk ${VPK_VERSION:+--version "$VPK_VERSION"} 2>/dev/null || true
  export PATH="$PATH:$HOME/.dotnet/tools"
  # Velopack signs with the hardened runtime, which needs a say-so for the plugins' code: WebAssembly
  # compiled to machine code on this computer, or loaded from a file. (No comments in that file: Apple's
  # tools refuse them. vpk wants its name to end in .entitlements.)
  sign=(--signAppIdentity "${MAC_SIGN_APP:--}" --signEntitlements scripts/mac.entitlements)
  [ -n "${MAC_SIGN_INSTALLER:-}" ] && sign+=(--signInstallIdentity "$MAC_SIGN_INSTALLER")
  [ -n "${MAC_NOTARY_PROFILE:-}" ] && sign+=(--notaryProfile "$MAC_NOTARY_PROFILE")
  vpk pack --packId Lorewright --packVersion "$version" --packDir "$app" --mainExe Lorewright \
    --packTitle Lorewright --packAuthors "Aaron Bostrom" --icon assets/lorewright.icns \
    --outputDir dist/releases-mac "${sign[@]}"
  ls -la dist/releases-mac
fi
