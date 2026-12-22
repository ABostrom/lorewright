---
components: [concept]
status: done
summary: "The query language: character && age > 16 && house == ..."
area: "[[Finding things]]"
see_also:
  - "[[Saved views]]"
  - "[[lorewright query]]"
covers:
  - crates/core/src/query.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Queries

## In short

One small language, used by the [[Content Browser]]'s bar, `lorewright query`, every `--where`, the
Graph's Narrow box, the timeline's narrowing, generators and exports.

## Details

| Written | Matches notes |
|---|---|
| `character` | with the trait character, or a filled field called `character` |
| `Character` | with the trait (a capitalised word is a trait test only) |
| `province` | with a filled field of that name |
| `Character.house` | that have the trait and the field |
| `size == town`, `size != town` | with that value (`== ''` means empty, `!= ''` filled) |
| `age > 16`, `age <= 40` | numbers as numbers; enums in their `values` order: `size >= town` |
| `location == [[Harrowmouth]]` | links compare by target, whatever the display text |
| `affiliation contains [[Tidewardens]]` | a list holding it; text holding the words |
| `size in [town, city]` | one of these |
| `a && b`, `a \|\| b`, `!a`, `( )` | and, or, not, grouping |

A bare lower-case word tests both the trait and a field of that name. When a vault has a field
named like a trait (a `panel` field on commands, say), write the trait with a capital, `Panel`, or
`traits contains panel`.

Pseudo-fields every note has: `name`, `path`, `traits`, `body` (its text), `links` (every link in
its text) and `tags` ([[Tags]]).

Values may be bare words, several words, or quoted: `location == Harrowmouth`,
`name == "The Salt Charter"`.

## Examples

```
settlement && province == [[Greyfen]] && size >= town
character && living_status == deceased && !location
event && body contains "tide"
path contains "History/" || tags contains secret
```

```
lorewright query 'settlement && size >= town' --select province,size --limit 20
lorewright query 'character && spouse == ""' --count
```
