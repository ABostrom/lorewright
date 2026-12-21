---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: mixed-stance
level: warning
plugin: "[[Knowledge]]"
fixers: []
covers: crates/plugins/knowledge/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Mixed stance

## What it finds

One holder written as both believing a claim and knowing it false.

## Fixing it

Decide which they do. (Two *different* holders believing opposite things is never a problem: that
is how lore works.)
