---
components: [rule]
status: done
area: "[[The checker]]"
rule_id: holder-dates
level: warning
plugin: "[[Continuity]]"
fixers: []
covers:
  - crates/plugins/continuity/**
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Holder dates

## What it finds

A title held before its holder's birth or after their death, and a `current_holder` who is dead. Terms are written
after the link, in the title's list of holders:

```yaml
holders:
  - "[[Edda Marrin]] (2A 400 to 2A 420)"
  - "[[Wren Marrin]] (since 2A 420)"
```

`since` says that the term is still going on. A holder with no dates beside the link isn't checked.

Part of [[Continuity]], which is off by default.

## Fixing it

Correct the term, or the holder's own dates.
