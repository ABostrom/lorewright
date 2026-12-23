---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: cause-after-effect
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Cause after effect

## What it finds

An event that began before the event that caused it, by `caused_by` and `caused` (or whatever fields the
[[Calendar file]] lists under `after` and `before`). Also events that cause one another in a ring, whether or not they
have dates.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, or remove the link that is the wrong way round.
