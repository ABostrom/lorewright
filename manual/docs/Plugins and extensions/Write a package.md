---
components: [guide]
status: done
summary: A plugin of your own in Rust, from a new folder to the catalogue
area: "[[Plugins and extensions]]"
audience: developer
uses:
  - "[[Packages]]"
  - "[[lorewright package]]"
---
# Write a package

## Before you start

Rust (stable) and the WebAssembly target: `rustup target add wasm32-wasip2`.

## Steps

1. **Start it**: `lorewright package new word-count` makes a crate that works, with one command and a
   test. The folder's name is the plugin's id.
2. **Try it**: `lorewright package install word-count`, then `lorewright word-count` in a vault.
   Install it again after each change.
3. **Make it yours** in `src/lib.rs`: a plugin says what it brings through the methods of `Plugin`, the
   ones [[Write a plugin in Rust]] lists. Its panels are described in the repository's
   `docs/Panels.md`.
4. **Share it**: fill in `authors` and `repository` in `Cargo.toml`, then
   `lorewright package pack word-count --out <catalogue>` ([[Extension catalogue]]).
