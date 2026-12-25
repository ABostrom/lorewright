---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: inventory
crate: crates/plugins/inventory
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright inventory]]"
  - "[[lorewright move-item]]"
  - "[[lorewright rumours]]"
rules: []
files: []
build_steps: []
traits:
  - item
summary: The items and goods of people, groups and places, with each item's history
covers:
  - crates/plugins/inventory/**
verified_at: a7d616df79f51961ce2085b36cb82f8cebb6bbcf
---
# Inventory

## What it does

Shows what each person, group and place has. It is experimental: still being tried out.

An item is an ordinary note with the trait `item`. Its own fields say where it is, so the holder's note
never lists it and the two can't disagree:

| Field | Holds |
|---|---|
| `owner` | the person or group that has it |
| `location` | the place it is in |
| `kind`, `rarity`, `condition` | what it is |
| `properties`, `attunement`, `curse` | what it does |
| `maker`, `made_for`, `made_at`, `seen_at`, `bearers`, `lost_in`, `sought_by` | its history |

An item needs neither an owner nor a location: those with no holder have a line of their own.

Ordinary goods, such as rope and coins, need no notes. They are lines in the `carries` or `stock` list of
the holder's note. End a line with an amount (`silver x14`, `lamp oil, 3 flasks`) and it is shown apart.

The **Inventory** panel lists the holders on the left, the items and goods of the one chosen in the middle,
and the chosen item with its history on the right.

- **Move to…** gives the item to any person, group or place. Dragging it onto a holder does the same. Whoever
  had it is added to its `bearers`.
- **Add item** makes a note for a new item, with the chosen holder. **Add goods** adds a line.
- **All items** is a table of every item. Both views can be narrowed by rarity, and by words or a query
  ([[Queries]]).
- **Generate** opens the [[Generate plugin]], starting from the chosen holder.
- A right click on an item has the rest: open, remove the holder, rename, delete.
- Ctrl Z takes back the last change.

## Secrets

A field named in an item's `hidden_fields` is left out of handouts, exports and the public website
([[Hiding from the public]]). The panel marks it **GM only**. To hide or show who has an item, right-click it. An
item whose holder is hidden stays that way when it moves, and its `bearers` are hidden too once a hidden
holder is added to them.

## Rumours

A rumour is a note with the trait `account` that is `about` an item, and gives its holder or its place as the
teller has it:

```yaml
components: [account]
about: "[[The Ninth Lantern]]"
owner: "[[Salt Company]]"
told_by:
  - "[[Tobias Quill]] (lie)"
```

The item's own note settles whether it is so, and the panel lists each rumour with the answer:

| Shown | When |
|---|---|
| True | the item is there, or with them, now |
| Out of date | it was once: its history says so |
| Mistaken | it isn't so, and the teller believes it |
| Lie | it isn't so, and the teller knows: `(lie)` after their name |
| Unsettled | the item's note doesn't say who has it or where it is |

Nothing is written down, so when the item moves the answers change with it. A rumour of something else, such as a
curse, goes by its own `truth`. [[Knowledge]] has more on who believes what.

## Your own fields

The [[Plugins page]] has a setting for each kind of field, for a vault that calls them something else, and
one each for the queries that find the items (`item || artifact` to begin with) and the rumours (`account`). Who can hold an item goes by the
`to` of its `owner` and `location` fields in the [[Types folder]].

A vault that has an `item` trait of its own keeps it. Copy over any of the fields above that you want.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on inventory
lorewright inventory "Wren Marrin"
lorewright move-item "Tide Bell" Harrowmouth
lorewright rumours "Tide Bell"
```

Switched off again, the items are still there as notes.
