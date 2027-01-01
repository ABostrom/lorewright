#!/usr/bin/env bash
# Run what CI runs, on this machine (for when GitHub Actions is unavailable, or before pushing).
#
#   scripts/ci-local.sh           # ci.yml: fmt, clippy -D warnings, tests; plus the web build
#   scripts/ci-local.sh --e2e     # and the end-to-end tests (web, then desktop)
#   scripts/ci-local.sh --quick   # fmt and clippy only
#
# Stops at the first failure and says which step failed. The release workflow's packaging
# (Windows installer, uploads) is not run here.
set -euo pipefail
cd "$(dirname "$0")/.."

e2e=0 quick=0
for a in "$@"; do
  case "$a" in
    --e2e) e2e=1 ;;
    --quick) quick=1 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

step() {
  local name="$1"; shift
  local t=$SECONDS
  echo "==> $name"
  if ! "$@"; then
    echo "FAILED: $name" >&2
    exit 1
  fi
  echo "    ok ($((SECONDS - t)) s)"
}

step "cargo fmt --all --check" cargo fmt --all --check
step "cargo clippy --workspace --all-targets -- -D warnings" cargo clippy --workspace --all-targets -- -D warnings
[ "$quick" = 1 ] && { echo "All quick checks passed."; exit 0; }
step "cargo test --workspace" cargo test --workspace
step "scripts/check-examples.sh" scripts/check-examples.sh
step "build the CLI" cargo build -p lorewright
step "the built-in plugins as packages" scripts/check-packages.sh
step "the manual's command pages" python3 scripts/manual-commands.py --check
step "the commands the README and the manual show" python3 scripts/manual-examples.py

# release.yml builds the core as WebAssembly for `lorewright site`.
if command -v wasm-bindgen >/dev/null && rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown; then
  step "web build (scripts/build-web.sh)" sh scripts/build-web.sh
else
  echo "==> web build skipped: needs wasm-bindgen 0.2.130 and the wasm32-unknown-unknown target"
fi

if [ "$e2e" = 1 ]; then
  step "build the app" cargo build -p lorewright-app
  step "end-to-end: web" node tests/e2e/web.mjs
  step "end-to-end: desktop" node tests/e2e/desktop.mjs
fi
echo "All checks passed."
