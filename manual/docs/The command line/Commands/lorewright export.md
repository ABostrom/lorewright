---
components: [command]
status: done
summary: "Write the notes for another tool (json, foundry, or a format an extension adds)"
area: "[[The command line]]"
plugin: "[[Export plugin]]"
usage: "lorewright export <format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]"
group: share
writes: "yes"
see_also:
  - "[[Exports]]"
---
# lorewright export

Formats are json, foundry and any an extension adds.

## Usage

%% help: start %%
`lorewright export <format> --out <dir> [--where <query>] [--view <name>] [--audience public|gm] [--opt key=value]`

| Argument | What |
|---|---|
| `<format>` | json, foundry, or one an extension adds (`lorewright plugins` lists them) |
| `--out <<dir>>` | folder to write into (required) |
| `--where <<query>>` | only notes this query matches |
| `--view <<name>>` | only notes a saved view finds |
| `--audience <public\|gm>` | public (default) keeps the wiki's hiding rules; gm exports everything |
| `--opt <key=value>` | a setting for the exporter (repeatable) |

Writes files outside docs/; nothing in the vault changes. Shapes: docs/Export.md.

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright export
lorewright export json --out ../lore-export
lorewright export foundry --out ../pack --view "Player handbook" --audience public
```

## Notes

See [[Exports]].
