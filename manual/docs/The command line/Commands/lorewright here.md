---
components: [command]
status: done
summary: "What the world map knows about a point (\"x,y\" fractions): the region, rivers, coast, mountains and settlements around it"
area: "[[The command line]]"
plugin: "[[Map plugin]]"
usage: "lorewright here <at>"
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
`lorewright here <at>`

| Argument | What |
|---|---|
| `<at>` | A point on the world map, "x,y" fractions of the picture (from the left, from the top) |

What a generator made there reads as `{here.*}`
%% help: end %%

## Examples

```
lorewright here 0.42,0.61
```

## Notes

See [[Map points]].
