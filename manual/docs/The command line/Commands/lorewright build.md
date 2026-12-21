---
components: [command]
status: done
summary: "Bring generated parts up to date: the map at the top of each placed note, the World Map note, a report of where the map and notes disagree, then the vault's own steps (.lorewright/build.toml)"
area: "[[The command line]]"
usage: "lorewright build"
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
```text
Bring generated parts up to date: the map at the top of each placed note, the World Map note, a report of where the map and notes disagree, then the vault's own steps (.lorewright/build.toml)

Usage: lorewright build [OPTIONS]

Options:
      --steps <STEPS>  Only these steps: maps (or its parts place-maps, world-map, map-report), scripts, and other plugins' steps such as kin-pairs (`lorewright plugins` lists them)
      --note <NOTES>   Only redraw these notes' maps
```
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
