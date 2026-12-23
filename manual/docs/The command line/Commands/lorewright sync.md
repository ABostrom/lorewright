---
components: [command]
status: done
summary: "Pull, commit and push"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright sync [-m <message>] [--no-push] [--refs] [<files>...]"
group: share
writes: "yes"
in_app: "[[Publish and Pull]]"
see_also:
  - "[[Sync]]"
  - "[[Sync settings]]"
---
# lorewright sync

One sync round: move stale git locks aside, bring in what changed elsewhere (leaving a safety ref), commit the given files, and push if the checker finds no errors. Never forces.

## Usage

%% help: start %%
`lorewright sync [-m <message>] [--no-push] [--refs] [<files>...]`

| Argument | What |
|---|---|
| `<files>...` | files to commit (paths from the vault's root); nothing else is committed |
| `-m` | the commit message (default: one naming the files) |
| `--no-push` | only bring changes in; don't push |
| `--refs` | list the safety refs left before changes came in, instead of syncing |

Moves stale git locks aside, fetches, pulls if behind (leaving a safety ref under refs/lorewright/before-sync/), commits the files named, and pushes if the checker finds no errors. Never forces. Exits 1 if something couldn't be pulled, committed or pushed; being offline isn't that.

*It runs git.*
%% help: end %%

## Examples

```
lorewright sync -m "Evening's writing"
lorewright sync --no-push
lorewright sync --refs
```

## Notes

See [[Sync]], [[Sync settings]].
