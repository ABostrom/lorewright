---
components: [concept]
status: done
summary: "lorewright export json|foundry: notes for game engines, scripts and Foundry VTT"
area: "[[Sharing and publishing]]"
see_also:
  - "[[Export plugin]]"
  - "[[lorewright export]]"
  - "[[Write an exporter]]"
covers:
  - crates/plugins/export/**
  - crates/exchange/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Exports

## In short

An export answers three questions: **which notes** (all, `--where '<query>'`, or `--view "<saved
view>"`), **for whom** (`--audience public`, the default, or `gm`) and **in what shape** (a format).
It never changes the vault.

## Details

| Format | For | Writes |
|---|---|---|
| `json` | game engines, scripts, other apps | `lore.json`: every note with name, path, traits, fields (lists as arrays, links as names), `links` by field, and its Markdown; plus the traits in use. Sorted by name, so diffs stay small |
| `foundry` | Foundry VTT v11 and later | `foundry/<Name>.json`, one JournalEntry per note in a folder per trait, links as `@UUID[...]`, ids fixed per name so a re-import replaces rather than duplicates; and `import.js`, a macro that creates them |
| others | from other plugins | `lorewright export` with no format lists every format on offer, such as `csv`, or `concerto` for the Concerto game engine ([[concerto]]) |

Links between exported notes stay links in the target's own form; links to notes outside the set
become plain names. `--opt key=value` passes settings to a format.

## Examples

```
lorewright export json --out ../lore-export
lorewright export foundry --out ../foundry-pack --where 'region || settlement'
lorewright export csv --out ../sheets --opt text=yes      # with the csv-export example plugin
```
