---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: self-link
level: warning
plugin: "[[Lore rules]]"
fixers: []
covers: crates/plugins/lore-rules/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Self link

## What it finds

A frontmatter field that links a note to itself (a house whose `members` lists the house).

## Fixing it

Point the field where it was meant to go.
