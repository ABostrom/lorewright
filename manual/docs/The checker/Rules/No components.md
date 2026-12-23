---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: no-components
level: error
fixers:
  - like-its-folder
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# No components

## What it finds

A note with no `components:`: it says nothing about what it is, so it has no form, no trait
filters and no target checks.

## Fixing it

Give it a trait (**+ trait** in [[Details]], or `lorewright retype <note> --add <trait>`). Where the notes beside it
share a trait, the fixer `like-its-folder` offers that one. A vault
that keeps untyped pages on purpose (a wiki, a journal) turns the rule off in its [[Rules file]].
