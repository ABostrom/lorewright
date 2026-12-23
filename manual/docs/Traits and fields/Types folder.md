---
components: [file]
status: done
summary: ".types/<trait>.toml: one file per trait, plus _common.toml"
area: "[[Traits and fields]]"
path: .types/
format: folder
written_by: you
see_also:
  - "[[Traits]]"
  - "[[Design your own traits]]"
covers:
  - crates/core/src/types.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Types folder

## What it holds

One TOML file per trait, named after it, and `_common.toml` for fields any note may have
([[Common fields]]). A vault with no `.types/` folder isn't typed: its notes still open, link and
search, but have no forms, no target checks and no trait filters, unless a world pack is on
([[RPG world pack]]).

## Format

```toml
name = "settlement"                      # the trait's name, as components: writes it
template = "templates/Settlement.md"     # optional: an Obsidian template (from the vault's root)
body = ["Overview", "History"]           # sections a new note starts with
place = true                             # optional: these notes are places (see below)
colour = "#86CF86"                       # optional: what links to these notes wear

[fields]                                 # see Fields and Field types
province = { type = "link", to = ["region"] }
size = { type = "enum", values = ["hamlet", "village", "town", "city"] }

[relations]                              # see Two-way links
province = { inverse = "region.settlements" }

[[views]]                                # see Views on every note of a kind
title = "Who lives here"
table = """
from: character
via: home
"""
```

`place = true` says notes of this trait are places: a note made from one (New note from here,
`lorewright new --from`) gets it in its own trait's place field, when that is text. A place field is
one marked `place = true` ([[Fields]]): `location`, `inside`, `province`. The map shows a note that
isn't on it at the first place such a field names.

`colour` is what links to these notes wear in the editor, and their dots and bars in the graph,
timeline and family tree. One colour is darkened to read on a light theme; to pick both, write
`colour = { dark = "#86CF86", light = "#2A692A" }`. A trait without one gets a steady colour of its
own. [[Settings]] can change it for the vault without touching the types.

Changes to `.types/` are picked up when the vault reloads; the app watches the folder.

## Example

This manual's own traits, in `manual/.types/`:

| Trait | For | Two-way |
|---|---|---|
| `area` | a part of the manual (a hub page) | lists its `pages` |
| `guide` | a how-to | `area` ↔ `area.pages` |
| `concept` | an idea to understand | `area` ↔ `area.pages` |
| `panel` | a part of the app's window | `plugin` ↔ `plugin.panels` |
| `command` | one command-line command | `plugin` ↔ `plugin.commands` |
| `plugin` | a built-in plugin | lists its panels, commands, rules, files |
| `file` | a file in a vault | `plugin` ↔ `plugin.files` |
| `rule` | a checker rule | `plugin` ↔ `plugin.rules` |
| `example` | an example plugin | `area` ↔ `area.pages` |
