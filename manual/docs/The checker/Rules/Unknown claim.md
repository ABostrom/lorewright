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
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Unknown claim

## What it finds

A holder's `tells:`, `believes:`, `doubts:` or `knows_false:` pointing at a claim (`[[Note#^id]]`)
that isn't there.

## Fixing it

Correct the block id, or write the claim.
