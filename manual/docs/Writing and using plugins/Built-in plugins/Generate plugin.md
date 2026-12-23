---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: generate
crate: crates/plugins/generate
kind: tool
default: "on"
panels:
  - "[[Generate panel]]"
commands:
  - "[[lorewright gen]]"
rules: []
files: []
build_steps: []
traits: []
summary: Draft villages, people and buildings from the vault's generators, then create the notes
covers:
  - crates/plugins/generate/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Generate plugin

## What it does

The [[Generate panel]], and pinning made places on town maps. See [[Generators]].

## Switching it off

The panel and `lorewright gen` go. The generator files stay as they are.
