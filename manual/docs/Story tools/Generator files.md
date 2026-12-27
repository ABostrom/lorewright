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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Generator files

## What it holds

| Folder | What |
|---|---|
| `.lorewright/generators/<name>.toml` | a generator: what it `makes`, what a starting note passes on (`[from.<trait>]`), a picker per field, how it's named |
| `.lorewright/pipelines/<name>.toml` | generators chained into stages |
| `.lorewright/threads/<name>.toml` | how to find one kind of loose thread, and what can start from it |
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
| `cost = "goods"`, `of = "{ware}"` | what a list's `[costs]` say that value costs |
| `names = "marsh"` | a name from a grammar; `kind = "family\|person"` tries kinds in turn |
| `value = "..."` | exactly this, placeholders filled |
| `range = [16, "{its.age} - 18"]` | a whole number; bounds may be sums (`+ - * /`), `min(a, b)`, `max(a, b)` |
| `on = "{field}", cases = {...}` | a switch: exact matches, `a\|b`, `*` globs, number tests (`>60`, `20-30`), `_` for the rest |

Any picker also takes `chance = 0.3`, `else = { ... }` and `gap = "no surnames for {culture}"`. On `table`,
`pick`, `list` and `query`, `not = ["{_have}", "[[Millford]]"]` leaves options out: fields that hold them, or names.

An entry can hold numbers for the dice: `"nails, {8-12} copper"`. With a star, `{8-12*}`, the number is
multiplied by the picker's `times = "{_rate}"`, which is how a dear shop charges more for everything.

A list can sort and price its entries in `[groups]` and `[costs]`. Then `within = ["{sort}", "cheap|riding"]` on a
`list` picker keeps the entries in those groups, and `costs = [5, "{_purse} / 2"]` those at a price between the two.

Placeholders: `{field}`, `{field:first}`, `{it}`, `{its.path}`, `{here.key}`, `{field.sub}`. A field
starting with `_` steers other picks and is never written.

**Pipeline stages**: `generator`, `from` (one per parent), `n = [2, 4]`, `optional`, `chance`,
`when = { field = "profession", is = "smith|miller" }`, `link_back = "leadership"`, `existing = 'character && location == "{it}"'` (a query for what is already there,
counted towards `n`) with `together = ["spouse"]` (fields that make several count as one); or a stage that
ties earlier drafts together: `ties = "rivals"`, `among = "households"`; or one that adds to them:
`generator = "aim"`, `to = "households"` gives each what that generator picks. Notes that were there already are left alone, unless `fill = true`: then a stage gives them a value for each field they leave blank.

**Loose threads**: `query` finds the notes round the open one (`{it}`), `each` makes one for every link in a
field, `says` words it, and `run` is what can start from the note found (or from `start_from`), with `set` for
the fields of what it makes. `from` keeps it to some traits.

## Example

These files are from the example world. In a vault with its `settlement`, `character` and `region`
traits, `lorewright gen village --from <a region>` drafts a village and its people. Copy them into
a vault of your own and change the names.

A village:

```toml
# .lorewright/generators/village.toml
# A hamlet or a village, started from the region it stands in.
description = "A hamlet or village"
makes = ["settlement"]
name = { names = "saltreach", kind = "place" }

# What the note it starts from hands on: a new village stands in that region, under the same rule.
[from.region]
province = "it"
controlled_by = "its.controlled_by"

[fields]
# At a point on the map there is no note to start from: the ground says which region it is.
province = { copy = "here.region" }
size = { table = { hamlet = 2, village = 3 } }
```

Somebody who lives there:

```toml
# .lorewright/generators/villager.toml
# Somebody who lives in the settlement it is started from.
description = "Somebody who lives there"
makes = ["character"]
name = { names = "saltreach", kind = "person" }

[from.settlement]
location = "it"

[fields]
living_status = { value = "living" }
born = { range = [160, 214] }
affiliation = { table = { "[[Tidewardens]]" = 1, "[[Salt Company]]" = 1 }, chance = 0.3 }
```

What people and places are called:

```toml
# .lorewright/names/saltreach.toml
[parts]
given = ["Alder", "Bram", "Cass", "Dunstan", "Elsie", "Fenn", "Greta", "Hesper", "Ivo", "Jory", "Kit", "Lark", "Maud", "Nell", "Osric", "Petra", "Rafe", "Sable", "Tilda", "Wat"]
family = ["Carter", "Dyker", "Eeler", "Fowler", "Heron", "Mercer", "Oakes", "Panner", "Reed", "Rusk", "Teal", "Withy"]
start = ["Eel", "Gull", "Heron", "Marsh", "Mud", "Reed", "Salt", "Sluice", "Tern", "Willow"]
end = ["by", "ford", "gate", "ham", "holm", "mere", "pans", "stead", "wick"]

[patterns]
person = ["{given} {family}"]
place = ["{start}{end}"]
```

What somebody is after:

```toml
# .lorewright/generators/aim.toml
# What somebody is after, and who stands in the way. The village pipeline adds it to some of its people.
description = "What somebody is after, and who stands in the way"
makes = ["character"]

[from.character]
location = "its.location"

[fields]
aim = { table = { "to lease the next salt pan" = 2, "to be made a warden" = 1, "to have the old sluice opened again" = 1, "to buy back the family boat" = 1, "to move the market to the quay" = 1 } }
opposed_by = { query = 'character && location == "{location}" && living_status == living', not = ["{its.spouse}", "{its.parents}", "{its.children}"], chance = 0.7 }
```

And the pipeline that chains them:

```toml
# .lorewright/pipelines/village.toml
# A village with a few of its people, and perhaps a quarrel.
description = "A village and a few villagers"

[[stage]]
id = "village"
generator = "village"

[[stage]]
id = "folk"
generator = "villager"
from = "village"
n = [2, 4]
# Started from a village that has people, it adds only as many as are missing.
existing = 'character && location == "{it}" && living_status == living'
optional = true

[[stage]]
id = "quarrel"
ties = "rivals"
among = "folk"
n = [0, 1]
optional = true

# Some of them are after something, with one of the others in the way.
[[stage]]
id = "aims"
generator = "aim"
to = "folk"
chance = 0.5
optional = true
```

And a kind of loose thread, for the Generate panel to list round a settlement:

```toml
# .lorewright/threads/opposed.toml
# Somebody in a place who has somebody else in their way.
name = "Opposed"
from = ["settlement"]
query = 'character && location == "{it}" && living_status == living'
each = "opposed_by"
says = "{it} wants {its.aim}, and {other} is in the way"
```
