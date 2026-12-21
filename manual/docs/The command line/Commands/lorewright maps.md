---
components: [command]
status: done
summary: "The vault's maps: the world map, and maps of single places (a city, a district)"
area: "[[The command line]]"
plugin: "[[Map plugin]]"
usage: "lorewright maps <command>"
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
`lorewright maps <command>`

### maps fill

`lorewright maps fill <at> [--map <place>] [--spread <n>] [--save <note>]`

Smart region fill: the outline of the painted region around "x,y" (map fractions), as an area's corners.

| Argument | What |
|---|---|
| `<at>` | A point inside the region, "x,y" map fractions |
| `--map <place>` | The place whose map to fill on (default: the world map) |
| `--spread <n>` | How far the fill spreads into different colours (default 30) |
| `--save <note>` | Write the outline as this note's area |

With --save NAME it is written to the map as NAME's area

*It changes the vault.*

### maps find

`lorewright maps find <name>`

Which maps a note is on, and where.

| Argument | What |
|---|---|
| `<name>` | The note to look for |

### maps list

`lorewright maps list`

Every map, nested under the map it sits in, with how many places each has.

### maps new

`lorewright maps new <place> <picture>`

Give a place a map of its own from a picture: copies it to images/maps/ and starts maps/<place>.json (same format as the world map, keyed by note name).

| Argument | What |
|---|---|
| `<place>` | The note the map is of |
| `<picture>` | The picture file |

*It changes the vault.*

### maps place

`lorewright maps place <map> <name> [--at <x,y>] [--near <x,y>]`

Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry land near the middle (or near --near "x,y").

| Argument | What |
|---|---|
| `<map>` | The place whose map it goes on |
| `<name>` | The note to place |
| `--at <x,y>` | Exactly here, "x,y" map fractions |
| `--near <x,y>` | On free dry land near "x,y" |

*It changes the vault.*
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
