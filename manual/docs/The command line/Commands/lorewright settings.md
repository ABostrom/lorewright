---
components: [command]
status: done
summary: "Each switched-on plugin's settings and this vault's values (.lorewright/plugins/<id>.toml); change one with --set, put a plugin back to its defaults with --reset"
area: "[[The command line]]"
usage: "lorewright settings [<plugin>] [--set <set>] [--reset]"
group: other
writes: "yes"
---
# lorewright settings

Each switched-on plugin's settings and this vault's values (.lorewright/plugins/<id>.toml); change one with --set, put a plugin back to its defaults with --reset.

## Usage

%% help: start %%
`lorewright settings [<plugin>] [--set <set>] [--reset]`

| Argument | What |
|---|---|
| `<plugin>` | Only this plugin |
| `--set <set>` | key=value, checked against the setting (needs a plugin) |
| `--reset` | Put the plugin back to its defaults (needs a plugin) |

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright settings
lorewright settings stamp --set field=modified
lorewright settings stamp --reset
```

## Notes

Global flags: [[Command line basics]].
