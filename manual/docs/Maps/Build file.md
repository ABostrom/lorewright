---
components: [file]
status: done
summary: ".lorewright/build.toml: which map is the world map, and the vault's own build steps"
area: "[[Maps]]"
path: .lorewright/build.toml
format: toml
written_by: you
see_also:
  - "[[lorewright build]]"
covers:
  - crates/plugins/map/data/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Build file

## What it holds

Optional settings for `lorewright build` ([[lorewright build]]): where the world map is, and steps of the
vault's own to run after the plugins' steps.

## Format

```toml
[map]
data = "maps/world.json"     # else the one maps/*.json with no "of"

[[step]]
name = "index"
run = "python scripts/map_index.py"
```
