---
components: [command]
status: done
summary: "The world as one person knows it: what they are wrong about, tell to mislead, know, doubt and haven't heard"
area: "[[The command line]]"
plugin: "[[Who knows what]]"
usage: "lorewright knows <who>"
group: knowledge
writes: "no"
---
# lorewright knows

The world as one person knows it: what they are wrong about, tell to mislead, know, doubt and haven't heard.

## Usage

%% help: start %%
`lorewright knows <who>`

| Argument | What |
|---|---|
| `<who>` | A person or a group |

What isn't a claim is taken as known
%% help: end %%

## Examples

```
lorewright plugins --on beliefs
lorewright knows "Wren Marrin"
lorewright knows "Salt Company" --json
```

## Notes

Part of the [[Who knows what]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
