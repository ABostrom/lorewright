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
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Unknown truth

## What it finds

A claim's `truth::` that isn't `true`, `false`, `partly` or `open` ([[Claims and truth]]).

## Fixing it

Use one of the four.
