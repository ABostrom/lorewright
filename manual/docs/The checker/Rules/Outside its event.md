---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: outside-its-event
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Outside its event

## What it finds

An event that began or ended outside the event it is `part_of`: a battle before its war. If the larger event has a
start and no end, only its start counts.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, or remove `part_of`.
