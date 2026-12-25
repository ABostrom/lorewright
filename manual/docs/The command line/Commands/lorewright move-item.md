---
components: [command]
status: done
summary: "Give an item to a person or a group, or put it in a place"
area: "[[The command line]]"
plugin: "[[Inventory]]"
usage: "lorewright move-item <item> [<to>] [--no-holder]"
group: change
writes: "yes"
---
# lorewright move-item

Give an item to a person or a group, or put it in a place.

## Usage

%% help: start %%
`lorewright move-item <item> [<to>] [--no-holder]`

| Argument | What |
|---|---|
| `<item>` | The item |
| `<to>` | Who gets it, or where it goes |
| `--no-holder` | Leave it with no holder |

Whoever had it is added to the item's earlier bearers, and a holder kept in `hidden_fields` stays hidden

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins --on inventory
lorewright move-item "Tide Bell" "Wren Marrin"
lorewright move-item "Tide Bell" --no-holder --dry-run
```

## Notes

Global flags: [[Command line basics]].
