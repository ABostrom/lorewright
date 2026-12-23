---
components: [command]
status: done
summary: "Choose what to keep where a file changed both here and on the remote"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright settle [<file>=<picks>...] [--mine | --theirs]"
group: share
writes: "yes"
in_app: "[[Settle clashes]]"
see_also:
  - "[[Settle clashes]]"
  - "[[Work on two computers]]"
---
# lorewright settle

Choose what to keep where a file changed both here and on the remote.

## Usage

%% help: start %%
`lorewright settle [<file>=<picks>...] [--mine | --theirs]`

| Argument | What |
|---|---|
| `<file>=<picks>` | a note's name or a file's path, and `mine`, `theirs` or `both` for each spot in order, with commas between; one pick is for every spot |
| `--mine` | keep this side's version of everything not named |
| `--theirs` | take the other side's version of everything not named |

Without arguments, lists what clashes, with both versions of each spot. Nothing changes until every spot has a pick; then all is merged in one commit and pushed. Changes that don't clash are in either way. A safety ref is left first, and both versions stay in git's history.

*It runs git.*
%% help: end %%

## Examples

```
lorewright settle
lorewright settle Harrowmouth=theirs,both
lorewright settle Greyfen=mine --theirs
```

## Notes

See [[Settle clashes]], [[Work on two computers]].
