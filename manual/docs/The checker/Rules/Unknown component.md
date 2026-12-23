---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: unknown-component
level: error
fixers:
  - use-it
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Unknown component

## What it finds

A trait in `components:` that `.types/` doesn't define (often a typo: `setlement`), and no
switched-on plugin brings.

## Fixing it

Correct the name (the fixer `use-it` offers the nearest one), or add `.types/<trait>.toml` ([[Types folder]]).
