---
components: [command]
status: done
summary: "The vault's maps: the world map, and maps of single places (a city, a district)"
area: "[[The command line]]"
plugin: "[[Map plugin]]"
usage: "lorewright maps <COMMAND>"
group: maps
writes: "yes"
in_app: "[[Map panel]]"
see_also:
  - "[[Map files]]"
  - "[[Nested maps]]"
  - "[[Region fill]]"
---
# lorewright maps

The vault's maps: the world map, and maps of single places (a city, a district).

## Usage

%% help: start %%
```text
The vault's maps: the world map, and maps of single places (a city, a district)

Usage: lorewright maps [OPTIONS] <COMMAND>

Commands:
  list   Every map, nested under the map it sits in, with how many places each has
  new    Give a place a map of its own from a picture: copies it to images/maps/ and starts maps/<place>.json (same format as the world map, keyed by note name)
  place  Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry land near the middle (or near --near "x,y")
  find   Which maps a note is on, and where
  fill   Smart region fill: the outline of the painted region around "x,y" (map fractions), as an area's corners. With --save NAME it is written to the map as NAME's area
  help   Print this message or the help of the given subcommand(s)

Options:
```
%% help: end %%

## Examples

```
lorewright maps list
lorewright maps new "Lion's Rest" plan.jpg
lorewright maps place "Lion's Rest" "Old Gate" --at 0.41,0.63
lorewright maps find "Old Gate"
lorewright maps fill 0.19,0.69 --save Vasir
```

## Notes

See [[Map files]], [[Nested maps]], [[Region fill]].
