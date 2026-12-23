---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: two-holders-at-once
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Two holders at once

## What it finds

Two terms of one title that overlap. Terms are written after the link in the title's `holders`
([[Holder dates]]). A term that ends in the year the next begins doesn't overlap it.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct one of the terms. If a title is meant to be shared, switch the rule off.
