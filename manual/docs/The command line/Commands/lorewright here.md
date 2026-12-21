---
components: [command]
status: done
summary: "What the world map knows about a point (\"x,y\" fractions): the region, rivers, coast, mountains and settlements around it"
area: "[[The command line]]"
plugin: "[[Map plugin]]"
usage: "lorewright here <AT>"
group: maps
writes: "no"
in_app: "[[Map panel]]"
see_also:
  - "[[Map points]]"
---
# lorewright here

What the world map knows about a point ("x,y" fractions): the region, rivers, coast, mountains and settlements around it. What a generator made there reads as `{here.*}`.

## Usage

%% help: start %%
```text
What the world map knows about a point ("x,y" fractions): the region, rivers, coast, mountains and settlements around it. What a generator made there reads as `{here.*}`

Usage: lorewright here [OPTIONS] <AT>

Arguments:
  <AT>  

Options:
```
%% help: end %%

## Examples

```
lorewright here 0.42,0.61
```

## Notes

See [[Map points]].
