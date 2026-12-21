---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: map
crate: crates/plugins/map
kind: view
default: "on"
panels:
  - "[[Map panel]]"
commands:
  - "[[lorewright here]]"
  - "[[lorewright maps]]"
  - "[[lorewright trace]]"
rules: []
files:
  - "[[Map files]]"
build_steps:
  - maps
traits: []
summary: The world map and maps of places, with every placed note on them; map editing
covers:
  - crates/plugins/map/**
  - crates/build/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Map plugin

## What it does

The [[Map panel]] with [[Nested maps]] and edit mode, and the build's `maps` step (parts
`place-maps`, `world-map`, `map-report`), which draws [[Place maps]] and the World Map note.

## Switching it off

The Map panel goes, and `lorewright build` draws no maps. The Map workspace puts the note in the
middle instead.

## Under the hood

The drawing itself is `lorewright-build` (`crates/build`): map files, nesting (`atlas.rs`), region
fill (`fill.rs`), tracing (`trace.rs`). The panel name is still `MapView`.
