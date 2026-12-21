---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: broken-link-body
level: warning
fixers: []
covers:
  - crates/core/src/check.rs
  - crates/core/src/note.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Broken link in the text

## What it finds

A `[[link]]` in a note's text to a note not written yet, or an embed whose file can't be found.
A warning, not an error: unwritten links are the vault's to-do list. Links inside code (inline
`` `code` `` or fenced blocks) are examples and never count.

## Fixing it

Write the note (click the italic link), or leave it for later. `lorewright missing` ranks the
unwritten notes by how many links wait for them.
