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
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Vaults

## In short

A vault is a folder. Notes live in its `docs/` folder when it has one, else anywhere in it.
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

Never read: `.obsidian`, `.smart-connections`, `.trash`, and any hidden folder, `node_modules` or
`__pycache__` when looking for pictures.

A vault is usually a git repository too. Lorewright doesn't need one, but [[Publish and Pull]]
and [[Sync]] do.

The app's own settings (theme, keys, window layout, the last vault) are kept outside the vault, in
`%APPDATA%\Lorewright` on Windows, so a vault never carries one person's preferences.

## Examples

This manual: `manual/` holds `.types/`, `.lorewright/` and `docs/`.
