---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: file-name
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# File name

## What it finds

A note whose name uses curly apostrophes or quotes (`Lion’s Rest`). It would sit beside
`Lion's Rest` as a second note for the same place, and links typed with a straight apostrophe
wouldn't reach it.

## Fixing it

Rename it with a straight apostrophe (F2, or `lorewright rename`). Links follow. See [[Note names]].
