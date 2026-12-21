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
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Unknown truth

## What it finds

A claim's `truth::` that isn't `true`, `false`, `partly` or `open` ([[Claims and truth]]).

## Fixing it

Use one of the four.
