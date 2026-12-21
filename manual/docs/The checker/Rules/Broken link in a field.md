---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-frontmatter
level: error
fixers: []
covers:
  - crates/plugins/vault-rules/src/lib.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
plugin: "[[Vault rules]]"
---
# Broken link in a field

## What it finds

A link in a frontmatter field to a note that doesn't exist.

## Fixing it

Click it in [[Details]] to create the note (as the kind the field takes), correct the name, or
remove the item.
