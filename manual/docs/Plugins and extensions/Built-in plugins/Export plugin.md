---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
id: export
crate: crates/plugins/export
kind: tool
default: "on"
panels: []
commands: []
rules: []
files: []
build_steps: []
traits: []
summary: "Formats for lorewright export: JSON for game engines and scripts, and Foundry VTT journals"
covers:
  - crates/plugins/export/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Export plugin

## What it does

The `json` and `foundry` formats of [[lorewright export]]. The command itself is Lorewright's own, and
other plugins and extensions add formats to it too. See [[Exports]] and [[Write an exporter]].

## Switching it off

The `json` and `foundry` formats go. `lorewright export` stays, with the formats extensions add.
