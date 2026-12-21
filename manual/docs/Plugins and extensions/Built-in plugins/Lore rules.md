---
components: [plugin]
status: done
area: "[[Plugins and extensions]]"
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
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Lore rules

## What it does

Two checker rules: [[Alias clash]] and [[Self link]]. The first rule pack, and the pattern for
others.

## Switching it off

Its two rules go.
