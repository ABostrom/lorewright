# Export: taking the lore out

Writers and designers want the world somewhere else: in a game engine, on a virtual tabletop, in a
story bible beside a manuscript. `lorewright export` writes a chosen set of notes in a format another
tool reads. It never changes the vault. The command is Lorewright's own (`crates/exchange`); the
formats are plugins', two of them from the Export formats plugin (`crates/plugins/export`).

## The three questions every export answers

1. **Which notes.** All of them, a query (`--where 'character && living_status == living'`), or a saved view
   (`--view "Towns"`). The same query language as the content browser.
2. **For whom.** `--audience public` (the default) or `--audience gm`.
   - *public* follows the wiki's hiding rules exactly as the site does: no notes under `Story/`,
     none with `publish: false`, no "Behind the screen" callouts, no `%% comments %%`
     and no `<!-- comments -->` outside code. It also cuts
     `[!truth]` callouts (secrets in the knowledge format) unless they say `secret:: false`.
     Link fields that point at a hidden note lose that item, so a public export never names a
     hidden note in its data. Body links to a hidden note become plain text, as on the site,
     Markdown links (`[him](Sub/Him.md)`) too, whose paths would name it.
     Fields a note lists in `hidden_fields` (`hidden_fields: [curse, location]`) are left out, and so is
     the list itself.
     The cuts to the text come from the plugins that keep secrets (GM notes, Knowledge). While one of them
     is switched off, a public export that would carry what it hides is refused, naming the
     plugin and the notes; `--allow-unhidden` writes it anyway. `lorewright site --public` and
     `lorewright handout` refuse the same way, and the Handout panel warns.
   - *gm* keeps everything except `%% comments %%`.
3. **In what shape.** A format, below.

Links between exported notes stay links in the target's own form. Links to notes outside the set
(but not hidden) become plain names.

## Formats

| Format | For | What it writes |
|---|---|---|
| `json` | game engines, scripts, other apps | `lore.json`: every note with its name, path, traits, fields (lists as arrays, links as names), `links` by field, and its markdown text. Plus `schema` (the traits in use). Stable and diff-friendly: notes sorted by name. |
| `foundry` | Foundry VTT (v11 and later) | `foundry/<Name>.json`: one JournalEntry per note with one text page (HTML), in a folder per first trait. Links become `@UUID[JournalEntry.<id>]{text}`; ids are fixed per note name, so a re-import replaces rather than duplicates. `import.js` is a script macro that creates the folders and entries. |

`lorewright export` with no format lists every format on offer, including those other plugins
add (`csv`, from the example in `examples/csv-export`).

Later formats, in order of likely use:

- **Story bible** (`bible`): one markdown or HTML book for a saved view (people, places, timeline
  slice), grouped by trait, with a contents page. Useful for novels and campaign handbooks.
- **Images and maps**: copy embedded images, and the world map with pins as a Foundry scene.
- **Two-way**: `lorewright import json <dir>` already brings a JSON export back in (new notes, or
  `--update` over existing ones; see [Plugins.md](Plugins.md#importers)). Still to do: bring entries edited in another tool back in as proposed changes through the
  core's transactions (needs the diff/merge work from Sync first).

## Using it

```
lorewright export json    --out ../lore-export
lorewright export foundry --out ../foundry-pack --where 'region || settlement' --audience public
```

For Foundry: copy the `foundry` folder into your Foundry `Data` folder (for example
`Data/lore`), make a new Script macro, paste `import.js` into it, set `FOLDER` at the top to that
path, and run it as the GM. Running it again updates the same entries.

## Adding a format: exporters

Every format is an **exporter**. Lorewright does the shared part once: picks the notes, cuts what the
audience mustn't see, and builds a **bundle**. It stays built in, so no plugin decides what readers
may see. An exporter only turns that bundle into files. JSON and Foundry come from the Export formats
plugin, and go when it is switched off; other plugins add theirs with
`Plugin::exporters()` (see [Packages.md](Packages.md)). `lorewright export <name>` runs it.

The bundle is `lore.json`'s shape, plus each note's text as HTML:

```json
{
  "format": "lorewright-export", "version": 1, "audience": "public",
  "traits": ["character", "settlement"],
  "notes": [
    {
      "name": "Greyvale", "path": "Places/Greyvale.md", "traits": ["settlement"],
      "fields": {"province": "Greyfen", "leadership": ["Reeve Aldric"]},
      "links": {"leadership": ["Reeve Aldric"]},
      "text": "A town under [[Reeve Aldric|the reeve]].",
      "html": "<p>A town under <a class=\"wl\" href=\"#/n/Reeve%20Aldric\">the reeve</a>.</p>"
    }
  ]
}
```

- `text` keeps `[[links]]` only to other exported notes; links to anything else are plain words. A
  Markdown link to a note (`[the reeve](Reeve%20Aldric.md)`) is given as a `[[link]]`.
- `html` links exported notes as `<a class="wl" href="#/n/<Name>">`, so an exporter can rewrite
  them to its platform's link form.
- An exporter returns files as paths inside the `--out` folder; a path that would land outside it
  (`..`, absolute) is refused and nothing is written.
- `--opt key=value` (repeatable) passes settings through: `lorewright export csv --opt text=yes`.

A native exporter (in a crate of this repo or a plugin) is a plain function:

```rust
fn exporters(&self) -> Vec<Exporter> {
    vec![Exporter::new("bible", "one book for a view", &bible)]
}

fn bible(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let bundle: serde_json::Value = serde_json::from_str(cx.bundle).map_err(|e| e.to_string())?;
    // cx.vault, cx.schema and cx.notes are there too, for exporters that need more than the bundle.
    // In a package cx.vault holds only what the audience may see; built in it is the whole vault.
    Ok(vec![OutFile::new("bible.md", "...")])
}
```

## Not decided

- Whether exports should carry images by default (size) or only on `--images`.
- Per-player audiences (a player's race and faction choosing what they know) wait for the
  knowledge plugin's reveals, which are deferred.
