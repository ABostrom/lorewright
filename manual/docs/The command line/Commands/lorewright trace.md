---
components: [command]
status: done
summary: "Follow the painted map from one point to another (map fractions \"x,y\"), along pixels like those at the two ends: prints the corners as JSON, ready for the map file"
area: "[[The command line]]"
plugin: "[[Map plugin]]"
usage: "lorewright trace <FROM> <TO>"
group: maps
writes: "no"
in_app: "[[Map panel]]"
see_also:
  - "[[Map panel]]"
---
# lorewright trace

Follow the painted map from one point to another (map fractions "x,y"), along pixels like those at the two ends: prints the corners as JSON, ready for the map file.

## Usage

%% help: start %%
```text
Follow the painted map from one point to another (map fractions "x,y"), along pixels like those at the two ends: prints the corners as JSON, ready for the map file

Usage: lorewright trace [OPTIONS] <FROM> <TO>

Arguments:
  <FROM>  
  <TO>    

Options:
      --map <MAP>    The place whose map to follow (default: the world map)
```
%% help: end %%

## Examples

```
lorewright trace 0.31,0.40 0.36,0.52
lorewright trace 0.2,0.3 0.4,0.5 --map "Lion's Rest"
```

## Notes

See [[Map panel]].
