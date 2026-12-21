---
components: [command]
status: done
summary: "Find notes"
area: "[[The command line]]"
usage: "lorewright query [EXPR]"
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
```text
Find notes. `Character && house == [[House Vey]] && age > 16`

Usage: lorewright query [OPTIONS] [EXPR]

Arguments:
  [EXPR]  The query. Leave it out with --view [default: ""]

Options:
      --view <VIEW>      Run a saved view instead (by name)
      --select <SELECT>  Comma-separated fields to print for each match
      --count            Print only how many match
      --limit <LIMIT>    [default: 0]
```
%% help: end %%

## Examples

```
lorewright query 'settlement && size >= town' --select province,size
lorewright query 'character && house == ""' --count
lorewright query --view "Old Imperials" --limit 10
```

## Notes

See [[Queries]].
