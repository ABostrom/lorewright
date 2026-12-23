---
components: [command]
status: done
summary: "The shortest chain of field links either way, and any shorter one through text"
area: "[[The command line]]"
plugin: "[[Ties]]"
usage: "lorewright path <a> <b> [--via f,g]"
group: ties
writes: "no"
see_also:
  - "[[Ties]]"
---
# lorewright path

The shortest chain of links either way.

## Usage

%% help: start %%
`lorewright path <a> <b> [--via f,g]`

| Argument | What |
|---|---|
| `<a>` | any two notes |
| `<b>` | any two notes |
| `--via <f,g>` | follow only these fields (and then hubs such as realms and continents are allowed) |

Follows links in fields, not in the text, and skips realm/continent/era fields and notes linked from very many others. If a way through any of those is shorter, it is given too, as the shortest of all (with --json, on the error output). `chains` lists several ways.
%% help: end %%

## Examples

```
lorewright path "Isolde Marrin" "Salt Company"
lorewright path "Isolde Marrin" "Salt Company" --via affiliation,rival_factions
```

## Notes

See [[Ties]].
