#!/usr/bin/env bash
# Open the Mac app on a vault and see that it draws: scripts/try-mac-app.sh <Lorewright.app> <vault> [picture.png]
# Fails if its first window isn't drawn in a minute, or it crashed. The picture is of the screen.
set -euo pipefail
app="$1" vault="$(cd "$2" && pwd)" shot="${3:-}"
log="$HOME/Library/Application Support/Lorewright/lorewright.log"
rm -f "$log"

codesign --verify --deep --strict --verbose=2 "$app"
# --check: the plugins came compiled for this kind of Mac. Also through a link, as from a folder on the
# PATH.
ln -sf "$app/Contents/MacOS/lorewright-cli" /tmp/lorewright-link
"$app/Contents/MacOS/lorewright-cli" plugins --check
/tmp/lorewright-link plugins --check

# A window is drawn once macOS has given it the app's icon, and on a Mac made minutes ago, as GitHub's
# are, its icon service can take many minutes to answer the first program that asks. Ask first, so that
# the wait isn't taken for the app's own.
cat > /tmp/icon.swift <<'SWIFT'
import AppKit
let began = Date()
for file in CommandLine.arguments.dropFirst() {
    var size = NSRect(x: 0, y: 0, width: 128, height: 128)
    _ = NSWorkspace.shared.icon(forFile: file).cgImage(forProposedRect: &size, context: nil, hints: nil)
    print("the icon of \(file) after \(Int(Date().timeIntervalSince(began))) s")
}
SWIFT
swiftc -o /tmp/icon /tmp/icon.swift
/tmp/icon /System/Applications/TextEdit.app "$app"

open "$app" --args "$vault"
drawn=0
for _ in $(seq 60); do
  sleep 1
  grep -q "first drawn after" "$log" 2>/dev/null && { drawn=1; break; }
done
# Long enough for the vault to be read and its panels to fill.
sleep 15
[ -n "$shot" ] && { screencapture -x "$shot" || echo "no picture: the screen can't be captured here"; }
cat "$log"
alive=0; pgrep -f "$app/Contents/MacOS/Lorewright" >/dev/null && alive=1
osascript -e 'quit app "Lorewright"' || true
[ "$drawn" = 1 ] || { echo "nothing was drawn" >&2; exit 1; }
[ "$alive" = 1 ] || { echo "it didn't stay open" >&2; exit 1; }
! grep -q PANIC "$log"
