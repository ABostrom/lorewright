---
components: [command]
status: done
summary: "Link targets with no note yet, most-linked first: the to-do list"
area: "[[The command line]]"
usage: "lorewright missing [--limit <n>]"
group: find
writes: "no"
see_also:
  - "[[Keep a vault clean]]"
---
# lorewright missing

Link targets with no note yet, most-linked first: the to-do list.

## Usage

%% help: start %%
`lorewright missing [--limit <n>]`

| Argument | What |
|---|---|
| `--limit <n>` | How many to list (default 30) |
%% help: end %%

## Examples

```
lorewright missing --limit 20
```

## Notes

See [[Keep a vault clean]].
