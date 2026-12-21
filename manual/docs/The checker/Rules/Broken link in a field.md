---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-frontmatter
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
plugin: "[[Vault rules]]"
---
# Broken link in a field

## What it finds

A link in a frontmatter field to a note that doesn't exist.

## Fixing it

Click it in [[Details]] to create the note (as the kind the field takes), correct the name, or
remove the item.
