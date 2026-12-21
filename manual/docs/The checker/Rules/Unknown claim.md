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
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Unknown claim

## What it finds

A holder's `tells:`, `believes:`, `doubts:` or `knows_false:` pointing at a claim (`[[Note#^id]]`)
that isn't there.

## Fixing it

Correct the block id, or write the claim.
