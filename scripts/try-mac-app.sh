#!/usr/bin/env bash
# Open the Mac app on a vault and see that it draws: scripts/try-mac-app.sh <Lorewright.app> <vault> [picture.png]
# Fails if its first window isn't drawn in a minute, or it crashed. The picture is of the screen.
set -euo pipefail
app="$1" vault="$(cd "$2" && pwd)" shot="${3:-}"
log="$HOME/Library/Application Support/Lorewright/lorewright.log"
rm -f "$log"

codesign --verify --deep --strict --verbose=2 "$app"
# Through a link, as from a folder on the PATH. The plugins come compiled for Apple's chips only, which
# is what --check asks about.
check=--check; [ "$(uname -m)" = arm64 ] || check=
ln -sf "$app/Contents/MacOS/lorewright-cli" /tmp/lorewright-link
"$app/Contents/MacOS/lorewright-cli" plugins $check
/tmp/lorewright-link plugins $check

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
