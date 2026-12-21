---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: file-name
level: error
fixers: []
covers: crates/core/src/check.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# File name

## What it finds

A note whose name uses curly apostrophes or quotes (`Lion’s Rest`). It would sit beside
`Lion's Rest` as a second note for the same place, and links typed with a straight apostrophe
wouldn't reach it.

## Fixing it

Rename it with a straight apostrophe (F2, or `lorewright rename`). Links follow. See [[Note names]].
