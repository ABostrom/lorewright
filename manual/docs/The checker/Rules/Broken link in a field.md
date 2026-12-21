---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-frontmatter
level: error
fixers: []
covers:
  - crates/core/src/check.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Broken link in a field

## What it finds

A link in a frontmatter field to a note that doesn't exist.

## Fixing it

Click it in [[Details]] to create the note (as the kind the field takes), correct the name, or
remove the item.
