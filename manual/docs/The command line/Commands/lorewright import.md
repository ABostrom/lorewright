---
components: [command]
status: done
summary: "Bring notes in from a folder or file (markdown, json, or an importer an extension adds)"
area: "[[The command line]]"
usage: "lorewright import <importer> <source> [--opt key=value] [--update]"
group: other
writes: "yes"
---
# lorewright import

Bring notes in from a folder or file (markdown, json, or an importer an extension adds).

## Usage

%% help: start %%
`lorewright import <importer> <source> [--opt key=value] [--update]`

| Argument | What |
|---|---|
| `<importer>` | markdown, json, or one an extension adds (`lorewright plugins` lists them) |
| `<source>` | the file or folder to read from |
| `--opt <key=value>` | a setting for the importer (repeatable) |
| `--update` | set the fields and replace the text of notes the vault already has (otherwise they are skipped) |
| `--dry-run` | show the change as a diff and write nothing |
| `--force` | write even if the import adds checker errors |

Settings: markdown takes trait=<trait> (the trait for notes with no components:) and flat=yes (put notes where their trait usually lives, not in the source's folders); json takes flat=yes. Everything goes in as one change: checked first, refused if it adds checker errors, and `lorewright undo` takes it back.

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
