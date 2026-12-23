---
components: [command]
status: done
summary: "Fetch and merge changes from the remote"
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

Changes to the same note are merged. Where both sides changed the same words, nothing is merged until the conflict is resolved with `lorewright settle`.

*It runs git.*
%% help: end %%

## Examples

```
lorewright pull
```

## Notes

See [[Sync]].
