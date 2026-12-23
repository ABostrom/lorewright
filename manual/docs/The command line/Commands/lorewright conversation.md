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

What everybody has learned by the end, and what they missed.

| Argument | What |
|---|---|
| `<note>` | The conversation's note |
| `--who <who>` | Only this one of them |

### conversation new

`lorewright conversation new <title> [--present <who>] [--listening <who>] [--location <place>] [--part <name>]`

Start a conversation: a note with who is there, and an empty first part.

| Argument | What |
|---|---|
| `<title>` | What to call it |
| `--present <who>` | Somebody who is there; give it again for another |
| `--listening <who>` | Somebody who hears it without the others knowing; give it again for another |
| `--location <place>` | Where it takes place |
| `--part <name>` | What the first part is called (default Opening) |

*It changes the vault.*

### conversation read

`lorewright conversation read <note> [--as <who>]`

Every part: its lines, who hears each, what they give away, and the ways on.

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
