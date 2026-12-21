---
components: [command]
status: done
summary: "Commit the given files (paths from the vault's root) and push them to the remote"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright publish [FILES]..."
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
```text
Commit the given files (paths from the vault's root) and push them to the remote. Without files, pushes what is already committed. Other changes stay uncommitted

Usage: lorewright publish [OPTIONS] [FILES]...

Arguments:
  [FILES]...  

Options:
  -m, --message <MESSAGE>  [default: "Edits in Lorewright"]
```
%% help: end %%

## Examples

```
lorewright publish -m "Ashwick's history" "docs/Places/Ashwick.md"
```

## Notes

See [[Sync]].
