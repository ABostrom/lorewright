---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-truth
level: error
plugin: "[[Knowledge]]"
fixers: []
covers: crates/plugins/knowledge/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Unknown truth

## What it finds

A claim's `truth::` that isn't `true`, `false`, `partly` or `open` ([[Claims and truth]]).

## Fixing it

Use one of the four.
