---
components: [command]
status: done
summary: "The items and goods each person, group and place has"
area: "[[The command line]]"
plugin: "[[Inventory]]"
usage: "lorewright inventory [<who>] [--rarity <rarity>]"
group: find
writes: "no"
---
# lorewright inventory

The items and goods each person, group and place has.

## Usage

%% help: start %%
`lorewright inventory [<who>] [--rarity <rarity>]`

| Argument | What |
|---|---|
| `<who>` | Only this person, group or place |
| `--rarity <rarity>` | Only items of this rarity |

Without a name: all of them, and the items with no holder
%% help: end %%

## Examples

```
lorewright inventory
lorewright inventory "Old Harbour" --json
lorewright inventory --rarity legendary
```

## Notes

Global flags: [[Command line basics]].
