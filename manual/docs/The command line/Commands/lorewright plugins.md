---
components: [command]
status: done
summary: "The plugins built into this CLI that the vault has on (.lorewright/plugins.toml)"
area: "[[The command line]]"
usage: "lorewright plugins"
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
```text
The plugins built into this CLI that the vault has on (.lorewright/plugins.toml). Views live in the app, so only plugins that work without it are listed

Usage: lorewright plugins [OPTIONS]

Options:
      --on <ON>      Switch these on (plugin ids)
      --off <OFF>    Switch these off
```
%% help: end %%

## Examples

```
lorewright plugins
lorewright plugins --on rpg
lorewright plugins --off graph,timeline
```

## Notes

See [[Plugins]], [[Plugins file]].
