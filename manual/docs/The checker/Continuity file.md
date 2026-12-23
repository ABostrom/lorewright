---
components: [file]
status: done
summary: ".lorewright/continuity.toml: date rules of the vault's own"
area: "[[The checker]]"
path: .lorewright/continuity.toml
format: toml
plugin: "[[Continuity]]"
written_by: you
covers:
  - crates/plugins/continuity/src/own.rs
verified_at: cd41f8dbe96bd4debdb73b16780c058d5529a573
---
# Continuity file

## What it holds

Date rules of the vault's own, for the [[Continuity]] plugin. Each compares the dates of a note with those of the notes
it links in one field.

## Format

```toml
[[rule]]
notes = "faction"
field = "founders"
must = "start during"
```

| Key | What |
|---|---|
| `notes` | a query ([[Queries]]) for the notes the rule is for |
| `field` | the field that links the others |
| `must` | what is true of the note and each one it links |

| `must` | The note |
|---|---|
| `overlap` | was there at some time when the linked one was |
| `start during` | began while the linked one was there |
| `be within` | began and ended while the linked one was there |
| `start after` | began no earlier than the linked one |
| `start before` | began no later than the linked one |

## Example

A faction is founded in its founders' lifetimes, and a chronicle is written after what it tells of:

```toml
[[rule]]
notes = "faction"
field = "founders"
must = "start during"

[[rule]]
notes = "chronicle"
field = "events"
must = "start after"
```

What breaks a rule is reported as a [[Custom date rule]].
