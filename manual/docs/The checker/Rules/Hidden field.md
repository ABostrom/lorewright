---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: hidden-field
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 09e566f1f51be769a6caaa267cf776d24b47de62
plugin: "[[Vault rules]]"
---
# Hidden field

## What it finds

A field a note means to keep off the public site and doesn't ([[Hiding from the public]]):

- `hidden_fields` names a field the note doesn't have, and its traits don't either. It says which one
  was probably meant.
- A hidden field is half of a two-way link ([[Two-way links]]), and the note it links to still shows the
  other half.

## Fixing it

Correct the name in `hidden_fields`, or add the other note's field to a `hidden_fields` there. There is no
fixer, since only you know which of the two was the slip.
