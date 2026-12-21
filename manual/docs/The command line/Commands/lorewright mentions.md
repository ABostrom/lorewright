---
components: [command]
status: done
summary: "Notes that name this one (or an alias) in plain text without linking it"
area: "[[The command line]]"
usage: "lorewright mentions <note> [--link] [--limit <n>]"
group: find
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Link unlinked mentions]]"
---
# lorewright mentions

Notes that name this one (or an alias) in plain text without linking it.

## Usage

%% help: start %%
`lorewright mentions <note> [--link] [--limit <n>]`

| Argument | What |
|---|---|
| `<note>` | The note whose name to look for |
| `--link` | Turn every mention listed into a link |
| `--limit <n>` | How many to list (default 50) |

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright mentions "Saffron River"
lorewright mentions "Saffron River" --link
```

## Notes

See [[Link unlinked mentions]].
