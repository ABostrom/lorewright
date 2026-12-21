---
components: [command]
status: done
summary: "What has changed in the vault's git repository, and how far it is from the remote"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright status"
group: share
writes: "no"
in_app: "[[Publish and Pull]]"
see_also:
  - "[[Sync]]"
---
# lorewright status

What has changed in the vault's git repository, and how far it is from the remote.

## Usage

%% help: start %%
```text
What has changed in the vault's git repository, and how far it is from the remote

Usage: lorewright status [OPTIONS]

Options:
```
%% help: end %%

## Examples

```
lorewright status
lorewright status --json
```

## Notes

See [[Sync]].
