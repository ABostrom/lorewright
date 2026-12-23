---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: living-status
level: warning
plugin: "[[Continuity]]"
fixers:
  - set-deceased
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Living status

## What it finds

Somebody whose `living_status` is `living` although they have a date of death. With a `present` in the
[[Calendar file]], a death still to come isn't reported.

Part of [[Continuity]], which is off by default.

## Fixing it

The fixer `set-deceased` sets the status to `deceased`. The date may be what is wrong, so
`lorewright fix --all` leaves it to you.
