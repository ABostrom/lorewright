---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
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
summary: Draft villages, people and buildings from the vault's generators, then lock them in
covers:
  - crates/plugins/generate/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Generate plugin

## What it does

The [[Generate panel]], and pinning made places on town maps. See [[Generators]].

## Switching it off

The panel goes. `lorewright gen` stays: the engine is in `lorewright-gen` (`crates/gen`), part of the
core tools.
