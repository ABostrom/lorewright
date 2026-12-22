---
components: [guide]
status: done
summary: Get the repository, build the CLI and the app, run them on a vault
area: "[[Working on Lorewright]]"
audience: developer
next: "[[Run the tests]]"
---
# Build from source

## Before you start

- Rust stable, recent (GPUI needs a new compiler: `rustup update stable`).
- On Linux, for the app: `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev`
  (and `mesa-vulkan-drivers` with no GPU).
- For building plugins as packages: `rustup target add wasm32-wasip2`. For the website's WebAssembly:
  `wasm-bindgen-cli`.

## Steps

```
git clone https://github.com/ABostrom/lorewright
cd lorewright
cargo build --release -p lorewright                       # the CLI
cargo run -p lorewright -- --root manual check --summary  # this manual, checked
cargo run -p lorewright-app -- manual                     # the app, on this manual
scripts/build-web.sh                                      # the website's WebAssembly core
```

`target/` grows large (tens of GB with the app's debug builds); `cargo clean` gets it back.

## What next

[[Run the tests]].
