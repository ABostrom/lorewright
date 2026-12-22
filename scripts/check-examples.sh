#!/usr/bin/env bash
# Check the example plugins, which are crates of their own: format, clippy, tests, and that each makes
# a package Lorewright can load. Needs `rustup target add wasm32-wasip2`.
set -euo pipefail
cd "$(dirname "$0")/.."
# Beside the workspace's, so that what both build is built once.
export CARGO_TARGET_DIR="$PWD/target"

for example in examples/*/; do
  echo "==> $example"
  cargo fmt --manifest-path "$example/Cargo.toml" --check
  cargo clippy --manifest-path "$example/Cargo.toml" --all-targets -- -D warnings
  cargo test --manifest-path "$example/Cargo.toml"
  cargo run -p lorewright-plugin-host --example pack -- "$example" target/example-packages
done
