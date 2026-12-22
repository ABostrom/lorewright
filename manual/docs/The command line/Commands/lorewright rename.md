---
components: [command]
status: done
summary: "Rename a note and fix every link to it"
area: "[[The command line]]"
usage: "lorewright rename <note> <new-name> [--alias]"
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
`lorewright rename <note> <new-name> [--alias]`

| Argument | What |
|---|---|
| `<note>` | The note to rename |
| `<new-name>` | Its new name (also the file's name) |
| `--alias` | Keep the old name as an alias |

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright rename Ashwick "Ashwick Ford"
lorewright rename Millford "Old Millford" --alias
```

## Notes

See [[Rename and move notes]].
