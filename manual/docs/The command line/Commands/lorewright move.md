---
components: [command]
status: done
summary: "Move a note to another folder (under docs/)"
area: "[[The command line]]"
usage: "lorewright move <ARGS>..."
group: change
writes: "yes"
in_app: "[[Outliner]]"
see_also:
  - "[[Rename and move notes]]"
---
# lorewright move

Move a note to another folder (under docs/). Links are by name, so none change.

## Usage

%% help: start %%
```text
Move a note to another folder (under docs/). Links are by name, so none change

Usage: lorewright move [OPTIONS] <ARGS>...

Arguments:
  <ARGS>...  `<note> <folder>`, or just `<folder>` with --where

Options:
      --where <WHERE>
```
%% help: end %%

## Examples

```
lorewright move "Ashwick Ford" Places/Vasir
lorewright move Places/Vasir --where 'settlement && province == [[Vasir]]'
```

## Notes

See [[Rename and move notes]].
