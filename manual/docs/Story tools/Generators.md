---
components: [concept]
status: done
summary: Rules in the vault that draft villages, people and buildings; nothing is written until you lock it in
area: "[[Story tools]]"
see_also:
  - "[[Generate panel]]"
  - "[[Generator files]]"
  - "[[lorewright gen]]"
covers:
  - crates/gen/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Generators

## In short

A generator makes new notes from rules kept in the vault. A run builds a **draft** first: reroll
any piece, give names by hand, switch stages off, apply fixes. Nothing is written until you **lock
it in**, as one change that a single undo takes back. Generators make data (fields, links, names),
never prose.

## Details

- **A generator** says what it makes, what a starting note passes on, and how each field is picked
  ([[Generator files]]).
- **A pipeline** chains generators into stages: a village, then two to four villagers, then
  perhaps a quarrel between two of them.
- **Pickers** choose each field: weighted tables, lists, values copied from the starting note or
  the map point, a query over the vault, a name grammar, a number range, a switch on another
  field.
- **Names** come from grammars per culture or kind, and a name too like one already in the vault
  is rerolled.
- **Where on the map**: started at a map point, a run knows the region, rivers, ranges and towns
  there ([[Map points]]), and locking in puts the first draft on the map if it is a place. A person
  or a faction gets no pin.
- **Conflicts** are checked after every change (no name, a child older than its parent allows, a
  place on water...), each with fixers. The vault checker runs on the staged notes too.
- **Missing information**: when a picker comes up empty ("no surnames for Marshfolk"), the gap is
  recorded and shown. `lorewright gen village --each region` lists every gap across the vault: a
  to-do list of lore still to settle, not something to fill in by guessing.
- **Reproducible**: each draft's seed comes from the run's seed and the draft's place in the
  pipeline, so rerolling one villager leaves the rest as they were, and the same seed always
  gives the same draft.

## Examples

In the example world:

```
lorewright gen list
lorewright gen village --from "Greyfen" --seed 7 --save draft.json
lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json
lorewright gen --request draft.json --choices village.0/folk.1.profession
lorewright gen --request draft.json --pin "village.0/folk.1.profession=Smith" --save draft.json
lorewright gen --request draft.json --lock
lorewright gen village --at 0.42,0.61
```
