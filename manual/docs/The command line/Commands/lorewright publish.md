---
components: [command]
status: done
summary: "Commit the given files and push them to the remote"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright publish [-m <message>] [<files>...]"
group: share
writes: "yes"
in_app: "[[Publish and Pull]]"
see_also:
  - "[[Sync]]"
---
# lorewright publish

Commit the given files (paths from the vault's root) and push them to the remote. Without files, pushes what is already committed. Other changes stay uncommitted.

## Usage

%% help: start %%
`lorewright publish [-m <message>] [<files>...]`

| Argument | What |
|---|---|
| `<files>...` | files to commit, as paths from the vault's root |
| `-m` | the commit message (default "Edits in Lorewright") |

Without files, pushes what is already committed. Other changes stay uncommitted. Pulls first if the remote moved on.

*It runs git.*
%% help: end %%

## Examples

```
lorewright publish -m "Ashwick's history" "docs/Places/Ashwick.md"
```

## Notes

See [[Sync]].
