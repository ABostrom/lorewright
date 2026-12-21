---
components: [command]
status: done
summary: "Rename or move a folder (under docs/) with every note in it"
area: "[[The command line]]"
usage: "lorewright move-folder <from> <to>"
group: change
writes: "yes"
in_app: "[[Outliner]]"
see_also:
  - "[[Rename and move notes]]"
---
# lorewright move-folder

Rename or move a folder (under docs/) with every note in it. `move-folder Places World/Places`.

## Usage

%% help: start %%
`lorewright move-folder <from> <to>`

| Argument | What |
|---|---|
| `<from>` | The folder under docs/ |
| `<to>` | Its new path under docs/ |

`move-folder Places World/Places`

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright move-folder Places World/Places
```

## Notes

See [[Rename and move notes]].
