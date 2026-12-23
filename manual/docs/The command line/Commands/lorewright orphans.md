---
components: [command]
status: done
summary: "Notes nothing links to"
area: "[[The command line]]"
usage: "lorewright orphans [--names] [--limit <n>] [--only <path>]"
group: find
writes: "no"
see_also:
  - "[[Fix vault problems]]"
---
# lorewright orphans

Notes nothing links to.

## Usage

%% help: start %%
`lorewright orphans [--names] [--limit <n>] [--only <path>]`

| Argument | What |
|---|---|
| `--names` | Only the names, not the paths |
| `--limit <n>` | How many to list (all unless given) |
| `--only <path>` | Only notes whose path contains this text |
%% help: end %%

## Examples

```
lorewright orphans --only Places
```

## Notes

See [[Fix vault problems]].
