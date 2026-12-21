---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: duplicate-name
level: error
fixers: []
covers: crates/core/src/check.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Duplicate name

## What it finds

Two notes with the same name in different folders. Links go by name, so they can't tell the two
apart. The finding names where the others are.

## Fixing it

Rename one (links to it are then yours to point the right way), or merge them into one note with
both traits ([[Traits]]).
