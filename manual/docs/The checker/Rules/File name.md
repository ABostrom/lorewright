---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: file-name
level: error
fixers:
  - rename-it
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# File name

## What it finds

A note whose name uses curly apostrophes or quotes (`Warden’s Rest`). It would sit beside
`Warden's Rest` as a second note for the same place, and links typed with a straight apostrophe
wouldn't reach it.

## Fixing it

The fixer `rename-it` renames it with straight ones: in the [[Problems]] panel, or with
`lorewright fix`. Or rename it yourself (F2, or `lorewright rename`). Links follow. See [[Note names]].
