---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: self-link
level: warning
plugin: "[[Lore rules]]"
fixers: []
covers:
  - crates/plugins/lore-rules/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Self link

## What it finds

A frontmatter field that links a note to itself (a house whose `members` lists the house).

## Fixing it

Point the field where it was meant to go.
