# Generators

Generators make new notes from rules kept in the vault. A run builds a **draft** first: you can
reroll any piece or one field of it, choose a field's value, give names by hand, switch stages off and
apply fixes, and nothing is written
until you **lock it in**, as one change that a single undo takes back.

In the app: **Generate** in the top bar's Views menu. It starts from the note that is open (a province, a city,
a house), so what it makes belongs there. From the CLI: `lorewright gen` (see CLI.md).

## Files

| Folder | What |
|---|---|
| `.lorewright/generators/<name>.toml` | a generator: what it `makes`, what a starting note passes on (`[from.<trait>]`), pickers per field, how it's named |
| `.lorewright/pipelines/<name>.toml` | generators chained into stages |
| `.lorewright/threads/<name>.toml` | how to find one kind of loose thread, and what can start from it |
| `.lorewright/lists/<name>.toml` | a named list of values, optionally in `[axes]` whose members exclude each other |
| `.lorewright/names/<name>.toml` | a name grammar: parts, patterns per kind, rules (`forbid`, `min`, `max`) |
| `.types/<trait>.toml` | `gen = { ... }` on a field: how that field is picked whenever that trait is generated |

Generators make data only (fields, links, names): never prose.

## Pickers

Each field in `[fields]` has one picker:

| Picker | What it gives |
|---|---|
| `table = { a = 3, b = 1 }` | one value, weighted. `not = ["{_have}"]` leaves out what another field holds |
| `pick = [...]` | one value; `exclude = "{field}"` leaves out what another field holds |
| `list = "name"`, `n = 2` | values from `.lorewright/lists/name.toml`. `list = "customs+customs-{culture}"` joins lists; a list whose name holds a placeholder that has no value is skipped |
| `copy = "its.province"` | from the starting note (`its`), the map point (`here.region`), or a note this draft links to (`spouse.surname`). `one = true` takes one of many |
| `query = '...'`, `field = "race"` | from the notes a query finds (never the draft itself; `not = ["{spouse}", "{friends}"]` leaves those out too) |
| `group = "cultures"`, `of = ["{controlled_by}", "{continent}"]` | the first value that is, or belongs to, one of a list's `[groups]` names that group |
| `cost = "goods"`, `of = "{ware}"` | what the list's `[costs]` say that value costs |
| `names = "marsh"` | a name from a grammar; `kind = "family|person"` tries kinds in turn; `parts = { family = "{surname}" }` fixes parts |
| `value = "..."` | exactly this (placeholders filled) |
| `range = [16, "{its.age} - 18"]` | a whole number; bounds may be sums of fields (`+ - * /`; a division drops what is left over) and `min(a, b)` / `max(a, b)` (blank arguments skipped), capped by `min`/`max` keys |
| `on = "{field}", cases = {...}` | a switch: the first case that matches decides, even if it picks nothing |

Switch cases match exactly, with `a|b` for either, `*` globs, number tests (`>60`, `<16`, `20-30`,
`>20 <30`, commas for any of) and `_` for anything else.

Any picker also takes:

- `chance = 0.3`: only sometimes;
- `not = ["{spouse}", "[[Millford]]"]` (on `table`, `pick`, `list` and `query`): options never to give, as
  fields that hold them or as names. With `_have = { query = 'shop && location == "{location}"', field =
  "kind", n = 20 }`, `not = ["{_have}"]` keeps a town from getting the same kind of shop twice;
- `else = { ... }`: a picker to use when this one gives nothing (no case matched, or chance failed);
- `gap = "no surnames for {culture}"`: recorded when this picker comes up empty. Gaps are shown beside
  the draft ("Missing information") and by `gen ... --each`: they are the lore's to-do list. A gap that
  names something itself still missing is left out: the earlier gap already says so.

An entry can hold numbers for the dice: `"nails, {8-12} copper"` picks one from 8 to 12 when the entry is
picked. With a star, `{8-12*}`, the number is multiplied by the picker's `times`, a number or a field:
`stock = { list = "stock-{kind}", n = [4, 7], times = "{_rate}" }` makes everything in a dear shop dear. Lists
show such a number as its range.

**Picking by group and price.** A list can say what groups its entries are in and what they cost, by entry or
by group:

```toml
# .lorewright/lists/goods.toml
values = ["lamp", "rope", "saddle", "cart"]
[groups]
cheap = ["lamp", "rope"]
riding = ["saddle"]
[costs]
cheap = 4
saddle = 35
cart = 90
```

- `within = ["{sort}", "cheap|riding"]` on a `list` picker keeps the entries that are in every group named; `a|b`
  is either. A group whose placeholder is blank is left out.
- `costs = [5, "{_purse} / 2"]` keeps the entries priced between the two. If either is blank, nothing is found. An
  entry's own price comes before its group's.
- `cost` then says what was paid, so a generator can spend a purse a piece at a time:
  `_left = { range = ["{_purse} - {_paid}", "{_purse} - {_paid}"] }`.

Placeholders: `{field}`, `{field:first}` / `{field:last}` (a word of it), `{it}` (the starting note),
`{its.path}`, `{here.key}`, `{field.sub}` (a field of the note a link points to, even one still in the
draft). Fields are picked in the order their placeholders need, whatever order they're written in.
A field whose name starts with `_` steers other picks and is never written to the note.

Preset options: `context = false` skips the trait's built-in `[from]` context; `folder = "same"` files
the note beside its starting note, or `folder = "Places/{continent}/Locations"` builds a path.

## Choosing instead of rolling

Any field of a draft can be given by hand (**pinned**). It stays through every reroll until it is
unpinned, and the other fields stay as they are, but for those that read it.

- **In the Generate panel**, click a field to see what it could be: the entries of its list, table or
  `pick` with their weights, or the notes its query finds, going by the rest of the draft. A field its
  picker left empty is there too. Choose one (or tick several where the picker has `n` above 1), or type
  your own. A field with no picker of its own offers what its type allows: its `values`, or the notes
  it may link `to`. The dice beside a field rerolls it alone.
- **From the CLI**, `gen ... --choices <key.field>` lists the same, `--pin <key.field=value>` gives one,
  `--unpin <key.field>` takes it back, and `--reroll <key.field>` rerolls that field alone.

A list is also a table to roll on by itself: **Lists** in the panel, or `gen list <name>` and
`gen list <name> --roll 1`.

## Names

A grammar in `.lorewright/names/` has `[parts]`, `[patterns]` keyed by `kind` or `kind.subtype`
(`person.female`, `building.smithy`), and `[rules]` (`forbid` regexes, `min`, `max`). `for = [...]`
makes it answer to other names too (the cultures, factions or regions that use it), so a picker can
ask for `names = "{culture}"`. `given = [...]` lists parts that come from `parts` overrides.
`[lookup.<part>]` maps a value to a part (a profession to a trade surname): unknown values fall back
to the part's own list. A name too like one already in the vault is rerolled; a grammar that runs
dry leaves the name for you to give, with a gap.

## Where on the map

Started at a map point (the app's **Use the map point**, or `gen --at x,y`), a run knows the
ground there, as `here.*`:

| Key | What |
|---|---|
| `here.region` / `here.near_region` | the region drawn around the point, or the one most nearby places belong to |
| `here.river`, `here.rivers`, `here.water` | rivers and lakes within reach |
| `here.range` | mountains near enough to see (`here.kinds` says `mountains` or `foothills`) |
| `here.settlement`, `here.settlements` | towns close by |
| `here.kinds` | the kinds of feature the point sits in, plus `river`, `coast`, `lake`, `estuary` |
| `here.on_water` | `yes` if the point is in the sea, read from the painted map |
| `here.x`, `here.y` | the point |

Locking in puts the first draft on the world map at that point if it is a place (its type has
`place = true`). A person or a faction made there gets no pin. `lorewright here x,y` prints the
facts for a point.

When a note has a pin at the point, or a region drawn around it, the Generate panel offers to start
from that note instead ("Placed here: Start from ...").

## Pipelines

The example world has two small, complete sets to start from: a village and its people, and a shop with its
keeper, priced stock and best pieces (their names and the pipelines that chain them are there too: `crates/starter/example/.lorewright`).

```toml
description = "A village, its headperson and a few villagers"
[[stage]]
id = "village"
generator = "village"
[[stage]]
id = "headperson"
generator = "villager"
from = "village"          # one per village drafted above
[[stage]]
id = "folk"
generator = "villager"
from = "village"
n = [2, 4]                # two to four per village
optional = true           # can be switched off
```

A stage can also have `chance = 0.25` (only sometimes, per parent), `when = { field = "profession",
is = "smith|miller" }` (only for parents whose field matches; `not` for the reverse; a new parent's own `_field` works too) and
`link_back = "leadership"` (add each new note to that list on its parent).

### Adding to what is there

A run can start from a note its first stage would have made: the `village` pipeline from a village, or
a household round somebody. That note is kept, and the other stages add to it. So that they add only what
is missing, say how to find what is there:

```toml
[[stage]]
id = "households"
generator = "householder"
from = "village"
n = [3, 6]
existing = 'character && location == "{it}" && children'   # {it} is the village
together = ["spouse", "children"]                          # a couple, and a parent of theirs, are one
```

Those found count towards `n`. A stage that fills the one place in a two-way link (a spouse) needs no
`existing`: whoever has the place is found. The panel shows what is **Already there**, and every
change the run would make to existing notes. `gen --count households=2` asks for two new ones whatever is there.

**Use existing note** on a draft (`gen --use village.0/folk.1=Edda`) puts a note of yours in that place, and
what comes after builds on it. It gains the links that belong there and nothing else. If it already
says something else (a home in another town) that stays, and the draft says so: `change` alters it.

Where the field says where somebody is (`place = true` in `.types`), the fixer is `move`, and they don't go
alone. Their household comes too: a partner, children under 18 with no family of their own, and a parent
living without a partner, as long as they live in the same place. The rest of the near family is listed and
stays. Fields the generator takes from the town (`continent = "its.continent"`) change with the home. Links left
behind are listed as well: a workplace that names them, or the town's own list of leaders, is left empty unless
you keep it or give it to somebody. Friends and rivals are kept.

```
gen village --from Greyvale --use village.0/folk.0=Bram --move village.0/folk.0.location=household
    --left "The Smithy.controlled_by=Wat"
```

`--move` also takes `alone`, `stay`, or the names of those who come.

A stage can tie earlier drafts together instead of making notes:

```toml
[[stage]]
id = "feuds"
ties = "rivals"        # the field set on both ends (`back = "..."` for the second end, if it differs)
among = "households"   # pairs drawn from this stage's drafts
n = [0, 2]
optional = true
```

Pairs already linked some other way (friends, kin) are skipped. Somebody the `among` stage found
there already can be in a pair with a new draft, but two of them never are.

A stage can also add to drafts that are there, once there are others for them to link to:

```toml
[[stage]]
id = "aims"
generator = "aim"      # started from each of them; what it picks becomes part of that draft
to = "households"
chance = 0.4
optional = true
```

This is how somebody gets something to want and a real neighbour in the way: the `aim` generator picks
`opposed_by` with a query, which finds the people of this run as well as those who lived there. The
draft keeps its key, so its fields are pinned and rerolled like the rest. Notes that were there
already are left alone, unless the stage says `fill = true`: then a note the run started from, or one used
in a place, gets a value for each field it leaves blank. What it says already stays, and the pickers read
it. So the run that makes a new ruin can also give a past to one you wrote:

```toml
[[stage]]
id = "past"
generator = "ruin-past"
to = "ruin"
fill = true
optional = true
```

Every draft has a key that is its path: `village.0/folk.2`. Pins, rerolls and kept conflicts hang on
the key, and each draft's seed comes from (run seed, key), so rerolling one villager, or switching a
stage off, leaves every other draft as it was. A request with the same seed always gives the same
draft. To run a generator that shares a pipeline's name, ask for `gen:<name>`.

### Options and presets

What a run makes can be changed without changing its pipeline: in the panel's **Advanced** section, or
with `gen`. The options are by stage:

| Option | `gen` | Says |
|---|---|---|
| count | `--count folk=2-4` | how many new ones, whatever is there already |
| chance | `--chance spouse=always` | the odds each is made (`never`, `always` or 0 to 1) |
| limit | `--limit folk.age=20-40`, `--limit "folk.trade=smith; miller"` | what a field may be |
| field chance | `--chance folk.affiliation=never` | the odds a field has a value |
| between | `--between "feuds=Edda; village.0/households.1"` | who a tie is between: one end, or both |
| surnames | `--surnames folk=allow` | whether strangers may share a surname |

`gen <run> --fields folk` lists what can be limited. A limit doesn't replace a field's picker: what
it gives stands when it is allowed, and is picked again from what is left when it isn't. So the other
fields, and the drafts that already fit, stay as they were. A value the picker would never give is taken as it is.

Somebody new isn't given the surname of anybody in the run, or found there, unless a picker gives them that
family (`parts = { family = ... }`) or the grammar has too few names to avoid it.

Options kept by name are a preset, `.lorewright/presets/<name>.toml` (**Save preset**, or
`gen --save-preset "Smiths and millers"`; `--preset` uses one):

```toml
run = "village"
off = ["elder"]

[stage.folk]
count = [4, 6]

[stage.folk.fields.trade]
only = ["smith", "miller"]

[stage.folk.fields.age]
range = [20, 40]
```

### Loose threads

What is unsettled round a place is in its notes already: two people at odds, a workplace nobody keeps. A
file in `.lorewright/threads/` says how to find one kind of it:

```toml
# .lorewright/threads/opposed.toml
name = "Opposed"
from = ["settlement"]                       # traits of the notes to look round; any when left out
query = 'character && location == "{it}"'   # {it} is the note looked round
each = "opposed_by"                         # one for every link in this field, once for a pair
says = "{it} wants {its.aim}, and {other} is in the way"   # {it} is now the note found
run = "job"                                 # what can start from it
start_from = "{its.location}"               # the note that starts from; the one found when left out
set = { npcs = ["{it}", "{other}"] }        # fields for the first note it makes
```

The Generate panel lists them under **Loose threads** for the open note, with a button to start the
run. `gen threads --from Greyvale` prints them, each with its command. Nothing is stored: one is gone
when the notes no longer say it.

## Conflicts and fixers

After every change the draft is validated. Built-in rules:

| Rule | When | Fixers |
|---|---|---|
| `unnamed` | a draft has no name (locking in is refused) | `reroll` |
| `name-echo` | a name given by hand sounds too like one in the vault | `reroll`, `keep` |
| `ask` | a generator left fields for you to fill in | `keep` |
| `on-water` | a place drafted at a point in the sea | `keep` |
| `replaces` | a draft would take somebody's place in a link that holds only one, kept two-way (a second `spouse`); locking in is refused until it is allowed | `replace` |
| `elsewhere` | an existing note used here keeps another value where the run would link it | `change` (`move` for a home), `keep` |
| `age-order` | a child older than a parent allows | `reroll`, `keep` |

The vault check also runs on the staged notes: new errors are shown before you lock in. Two-way
links (a village's province listing it) are kept by core, not by each generator.

## Roles and titles

`role` on a character is a neutral key (`head`, `ruler`, `priest`) and `role_of` the place or group
it is held over. `.lorewright/roles.toml` turns that into words:

```toml
[head]
word = "Headman"
female = "Headwoman"
[head.Marshfolk.settlement]
word = "Reeve"
```

The most specific entry wins: culture, then the trait of what the role is `of`. The head of
a Marshfolk settlement reads "Reeve of Millford". `lorewright titles [note]` prints them.

A person with no `culture:` takes it from what the role is of, walking up its `parent_faction`,
`controlled_by`, `enclave_of` and `province`. `[cultures]` in roles.toml names which notes count as a
culture (`Marshfolk = ["The Greyfen League"]`), and a note's own name works as a key too
(`[ruler."Salt Company"]`). A link's display text names the place: `role_of: "[[Barony of
Millford|Millford]]"` reads "Baron of Millford".

## Extending, in Rust

`crates/gen/src/rules.rs` holds the extension points: `Generator` (makes a draft), `Validator`
(finds conflicts, read-only) and `Fixer` (turns a conflict into a changed request). The built-in
rules use the same traits. Add yours to a `Registry`.

Code that reads note fields should use the typed accessors that `lorewright types-rust --out
fields.rs` writes from `.types/`: `character::father(&note)`. A field renamed or removed in
`.types/` then fails to compile wherever it is read, and `lorewright_core::typed::recording`
returns the fields a piece of code actually read, so dependencies never need listing by hand.
