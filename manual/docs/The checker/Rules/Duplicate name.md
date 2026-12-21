---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: duplicate-name
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# Duplicate name

## What it finds

Two notes with the same name in different folders. Links go by name, so they can't tell the two
apart. The finding names where the others are.

## Fixing it

Rename one (links to it are then yours to point the right way), or merge them into one note with
both traits ([[Traits]]).
