# Export: taking the lore out

Writers and designers want the world somewhere else: in a game engine, on a virtual tabletop, in a
story bible beside a manuscript. Export is a plugin (`crates/plugins/export`, id `export`) that
writes a chosen set of notes in a format another tool reads. It never changes the vault.

## The three questions every export answers

1. **Which notes.** All of them, a query (`--where 'character && living_status == alive'`), or a saved view
   (`--view "House Orien"`). The same query language as the content browser.
2. **For whom.** `--audience public` (the default) or `--audience gm`.
   - *public* follows the wiki's hiding rules exactly as the site does: no notes under `Story/`,
     none with `publish: false`, no "Behind the screen" callouts, no `%% comments %%`. It also cuts
     `[!truth]` callouts (secrets in the knowledge format) unless they say `secret:: false`.
     Link fields that point at a hidden note lose that item, so a public export never names a
     hidden note in its data. Body links to a hidden note become plain text, as on the site.
   - *gm* keeps everything except `%% comments %%`.
3. **In what shape.** A format, below.

Links between exported notes stay links in the target's own form. Links to notes outside the set
(but not hidden) become plain names.

## Formats

| Format | For | What it writes |
|---|---|---|
| `json` | game engines, scripts, other apps | `lore.json`: every note with its name, path, traits, fields (lists as arrays, links as names), `links` by field, and its markdown text. Plus `schema` (the traits in use). Stable and diff-friendly: notes sorted by name. |
| `foundry` | Foundry VTT (v11 and later) | `foundry/<Name>.json`: one JournalEntry per note with one text page (HTML), in a folder per first trait. Links become `@UUID[JournalEntry.<id>]{text}`; ids are fixed per note name, so a re-import replaces rather than duplicates. `import.js` is a script macro that creates the folders and entries. |

Later formats, in order of likely use:

- **Story bible** (`bible`): one markdown or HTML book for a saved view (people, places, timeline
  slice), grouped by trait, with a contents page. Useful for novels and campaign handbooks.
- **CSV** per trait, for spreadsheets and engine data tables (one column per field).
- **Images and maps**: copy embedded images, and the world map with pins as a Foundry scene.
- **Two-way**: bring entries edited in another tool back in as proposed changes through the
  core's transactions (needs the diff/merge work from Sync first).

## Using it

```
lorewright export json    --out ../lore-export
lorewright export foundry --out ../foundry-pack --view "Player handbook" --audience public
```

For Foundry: copy the `foundry` folder into your Foundry `Data` folder (for example
`Data/lore`), make a new Script macro, paste `import.js` into it, set `FOLDER` at the top to that
path, and run it as the GM. Running it again updates the same entries.

## Not decided

- Whether exports should carry images by default (size) or only on `--images`.
- Per-player audiences (a player's race and faction choosing what they know) wait for the
  knowledge plugin's reveals, which are deferred.
