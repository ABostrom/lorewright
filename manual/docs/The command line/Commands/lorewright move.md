---
components: [command]
status: done
summary: "Move a note to another folder (under docs/)"
area: "[[The command line]]"
usage: "lorewright move <note> <folder> | lorewright move <folder> --where <query>"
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
`lorewright move <note> <folder> | lorewright move <folder> --where <query>`

| Argument | What |
|---|---|
| `<args>...` | `<note> <folder>`, or just `<folder>` with --where |
| `--where <query>` | Every note this query matches (then leave out the note) |

Links that name the old folder are mended

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright move "Ashwick Ford" Places/Greyfen
lorewright move Places/Greyfen --where 'settlement && province == [[Greyfen]]'
```

## Notes

See [[Rename and move notes]].
