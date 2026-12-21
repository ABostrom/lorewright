---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: wrong-target
level: error
fixers: []
covers:
  - crates/core/src/check.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Wrong target

## What it finds

A link field pointing at the wrong kind of note: a settlement whose `province` names a character.
The field's `to` in `.types/` says which traits a target must have ([[Fields]]).

## Fixing it

Point the field at the right note, give the target the trait it's missing, or widen the field's
`to` if the schema was too strict.
