---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-truth
level: error
plugin: "[[Knowledge]]"
fixers: []
covers:
  - crates/plugins/knowledge/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Unknown truth

## What it finds

A claim's `truth::` that isn't `true`, `false`, `partly` or `open` ([[Claims and truth]]).

## Fixing it

Use one of the four.
