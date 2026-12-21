---
components: [command]
status: done
summary: "Rename a note and fix every link to it"
area: "[[The command line]]"
usage: "lorewright rename <NOTE> <NEW_NAME>"
group: change
writes: "yes"
in_app: "[[Outliner]]"
see_also:
  - "[[Rename and move notes]]"
---
# lorewright rename

Rename a note and fix every link to it.

## Usage

%% help: start %%
```text
Rename a note and fix every link to it

Usage: lorewright rename [OPTIONS] <NOTE> <NEW_NAME>

Arguments:
  <NOTE>      
  <NEW_NAME>  

Options:
      --alias        Keep the old name as an alias
```
%% help: end %%

## Examples

```
lorewright rename Ashwick "Ashwick Ford"
lorewright rename Ashwick "Ashwick Ford" --alias
```

## Notes

See [[Rename and move notes]].
