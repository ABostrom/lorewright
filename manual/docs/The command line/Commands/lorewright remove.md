---
components: [command]
status: done
summary: "Remove items from a list field (or clear a scalar)"
area: "[[The command line]]"
usage: "lorewright remove <ARGS>..."
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Fields]]"
---
# lorewright remove

Remove items from a list field (or clear a scalar). Like `add`.

## Usage

%% help: start %%
```text
Remove items from a list field (or clear a scalar). Like `add`

Usage: lorewright remove [OPTIONS] <ARGS>...

Arguments:
  <ARGS>...  

Options:
      --where <WHERE>  Every note this query matches (then leave out the note)
```
%% help: end %%

## Examples

```
lorewright remove "House Orien" members "Ammon Vey"
lorewright remove tags draft --where 'status == canon'
```

## Notes

See [[Fields]].
