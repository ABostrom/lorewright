---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: duplicate-name
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Duplicate name

## What it finds

Two notes with the same name in different folders. Links go by name, so they can't tell the two
apart. The finding names where the others are.

## Fixing it

Rename one (links to it are then yours to point the right way), or merge them into one note with
both traits ([[Traits]]).
