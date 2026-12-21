---
components: [command]
status: done
summary: "Notes that name this one (or an alias) in plain text without linking it"
area: "[[The command line]]"
usage: "lorewright mentions <NOTE>"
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
```text
Notes that name this one (or an alias) in plain text without linking it

Usage: lorewright mentions [OPTIONS] <NOTE>

Arguments:
  <NOTE>  

Options:
      --link           Turn every mention listed into a link
      --limit <LIMIT>  [default: 50]
```
%% help: end %%

## Examples

```
lorewright mentions "Saffron River"
lorewright mentions "Saffron River" --link
```

## Notes

See [[Link unlinked mentions]].
