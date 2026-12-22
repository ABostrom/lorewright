---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: lore-rules
crate: crates/plugins/lore-rules
kind: rules
default: "on"
panels: []
commands: []
rules:
  - "[[Alias clash]]"
  - "[[Self link]]"
files: []
build_steps: []
traits: []
summary: "Checks beyond the structural ones: aliases given twice, notes that link to themselves"
covers:
  - crates/plugins/lore-rules/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Lore rules

## What it does

Two checker rules: [[Alias clash]] and [[Self link]]. The first rule pack, and the pattern for
others.

## Switching it off

Its two rules go.
