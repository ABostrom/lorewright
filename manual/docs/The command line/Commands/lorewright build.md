---
components: [command]
status: done
summary: "Bring generated parts up to date: runs each switched-on plugin's build steps (lorewright plugins lists them), then the vault's own (.lorewright/build.toml), as one checked change"
area: "[[The command line]]"
usage: "lorewright build [--steps <a,b>] [--note <notes>]"
group: build
writes: "yes"
see_also:
  - "[[Place maps]]"
  - "[[Build file]]"
---
# lorewright build

Bring generated parts up to date: the map at the top of each placed note, the World Map note, a report of where the map and notes disagree, then the vault's own steps (.lorewright/build.toml).

## Usage

%% help: start %%
`lorewright build [--steps <a,b>] [--note <notes>]`

| Argument | What |
|---|---|
| `--steps <a,b>` | Only these steps: a plugin's by name, or one of its parts (`lorewright plugins` lists them), and scripts for the vault's own |
| `--note <notes>` | Only these notes, for the steps that can work on some |

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright build
lorewright build --steps place-maps,world-map
lorewright build --note "Lion's Rest"
lorewright build --dry-run
```

## Notes

See [[Place maps]], [[Build file]].
