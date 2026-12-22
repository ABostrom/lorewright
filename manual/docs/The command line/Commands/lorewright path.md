---
components: [command]
status: done
summary: "The shortest chain of links either way"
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

Skips realm/continent/era notes and notes linked from very many others unless --via names them.
%% help: end %%

## Examples

```
lorewright path "Isolde Marrin" "Salt Company"
lorewright path "Isolde Marrin" "Salt Company" --via affiliation,rival_factions
```

## Notes

See [[Ties]].
