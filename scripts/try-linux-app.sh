#!/usr/bin/env bash
# Open the Linux app on a vault and see that it draws, on a virtual display:
# scripts/try-linux-app.sh <Lorewright.AppImage> <vault> [picture.png]
# Fails if its first window isn't drawn in a minute, or it crashed. Needs Xvfb, ImageMagick for the
# picture and, with no graphics card, mesa-vulkan-drivers.
set -euo pipefail
app="$(realpath "$1")" vault="$(realpath "$2")" shot="${3:-}"
# A home of its own, so that this is a first start.
home="$(mktemp -d)"
log="$home/.config/Lorewright/lorewright.log"
export HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" XDG_DATA_HOME="$home/.local/share"
# Where there is no FUSE to mount an AppImage with, as in a container, it unpacks itself.
command -v fusermount3 fusermount >/dev/null || export APPIMAGE_EXTRACT_AND_RUN=1

exec 3<>"$(mktemp)"
Xvfb -displayfd 3 -screen 0 1600x1000x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
pid=
trap 'kill $pid $xvfb 2>/dev/null || true; sleep 1; rm -rf "$home"' EXIT
sleep 2
export DISPLAY=":$(head -1 /proc/$$/fd/3)"
unset WAYLAND_DISPLAY

chmod +x "$app"
"$app" "$vault" &
pid=$!
drawn=0
for _ in $(seq 60); do
  sleep 1
  grep -q "first drawn after" "$log" 2>/dev/null && { drawn=1; break; }
done
# Long enough for the vault to be read and its panels to fill.
sleep 15
[ -z "$shot" ] || import -window root "$shot"
cat "$log" || true
[ "$drawn" = 1 ] || { echo "nothing was drawn" >&2; exit 1; }
kill -0 "$pid" || { echo "it didn't stay open" >&2; exit 1; }
! grep -q PANIC "$log"
