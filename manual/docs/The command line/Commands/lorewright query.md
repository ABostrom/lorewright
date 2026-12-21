---
components: [command]
status: done
summary: "Find notes"
area: "[[The command line]]"
usage: "lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--limit <n>]"
group: find
writes: "no"
in_app: "[[Content Browser]]"
see_also:
  - "[[Queries]]"
---
# lorewright query

Find notes. `Character && house == [[House Vey]] && age > 16`.

## Usage

%% help: start %%
`lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--limit <n>]`

| Argument | What |
|---|---|
| `<expr>` | The query. Leave it out with --view |
| `--view <name>` | Run a saved view instead (by name) |
| `--select <a,b>` | Comma-separated fields to print for each match |
| `--count` | Print only how many match |
| `--limit <n>` | At most this many matches (0: all) (default 0) |

`Character && house == [[House Vey]] && age > 16`
%% help: end %%

## Examples

```
lorewright query 'settlement && size >= town' --select province,size
lorewright query 'character && house == ""' --count
lorewright query --view "Old Imperials" --limit 10
```

## Notes

See [[Queries]].
