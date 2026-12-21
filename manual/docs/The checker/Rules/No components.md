---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: no-components
level: error
fixers: []
covers:
  - crates/core/src/check.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# No components

## What it finds

A note with no `components:`: it says nothing about what it is, so it has no form, no trait
filters and no target checks.

## Fixing it

Give it a trait (**+ trait** in [[Details]], or `lorewright retype <note> --add <trait>`). A vault
that keeps untyped pages on purpose (a wiki, a journal) turns the rule off in its [[Rules file]].
