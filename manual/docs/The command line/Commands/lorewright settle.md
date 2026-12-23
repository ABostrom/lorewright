---
components: [command]
status: done
summary: "Resolve files that changed both here and on the remote"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright settle [<file>=<picks>...] [--mine | --theirs]"
group: share
writes: "yes"
in_app: "[[Resolve sync conflicts]]"
see_also:
  - "[[Resolve sync conflicts]]"
  - "[[Sync between computers]]"
---
# lorewright settle

Choose what to keep where a file changed both here and on the remote.

## Usage

%% help: start %%
`lorewright settle [<file>=<picks>...] [--mine | --theirs]`

| Argument | What |
|---|---|
| `<file>=<picks>` | a note's name or a file's path, and `mine`, `theirs` or `both` for each spot in order, with commas between; one pick is for every spot. A field that holds one value can't be `both` |
| `--mine` | keep this side's version of everything not named |
| `--theirs` | take the other side's version of everything not named |

Without arguments, asks the remote what is new and lists the conflicts, with both versions of each spot. List them first: picks are for the conflicts as last listed or synced. Nothing changes until every spot has a pick; then all is merged in one commit and pushed. Other changes are merged either way. A safety ref is left first, and both versions stay in git's history. Exits 1 if it couldn't be pushed.

*It runs git.*
%% help: end %%

## Examples

```
lorewright settle
lorewright settle Harrowmouth=theirs,both
lorewright settle Greyfen=mine --theirs
```

## Notes

See [[Resolve sync conflicts]], [[Sync between computers]].
