---
components: [concept]
status: done
summary: Plugins of the 2.0 interface, run in a sandbox and installed once per user
area: "[[Plugins and extensions]]"
see_also:
  - "[[Write a package]]"
  - "[[Extension catalogue]]"
  - "[[lorewright package]]"
covers:
  - crates/plugin-host/**
  - crates/plugin-kit/**
  - crates/registry/src/packages.rs
---
# Packages

## In short

A package is a plugin built as a WebAssembly component: a folder with `plugin.wasm` and the
`plugin.toml` that says what it brings. It is written like a built-in plugin and can bring the same
things: panels, commands, checks, [[Actions]], build steps, export and import formats, traits.
[[Extensions]] are the older kind, with a smaller interface.

## Details

**The sandbox** is there so that an honest plugin's mistake can't lose your notes or show the GM's
secrets. A package works on the vault's notes, and its changes are checked and can be undone like yours.
It reaches no network, no other vault and no other program, and files only in the folders it names,
which are shown before you install it. A crash ends one call, not the window.

**Where they live**: `extensions/packages/<id>/` in the app's data folder, for every vault on this
computer. Each vault switches them like any plugin ([[Plugins file]]).

**Versions**: a package names the version of the interface it was built for. All of 2.x will run what
was built for an earlier 2.x. While the interface is an alpha, only the very same version runs;
`lorewright package list` says when one can't.
