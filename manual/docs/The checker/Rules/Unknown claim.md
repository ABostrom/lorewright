---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-claim
level: warning
plugin: "[[Knowledge]]"
fixers: []
covers:
  - crates/plugins/knowledge/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Unknown claim

## What it finds

A holder's `tells:`, `believes:`, `doubts:` or `knows_false:` pointing at a claim (`[[Note#^id]]`)
that isn't there.

## Fixing it

Correct the block id, or write the claim.
