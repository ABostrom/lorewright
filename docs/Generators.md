# Generators

Generators make new notes from rules kept in the vault. A run builds a **draft** first: you can
reroll any piece, give names by hand, switch stages off and apply fixes, and nothing is written
until you **lock it in**, as one change that a single undo takes back.

In the app: **Generate** in the title bar. It starts from the note that is open (a province, a city,
a house), so what it makes belongs there. From the CLI: `lorewright gen` (see CLI.md).

## Files

| Folder | What |
|---|---|
| `.lorewright/generators/<name>.toml` | a generator: what it `makes`, what a starting note passes on (`[from.<trait>]`), pickers per field, how it's named |
| `.lorewright/pipelines/<name>.toml` | generators chained into stages |
| `.lorewright/lists/<name>.toml` | a named list of values, optionally in `[axes]` whose members exclude each other |
| `.lorewright/names/<name>.toml` | a name grammar: parts, patterns per kind, rules (`forbid`, `min`, `max`) |
| `.types/<trait>.toml` | `gen = { ... }` on a field: how that field is picked whenever that trait is generated |

Pickers are documented at the top of `crates/gen/src/lib.rs`. Generators make data only (fields,
links, names): never prose.

## Pipelines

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

Every draft has a key that is its path: `village.0/folk.2`. Pins, rerolls and kept conflicts hang on
the key, and each draft's seed comes from (run seed, key), so rerolling one villager, or switching a
stage off, leaves every other draft as it was. A request with the same seed always gives the same
draft. To run a generator that shares a pipeline's name, ask for `gen:<name>`.

## Conflicts and fixers

After every change the draft is validated. Built-in rules:

| Rule | When | Fixers |
|---|---|---|
| `unnamed` | a draft has no name (locking in is refused) | `reroll` |
| `name-echo` | a name given by hand sounds too like one in the vault | `reroll`, `keep` |
| `ask` | a generator left fields for you to fill in | `keep` |

The vault check also runs on the staged notes: new errors are shown before you lock in. Two-way
links (a village's province listing it) are kept by core, not by each generator.

## Extending, in Rust

`crates/gen/src/rules.rs` holds the extension points: `Generator` (makes a draft), `Validator`
(finds conflicts, read-only) and `Fixer` (turns a conflict into a changed request). The built-in
rules use the same traits. Add yours to a `Registry`.

Code that reads note fields should use the typed accessors that `lorewright types-rust --out
fields.rs` writes from `.types/`: `character::father(&note)`. A field renamed or removed in
`.types/` then fails to compile wherever it is read, and `lorewright_core::typed::recording`
returns the fields a piece of code actually read, so dependencies never need listing by hand.
