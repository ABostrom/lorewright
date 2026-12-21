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
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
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

[fields]                                 # see Fields and Field types
province = { type = "link", to = ["region"] }
size = { type = "enum", values = ["hamlet", "village", "town", "city"] }

[relations]                              # see Two-way links
province = { inverse = "region.settlements" }
```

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
| `extension` | an example extension | `area` ↔ `area.pages` |
