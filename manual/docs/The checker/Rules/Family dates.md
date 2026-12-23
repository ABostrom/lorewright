---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: family-dates
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Family dates

## What it finds

A child born before a parent, or a year or more after a parent's death, and somebody who is their own ancestor.
The setting **Minimum age of a parent** also reports parents who were too young: it is one year until you raise it.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, or the link between the two.
