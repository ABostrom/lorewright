---
components: [command]
status: done
summary: "Bring in what changed on the remote (fast-forward, or merge)"
area: "[[The command line]]"
plugin: "[[Publish plugin]]"
usage: "lorewright pull"
group: share
writes: "yes"
in_app: "[[Publish and Pull]]"
see_also:
  - "[[Sync]]"
---
# lorewright pull

Bring in what changed on the remote (fast-forward, or merge).

## Usage

%% help: start %%
`lorewright pull`

A merge that can't go cleanly is aborted, leaving nothing changed.

*It runs git.*
%% help: end %%

## Examples

```
lorewright pull
```

## Notes

See [[Sync]].
