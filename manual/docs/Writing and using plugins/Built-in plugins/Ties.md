---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: ties
crate: crates/plugins/ties
kind: tool
default: "on"
panels: []
commands:
  - "[[lorewright kin]]"
  - "[[lorewright path]]"
  - "[[lorewright relation]]"
  - "[[lorewright sides]]"
  - "[[lorewright tensions]]"
  - "[[lorewright ties]]"
rules: []
files: []
build_steps: []
traits: []
summary: Trace kin, relations, chains of links, sides and tensions
covers:
  - crates/plugins/ties/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Ties

## What it does

`ties`, `kin`, `relation`, `path`, `sides` and `tensions`: short, read-only answers that name the
links they used. "What is A to B" comes back as "first cousin once removed", with the chain.

## Switching it off

Only the commands go; [[Lineage]] still builds its families on the same graph.
