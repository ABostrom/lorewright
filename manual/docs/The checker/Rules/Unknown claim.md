---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-claim
level: warning
plugin: "[[Knowledge]]"
fixers: []
covers: crates/plugins/knowledge/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Unknown claim

## What it finds

A holder's `tells:`, `believes:`, `doubts:` or `knows_false:` pointing at a claim (`[[Note#^id]]`)
that isn't there.

## Fixing it

Correct the block id, or write the claim.
