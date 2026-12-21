---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: wrong-target
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# Wrong target

## What it finds

A link field pointing at the wrong kind of note: a settlement whose `province` names a character.
The field's `to` in `.types/` says which traits a target must have ([[Fields]]).

## Fixing it

Point the field at the right note, give the target the trait it's missing, or widen the field's
`to` if the schema was too strict.
