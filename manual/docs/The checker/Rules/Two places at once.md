---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: two-places-at-once
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Two places at once

## What it finds

Somebody at two events on the same day in different places. Both dates have to name the day, and both events have to
last no longer than that. Places within one another, such as an inn and its town, are one place. If a place doesn't
say what it is in, it is only set against another place of the same kind.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date, a `location` or the participants. If the two places are close enough, leave it or switch the rule off.
