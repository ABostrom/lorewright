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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Unknown truth

## What it finds

A claim's `truth::` that isn't `true`, `false`, `partly` or `open` ([[Claims and truth]]).

## Fixing it

Use one of the four.
