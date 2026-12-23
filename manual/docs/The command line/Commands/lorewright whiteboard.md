---
components: [command]
status: done
summary: "Work with one whiteboard"
area: "[[The command line]]"
plugin: "[[Whiteboard]]"
usage: "lorewright whiteboard <command>"
group: change
writes: "yes"
---
# lorewright whiteboard

Work with one whiteboard. A card is named by its id, its note, or how its text begins.

## Usage

%% help: start %%
`lorewright whiteboard <command>`

### whiteboard add

`lorewright whiteboard add <board> [--note <note>] [--text <words>] [--url <address>] [--area <name>] [--group <name>] [--colour <colour>] [--at <x,y>]`

Add a card: a note, text, a web page, or an empty group.

| Argument | What |
|---|---|
| `<board>` | The board's name |
| `--note <note>` | A card that shows this note |
| `--text <words>` | A card with these words, as Markdown |
| `--url <address>` | A card for a web page |
| `--area <name>` | A new group, called this |
| `--group <name>` | Put it in this group, which grows to hold it |
| `--colour <colour>` | red, orange, yellow, green, cyan, purple or one like #6fb36f |
| `--at <x,y>` | Where its top left corner goes, as x,y; without it, where there is room |

*It changes the vault.*

### whiteboard join

`lorewright whiteboard join <board> <from> <to> [--label <words>] [--colour <colour>]`

Add an arrow between two cards, or change its label.

| Argument | What |
|---|---|
| `<board>` | The board's name |
| `<from>` | The card it starts from |
| `<to>` | The card it points to |
| `--label <words>` | The label |
| `--colour <colour>` | red, orange, yellow, green, cyan, purple or one like #6fb36f |

*It changes the vault.*

### whiteboard new

`lorewright whiteboard new <name>`

Create an empty whiteboard.

| Argument | What |
|---|---|
| `<name>` | The name |

*It changes the vault.*

### whiteboard read

`lorewright whiteboard read <board>`

A whiteboard's groups, cards and arrows.

| Argument | What |
|---|---|
| `<board>` | The board's name |

### whiteboard remove

`lorewright whiteboard remove <board> <card>`

Remove a card and its arrows.

| Argument | What |
|---|---|
| `<board>` | The board's name |
| `<card>` | The card, the group or the arrow's id |

A note it shows stays in the vault, and so do the cards in a group

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins --on whiteboard
lorewright whiteboard new "The next chapter"
lorewright whiteboard add "The next chapter" --area "To settle"
lorewright whiteboard add "The next chapter" --note "Tobias Quill"
lorewright whiteboard add "The next chapter" --text "Who has the key?" --colour yellow --group "To settle"
lorewright whiteboard join "The next chapter" "Tobias Quill" "Who has the key?" --label "asks"
lorewright whiteboard read "The next chapter"
lorewright whiteboard remove "The next chapter" "Who has the key?"
```

## Notes

Global flags: [[Command line basics]].
