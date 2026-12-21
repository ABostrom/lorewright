---
components: [command]
status: done
summary: "Add items to a list field"
area: "[[The command line]]"
usage: "lorewright add <ARGS>..."
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Fields]]"
---
# lorewright add

Add items to a list field. `add <note> <field> <items...>` or with --where.

## Usage

%% help: start %%
```text
Add items to a list field. `add <note> <field> <items...>` or with --where

Usage: lorewright add [OPTIONS] <ARGS>...

Arguments:
  <ARGS>...  

Options:
      --where <WHERE>  Every note this query matches (then leave out the note)
```
%% help: end %%

## Examples

```
lorewright add "House Orien" members "Ammon Vey"
lorewright add tags reviewed --where 'waterway && continent == [[Pyrosia]]'
```

## Notes

See [[Fields]].
