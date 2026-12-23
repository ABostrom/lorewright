---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: wrong-era
level: warning
plugin: "[[Continuity]]"
fixers:
  - set-era
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Wrong era

## What it finds

A note dated outside the age that its `era` field links: an event of 2A 410 filed under the First Age. A life is
reported only when all of it was before or after the age.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct the date, or set the field to the age the date is in with the fixer `set-era`. The date may be what is wrong,
so `lorewright fix --all` leaves it to you.
