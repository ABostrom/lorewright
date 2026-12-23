---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: participant-dates
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Participant dates

## What it finds

An event that links somebody in `participants` who had died before it began, or was born after it ended. A faction or
house that took part is checked by its founding and its end. People whose `living_status` is `undead` can take part
after their death. An event with one date happened then, unless other events are part of it: then how long it went on
isn't known.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, or remove the participant.
