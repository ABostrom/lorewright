---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: no-overlap
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# No overlap

## What it finds

Two linked notes that were never there at the same time: friends born after one another's death, a member of a house
that had already ended. It reads `spouse`, `partners`, `friends`, `rivals`, `affiliation` and `house`; the setting
**Overlapping dates** changes the list.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, or remove the link.
