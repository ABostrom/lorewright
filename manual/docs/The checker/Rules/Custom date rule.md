---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: custom-date-rule
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Custom date rule

## What it finds

Notes that break one of the vault's own rules in the [[Continuity file]]. A mistake in that file, in the
[[Calendar file]] or in the plugin's settings is reported here too, under **The whole vault**.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct a date or a link, or change the rule in the [[Continuity file]].
