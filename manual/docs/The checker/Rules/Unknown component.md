---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-component
level: error
fixers: []
covers: crates/core/src/check.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Unknown component

## What it finds

A trait in `components:` that `.types/` doesn't define (often a typo: `setlement`), and no
switched-on plugin brings.

## Fixing it

Correct the name, or add `.types/<trait>.toml` ([[Types folder]]).
