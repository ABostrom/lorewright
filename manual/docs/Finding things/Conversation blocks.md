---
components: [concept]
status: done
summary: "A conversation block: a branching conversation shown live inside another note"
area: "[[Finding things]]"
see_also:
  - "[[Board blocks]]"
  - "[[System map blocks]]"
covers:
  - crates/note-block/**
  - crates/plugins/conversations/src/block.rs
verified_at: 3ef7d224de47fbeadfb12c9c45dd79045c748d98
---
# Conversation blocks

## In short

A `conversation` block in a note is the board of the [[Conversations]] plugin in that place: live, and edited
there. It needs [[Conversations]] switched on.

## Details

One `key: value` to a line:

| Key | What it says |
|---|---|
| `note` | which conversation. It can be left out in the conversation's own note |
| `as` | whose ears it is heard with. Without it, everybody's |
| `show` | `script` for the words from top to bottom. Without it, the board |
| `title` | what is written over it |

Click a line to see who hears it, under the board. Double-click it to edit it. **Open as tab** shows the
conversation in its own panel.

The website, exports and handouts have the board as a picture, or the script as text. A public website never says
more than the conversation's own page there does:

- A conversation that is kept off it shows nothing at all. New ones are ([[Hiding from the public]]).
- In one you publish, what a line gives away, lines somebody overhears, and whoever listens in secret are left
  out. So is a block that asks for it `as` one of those listeners.

## Examples

In the note of the place where it happens:

````
```conversation
note: The Memorial Supper
```
````

What one person takes away from it:

````
```conversation
note: The Memorial Supper
as: Wren
show: script
```
````
