---
components: [command]
status: done
summary: "Notes nothing links to"
area: "[[The command line]]"
usage: "lorewright orphans [--names] [--only <path>]"
group: find
writes: "no"
see_also:
  - "[[Keep a vault clean]]"
---
# lorewright orphans

Notes nothing links to.

## Usage

%% help: start %%
`lorewright orphans [--names] [--only <path>]`

| Argument | What |
|---|---|
| `--names` | Only the names, not the paths |
| `--only <path>` | Only notes whose path contains this text |
%% help: end %%

## Examples

```
lorewright orphans --only Places
```

## Notes

See [[Keep a vault clean]].
