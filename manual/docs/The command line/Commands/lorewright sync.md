---
components: [command]
status: done
summary: "One sync round: move stale git locks aside, bring in what changed elsewhere (leaving a safety ref), commit the given files, and push if the checker finds no errors"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright sync [FILES]..."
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
```text
One sync round: move stale git locks aside, bring in what changed elsewhere (leaving a safety ref), commit the given files, and push if the checker finds no errors. Never forces

Usage: lorewright sync [OPTIONS] [FILES]...

Arguments:
  [FILES]...  Files to commit (paths from the vault's root). Nothing else is committed

Options:
  -m, --message <MESSAGE>  [default: ""]
      --no-push            Only bring changes in; don't push
      --refs               List the safety refs left before changes came in, instead of syncing
```
%% help: end %%

## Examples

```
lorewright sync -m "Evening's writing"
lorewright sync --no-push
lorewright sync --refs
```

## Notes

See [[Sync]], [[Sync settings]].
