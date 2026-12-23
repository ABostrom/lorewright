---
components: [command]
status: done
summary: "List recent changes made through Lorewright (newest first)"
area: "[[The command line]]"
usage: "lorewright history [--limit <n>]"
group: read
writes: "no"
see_also:
  - "[[Undo and the journal]]"
---
# lorewright history

List recent changes made through Lorewright (newest first).

## Usage

%% help: start %%
`lorewright history [--limit <n>]`

| Argument | What |
|---|---|
| `--limit <n>` | How many changes to list (0: all) (default 20) |
%% help: end %%

## Examples

```
lorewright history
```

## Notes

See [[Undo and the journal]].
