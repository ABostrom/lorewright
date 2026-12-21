---
components: [command]
status: done
summary: "Undo the newest change"
area: "[[The command line]]"
usage: "lorewright undo"
group: change
writes: "yes"
see_also:
  - "[[Undo and the journal]]"
---
# lorewright undo

Undo the newest change. Refuses if a file it touched has changed since.

## Usage

%% help: start %%
```text
Undo the newest change. Refuses if a file it touched has changed since

Usage: lorewright undo [OPTIONS]

Options:
      --forget       Drop the newest change from the undo list without writing anything (when its files were edited since, so undoing it would overwrite that)
```
%% help: end %%

## Examples

```
lorewright undo
lorewright undo --forget
```

## Notes

See [[Undo and the journal]].
