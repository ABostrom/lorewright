#!/usr/bin/env sh
# Build the core as WebAssembly into crates/site/web/pkg, so `lorewright site` ships queries and
# the edit preview. Needs: rustup target add wasm32-unknown-unknown; wasm-bindgen-cli 0.2.130.
set -e
cargo build --release -p lorewright-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir crates/site/web/pkg \
  target/wasm32-unknown-unknown/release/lorewright_web.wasm
