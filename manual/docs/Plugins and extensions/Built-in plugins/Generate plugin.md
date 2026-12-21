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
commands: []
rules: []
files: []
build_steps: []
traits: []
summary: Draft villages, people and buildings from the vault's generators, then lock them in
covers:
  - crates/plugins/generate/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Generate plugin

## What it does

The [[Generate panel]], and pinning made places on town maps. See [[Generators]].

## Switching it off

The panel goes. `lorewright gen` stays: the engine is in `lorewright-gen` (`crates/gen`), part of the
core tools.
