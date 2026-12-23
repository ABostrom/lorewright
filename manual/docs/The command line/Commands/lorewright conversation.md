---
components: [command]
status: done
summary: "Work with one branching conversation"
area: "[[The command line]]"
plugin: "[[Conversations]]"
usage: "lorewright conversation <command>"
group: knowledge
writes: "yes"
---
# lorewright conversation

Work with one branching conversation.

## Usage

%% help: start %%
`lorewright conversation <command>`

### conversation learns

`lorewright conversation learns <note> [--who <who>]`

What each character learns and misses.

| Argument | What |
|---|---|
| `<note>` | The conversation's note |
| `--who <who>` | Only this one of them |

### conversation new

`lorewright conversation new <title> [--present <who>] [--listening <who>] [--location <place>] [--part <name>]`

Create a conversation note with its characters and an empty first part.

| Argument | What |
|---|---|
| `<title>` | The name |
| `--present <who>` | Somebody who is there; give it again for another |
| `--listening <who>` | Somebody who hears it without the others knowing; give it again for another |
| `--location <place>` | The location |
| `--part <name>` | The first part's name (default Opening) |

*It changes the vault.*

### conversation read

`lorewright conversation read <note> [--as <who>]`

Every part, with its lines, their listeners, what they reveal, and the choices.

| Argument | What |
|---|---|
| `<note>` | The conversation's note |
| `--as <who>` | Only what this one of them sees and hears |
%% help: end %%

## Examples

```
lorewright plugins --on conversations
lorewright conversation new "The Memorial Supper" --present "Tobias Quill" --listening "The travellers"
lorewright conversation read "The Memorial Supper"
lorewright conversation read "The Memorial Supper" --as "Tobias Quill"
lorewright conversation learns "The Memorial Supper" --json
```

## Notes

Part of the [[Conversations]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
