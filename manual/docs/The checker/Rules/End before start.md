---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: end-before-start
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# End before start

## What it finds

A note whose end comes before its start: somebody who died before they were born, an event with an `end`
earlier than its `date`, an age whose last year is before its first.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct one of the two dates. Only you know which, so there is no fix button.
