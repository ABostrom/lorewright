---
components: [command]
status: done
summary: "Link targets with no note yet, most-linked first: the to-do list"
area: "[[The command line]]"
usage: "lorewright missing [--limit <n>] [--names]"
group: find
writes: "no"
see_also:
  - "[[Keep a vault clean]]"
---
# lorewright missing

Link targets with no note yet, most-linked first: the to-do list.

## Usage

%% help: start %%
`lorewright missing [--limit <n>] [--names]`

| Argument | What |
|---|---|
| `--limit <n>` | How many to list (30 unless given, 0: all) |
| `--names` | Only the names, one a line and all of them: the cheapest answer to read |
%% help: end %%

## Examples

```
lorewright missing --limit 20
```

## Notes

See [[Keep a vault clean]].
