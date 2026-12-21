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
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Self link

## What it finds

A frontmatter field that links a note to itself (a house whose `members` lists the house).

## Fixing it

Point the field where it was meant to go.
