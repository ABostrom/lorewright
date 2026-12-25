---
components: [command]
status: done
summary: "What people say of the items: true, out of date, mistaken, a lie, or unsettled where nothing says"
area: "[[The command line]]"
plugin: "[[Inventory]]"
usage: "lorewright rumours [<note>]"
group: find
writes: "no"
---
# lorewright rumours

What people say of the items: true, out of date, mistaken, a lie, or unsettled where nothing says.

## Usage

%% help: start %%
`lorewright rumours [<note>]`

| Argument | What |
|---|---|
| `<note>` | Only those about this item, or told by this person or group |

Worked out by comparing each rumour with the item's own note as it is now
%% help: end %%

## Examples

```
lorewright plugins --on inventory
lorewright rumours
lorewright rumours "Tide Bell"
lorewright rumours "Wren Marrin" --json
```

## Notes

Global flags: [[Command line basics]].
