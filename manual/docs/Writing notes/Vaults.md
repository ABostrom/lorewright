---
components: [concept]
status: done
summary: A folder of notes, and where Lorewright looks inside it
area: "[[Writing notes]]"
see_also:
  - "[[Open a vault]]"
  - "[[Vault settings folder]]"
covers:
  - crates/core/src/vault.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Vaults

## In short

A vault is a folder. Notes live in its `docs/` folder when it has one, else anywhere in it.
If your vault has a `docs/` folder that is only one of many, or that holds a website, write
`notes = "."` in `.lorewright/vault.toml` and the whole folder is read. For a vault that comes from
Obsidian, Lorewright works this out itself.
Pictures and other files may sit anywhere in the folder (usually `images/` beside `docs/`).

## Details

| Path | What |
|---|---|
| `docs/` | the notes, in any folders you like (optional: without it, the whole vault holds notes) |
| `.types/` | the traits: what kinds of note there are ([[Types folder]]) |
| `.lorewright/` | the vault's Lorewright settings: plugins, rules, views, calendar, generators ([[Vault settings folder]]) |
| `images/` | pictures; `![[x.jpg]]` finds a picture anywhere in the vault by its name |
| `maps/` | the world map and maps of places ([[Map files]]) |
| `exports/` | handouts and exports Lorewright writes on request (ignored by git) |

Hidden folders (any whose name starts with a dot, `.obsidian` included) never hold notes. Nor are
`AGENTS.md`, `CLAUDE.md` and `GEMINI.md` notes when they sit at the top of a vault without a `docs/`
folder: they are there for AI agents ([[Use Lorewright from scripts and agents]]).

A vault is usually a git repository too. Lorewright doesn't need one, but [[Publish and Pull]]
and [[Sync]] do.

The app's own settings (theme, keys, window layout, the last vault) are kept outside the vault, in
the [[App settings folder]], so a vault never carries one person's preferences.

## Examples

This manual: `manual/` holds `.types/`, `.lorewright/` and `docs/`.
