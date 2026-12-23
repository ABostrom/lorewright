---
components: [concept]
status: done
summary: "A whiteboard block: a board shown live inside a note"
area: "[[Finding things]]"
see_also:
  - "[[Board blocks]]"
  - "[[Conversation blocks]]"
  - "[[System map blocks]]"
covers:
  - crates/note-block/**
  - crates/plugins/whiteboard/src/block.rs
verified_at: 3ef7d224de47fbeadfb12c9c45dd79045c748d98
---
# Whiteboard blocks

## In short

A `whiteboard` block in a note is one of your boards in that place: all of it at once, live, and changed there. It
needs [[Whiteboard]] switched on.

## Details

One `key: value` to a line:

| Key | What it says |
|---|---|
| `board` | which board, by its name. Where two boards have one name, its path: `Boards/The next chapter` |
| `title` | what is written over it. Without it, the board's name |

Cards are moved, joined and written on as in the Whiteboard panel, and what you click is told of under the board.
**Card** adds one. **Open as tab** shows the board in its own panel, which is the place for a big one: a note has
it no wider than its text.

What you export for yourself has the board as a picture, in which notes are links and a picture on the board is
its name. A website, a public export and a handout show nothing in its place, even in a note you publish, since a
board is where you think aloud.

## Examples

In the note of the session it is for:

````
```whiteboard
board: The next chapter
```
````
