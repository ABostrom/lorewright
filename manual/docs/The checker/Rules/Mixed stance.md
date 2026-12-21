---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: mixed-stance
level: warning
plugin: "[[Knowledge]]"
fixers: []
covers:
  - crates/plugins/knowledge/**
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Mixed stance

## What it finds

One holder written as both believing a claim and knowing it false.

## Fixing it

Decide which they do. (Two *different* holders believing opposite things is never a problem: that
is how lore works.)
