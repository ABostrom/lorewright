#!/usr/bin/env sh
# Put the screens and the fonts Lorewright already ships in one folder, for Tauri to pack.
set -e
cd "$(dirname "$0")"
rm -rf dist
mkdir -p dist/fonts
cp ui/* dist/
cp ../assets/fonts/Inter.ttf ../assets/fonts/Cinzel.ttf dist/fonts/
