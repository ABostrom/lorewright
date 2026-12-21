---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-component
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# Unknown component

## What it finds

A trait in `components:` that `.types/` doesn't define (often a typo: `setlement`), and no
switched-on plugin brings.

## Fixing it

Correct the name, or add `.types/<trait>.toml` ([[Types folder]]).
