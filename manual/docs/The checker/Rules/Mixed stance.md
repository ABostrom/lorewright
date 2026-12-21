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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Mixed stance

## What it finds

One holder written as both believing a claim and knowing it false.

## Fixing it

Decide which they do. (Two *different* holders believing opposite things is never a problem: that
is how lore works.)
