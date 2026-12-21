---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: no-components
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# No components

## What it finds

A note with no `components:`: it says nothing about what it is, so it has no form, no trait
filters and no target checks.

## Fixing it

Give it a trait (**+ trait** in [[Details]], or `lorewright retype <note> --add <trait>`). A vault
that keeps untyped pages on purpose (a wiki, a journal) turns the rule off in its [[Rules file]].
