---
components: [command]
status: done
summary: "What a holder believes, with their groups' common beliefs"
area: "[[The command line]]"
plugin: "[[Knowledge]]"
usage: "lorewright believes <holder> [--false]"
group: knowledge
writes: "no"
in_app: "[[Claims panel]]"
see_also:
  - "[[Claims and truth]]"
---
# lorewright believes

What a holder believes, with their groups' common beliefs.

## Usage

%% help: start %%
`lorewright believes <holder> [--false]`

| Argument | What |
|---|---|
| `<holder>` | a person or group |
| `--false` | only beliefs that are false |

Includes what their faction, race or culture teaches them.
%% help: end %%

## Examples

```
lorewright believes "Imperial scholars"
lorewright believes "Imperial scholars" --false
```

## Notes

See [[Claims and truth]].
