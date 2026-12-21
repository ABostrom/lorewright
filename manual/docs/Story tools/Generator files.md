---
components: [file]
status: done
summary: ".lorewright/generators, pipelines, lists and names: the rules generators run on"
area: "[[Story tools]]"
path: .lorewright/generators/
format: folder
written_by: you
see_also:
  - "[[Generators]]"
covers:
  - crates/gen/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Generator files

## What it holds

| Folder | What |
|---|---|
| `.lorewright/generators/<name>.toml` | a generator: what it `makes`, what a starting note passes on (`[from.<trait>]`), a picker per field, how it's named |
| `.lorewright/pipelines/<name>.toml` | generators chained into stages |
| `.lorewright/lists/<name>.toml` | a named list of values, optionally in `[axes]` whose members exclude each other |
| `.lorewright/names/<name>.toml` | a name grammar: `[parts]`, `[patterns]` per kind, `[rules]` |
| `.types/<trait>.toml` | `gen = { ... }` on a field: how that field is picked whenever that trait is generated |

## Format

**Pickers**, one per field:

| Picker | Gives |
|---|---|
| `table = { a = 3, b = 1 }` | one value, weighted |
| `pick = [...]` | one value; `exclude = "{field}"` leaves out what another field holds |
| `list = "name"`, `n = 2` | values from a list; `"customs+customs-{culture}"` joins lists |
| `copy = "its.province"` | from the starting note (`its`), the map point (`here.region`) or a linked draft (`spouse.surname`) |
| `query = '...'`, `field = "race"` | from notes a query finds |
| `group = "cultures"`, `of = [...]` | the first value that is, or belongs to, one of a list's groups |
| `names = "imperial"` | a name from a grammar; `kind = "family\|person"` tries kinds in turn |
| `value = "..."` | exactly this, placeholders filled |
| `range = [16, "{its.age} - 18"]` | a whole number; bounds may be sums, `min(a, b)`, `max(a, b)` |
| `on = "{field}", cases = {...}` | a switch: exact matches, `a\|b`, `*` globs, number tests (`>60`, `20-30`), `_` for the rest |

Any picker also takes `chance = 0.3`, `else = { ... }` and `gap = "no surnames for {culture}"`.
Placeholders: `{field}`, `{field:first}`, `{it}`, `{its.path}`, `{here.key}`, `{field.sub}`. A field
starting with `_` steers other picks and is never written.

**Pipeline stages**: `generator`, `from` (one per parent), `n = [2, 4]`, `optional`, `chance`,
`when = { field = "profession", is = "smith|miller" }`, `link_back = "leadership"`; or a stage that
ties earlier drafts together: `ties = "rivals"`, `among = "households"`.

## Example

```toml
# .lorewright/pipelines/village.toml
description = "A village, its headperson and a few villagers"
[[stage]]
id = "village"
generator = "village"
[[stage]]
id = "headperson"
generator = "villager"
from = "village"
link_back = "leadership"
[[stage]]
id = "folk"
generator = "villager"
from = "village"
n = [2, 4]
optional = true
```
