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
covers: crates/build/src/lib.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Build file

## What it holds

Optional settings for `lorewright build` ([[lorewright build]]): where the world map is, and steps of the
vault's own to run after the plugins' steps.

## Format

```toml
[map]
data = "maps/renascita.json"     # else the one maps/*.json with no "of"

[[step]]
name = "index"
run = "python scripts/map_index.py"
```
