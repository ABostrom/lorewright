---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: export
crate: crates/plugins/export
kind: tool
default: "on"
panels: []
commands:
  - "[[lorewright export]]"
rules: []
files: []
build_steps: []
traits: []
summary: Write the lore out for a game engine (JSON) or Foundry VTT, keeping secrets hidden
covers:
  - crates/plugins/export/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Export plugin

## What it does

`lorewright export` with the `json` and `foundry` formats, and the exporter hook other plugins and
extensions add formats through. See [[Exports]] and [[Write an exporter]].

## Switching it off

`export` goes, and with it every format extensions add.
