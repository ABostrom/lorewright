---
components: [command]
status: done
summary: "The plugins built into this CLI that the vault has on (.lorewright/plugins.toml)"
area: "[[The command line]]"
usage: "lorewright plugins [--on <ids>] [--off <ids>] [--check]"
group: extensions
writes: "yes"
in_app: "[[Plugins page]]"
see_also:
  - "[[Plugins]]"
  - "[[Plugins file]]"
---
# lorewright plugins

The plugins built into this CLI that the vault has on (.lorewright/plugins.toml). Views live in the app, so only plugins that work without it are listed.

## Usage

%% help: start %%
`lorewright plugins [--on <ids>] [--off <ids>] [--check]`

| Argument | What |
|---|---|
| `--on <ids>` | Switch these on (plugin ids) |
| `--off <ids>` | Switch these off |
| `--check` | Start each one that runs from its package, to see that this Lorewright is whole |

Views live in the app, so only plugins that work without it are listed

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins
lorewright plugins --on rpg
lorewright plugins --off graph,timeline
```

## Notes

See [[Plugins]], [[Plugins file]].
