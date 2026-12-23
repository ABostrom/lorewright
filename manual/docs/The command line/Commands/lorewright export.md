---
components: [command]
status: done
summary: "Write the notes for another tool"
area: "[[The command line]]"
usage: "lorewright export [<format>] [--out <dir>] [--where <query>] [--view <name>] [--audience <public|gm>] [--allow-unhidden] [--opt <key=value>]"
group: share
writes: "yes"
see_also:
  - "[[Exports]]"
---
# lorewright export

Formats are json, foundry and any another plugin adds.

## Usage

%% help: start %%
`lorewright export [<format>] [--out <dir>] [--where <query>] [--view <name>] [--audience <public|gm>] [--allow-unhidden] [--opt <key=value>]`

| Argument | What |
|---|---|
| `<format>` | json, foundry, or one a plugin adds. Leave it out to list them |
| `--out <dir>` | Folder to write into (required) |
| `--where <query>` | Only notes this query matches |
| `--view <name>` | Only notes a saved view finds |
| `--audience <public\|gm>` | `public` keeps the wiki's hiding rules; `gm` exports everything (default public) |
| `--allow-unhidden` | Export for the public even though a switched-off plugin's secrets would show |
| `--opt <key=value>` | A setting for the exporter (repeatable) |

Files go outside docs/ and nothing in the vault changes. The shapes are in docs/Export.md

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright export
lorewright export json --out ../lore-export
lorewright export foundry --out ../pack --where 'region || settlement' --audience public
```

## Notes

See [[Exports]].
