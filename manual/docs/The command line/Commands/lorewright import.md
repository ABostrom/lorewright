---
components: [command]
status: done
summary: "Bring notes in from a folder or file"
area: "[[The command line]]"
usage: "lorewright import [<importer>] [<source>] [--opt <key=value>] [--update]"
group: other
writes: "yes"
---
# lorewright import

Bring notes in from a folder or file (markdown, json, or an importer another plugin adds).

## Usage

%% help: start %%
`lorewright import [<importer>] [<source>] [--opt <key=value>] [--update]`

| Argument | What |
|---|---|
| `<importer>` | markdown, json, worldanvil, or one a plugin adds. Leave it out to list them |
| `<source>` | The file or folder to read from |
| `--opt <key=value>` | A setting for the importer (repeatable): `trait=character` for markdown's notes with no `components:`, or for World Anvil articles the vault has no trait for; `flat=yes` to file notes where their trait usually lives, not in the source's folders; `wikilinks=yes` to write markdown's `[text](Note.md)` links as `[[Note\|text]]` |
| `<importer>` | markdown, json, kanka, or one a plugin adds. Leave it out to list them |
| `<source>` | The file or folder to read from |
| `--opt <key=value>` | A setting for the importer (repeatable): `trait=character` for markdown's notes with no `components:`; `flat=yes` to file notes where their trait usually lives, not in the source's folders; `wikilinks=yes` to write markdown's `[text](Note.md)` links as `[[Note\|text]]`; `item=artifact` to choose the trait for a kind of Kanka entry; `unpublished=yes` to keep all of a Kanka campaign off the public site |
| `--update` | Set the fields and replace the text of notes the vault already has (otherwise they are skipped) |

Everything goes in as one change: checked first, refused if it adds checker errors (unless --force), and `lorewright undo` takes it back

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright import markdown ../old-notes --opt trait=character --dry-run
lorewright import json out/json/lore.json
lorewright import json out/json --update
```

## Notes

Global flags: [[Command line basics]].
