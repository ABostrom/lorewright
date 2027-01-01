#!/usr/bin/env bash
# Check that Lorewright's own plugins do the same as packages, which is how a release runs them, as built
# in, which is how the tests run them: every command in scripts/compare-packages.txt, both ways, on the
# example world. Needs `rustup target add wasm32-wasip2`, and the CLI (`cargo build -p lorewright`).
#
#   scripts/check-packages.sh [<cli>]
set -euo pipefail
cd "$(dirname "$0")/.."
cli="${1:-target/debug/lorewright}"
# Beside the workspace's, so that CI keeps what is built.
export CARGO_TARGET_DIR="$PWD/target"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Built quickly rather than small: what they do is the same.
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 \
  cargo run -p lorewright-plugin-host --example pack -- packages "$work/packages"

vault="$work/vault"
cp -r crates/starter/example "$vault"
"$cli" --root "$vault" plugins --on history >/dev/null
# With a past, for the commands that read it: a note changed, and one deleted.
git() { command git -C "$vault" -c user.name=Test -c user.email=test@example.com "$@"; }
printf '# The Lantern House\n\nAn inn.\n' >"$vault/Places/The Lantern House.md"
git init -q
git add -A && git commit -qm "Start"
echo "A line more." >>"$vault/Places/Sedgeby.md"
rm "$vault/Places/The Lantern House.md"
git add -A && git commit -qm "Change one, delete one"

python3 scripts/compare-packages.py "$vault" --git --cli "$cli" --packages "$work/packages"
