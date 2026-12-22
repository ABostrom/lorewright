---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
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
rules:
  - "[[Stale map pin]]"
files:
  - "[[Map files]]"
build_steps:
  - maps
traits: []
summary: The world map and maps of places, with every placed note on them; map editing
covers:
  - crates/plugins/map/**
  - crates/build/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Map plugin

## What it does

The [[Map panel]] with [[Nested maps]] and edit mode, and the build's `maps` step (parts
`place-maps`, `world-map`, `map-report`), which draws [[Place maps]] and the World Map note.

## Switching it off

The Map panel and the Map workspace go, and `lorewright build` draws no maps. Renaming a note then
leaves its pin under the old name; back on, [[Stale map pin]] finds it.

## Under the hood

The drawing itself is `lorewright-build` (`crates/build`): map files, nesting (`atlas.rs`), region
fill (`fill.rs`), tracing (`trace.rs`). The panel name is still `MapView`.
