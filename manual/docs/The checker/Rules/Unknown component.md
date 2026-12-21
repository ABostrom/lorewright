---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-component
level: error
fixers: []
covers:
  - crates/core/src/check.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Unknown component

## What it finds

A trait in `components:` that `.types/` doesn't define (often a typo: `setlement`), and no
switched-on plugin brings.

## Fixing it

Correct the name, or add `.types/<trait>.toml` ([[Types folder]]).
