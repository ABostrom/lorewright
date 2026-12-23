---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: self-link
level: warning
plugin: "[[Lore rules]]"
fixers:
  - take-off
covers:
  - crates/plugins/lore-rules/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Self link

## What it finds

A frontmatter field that links a note to itself (a house whose `members` lists the house).

## Fixing it

Point the field where it was meant to go, or take the link off with the fixer `take-off`.
