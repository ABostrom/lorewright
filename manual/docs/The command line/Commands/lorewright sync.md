---
components: [command]
status: done
summary: "One sync round: move stale git locks aside, bring in what changed elsewhere (leaving a safety ref), commit the given files, and push if the checker finds no errors"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright sync [<files>...] [--message <text>] [--no-push] [--refs]"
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
`lorewright sync [<files>...] [--message <text>] [--no-push] [--refs]`

| Argument | What |
|---|---|
| `--message <text>` | The commit message (default: one naming the files) |
| `--no-push` | Only bring changes in; don't push |
| `--refs` | List the safety refs left before changes came in, instead of syncing |
| `<files>...` | Files to commit (paths from the vault's root). Nothing else is committed |

Never forces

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
