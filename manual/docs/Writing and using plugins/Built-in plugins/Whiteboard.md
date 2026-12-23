---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: whiteboard
crate: crates/plugins/whiteboard
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright whiteboard]]"
  - "[[lorewright whiteboards]]"
rules: []
files: []
build_steps: []
traits: []
summary: A free canvas for notes, cards and arrows, kept as .canvas files that other apps open too
covers:
  - crates/plugins/whiteboard/**
verified_at: ba1b71023786a0a86e655228585dec8081bf27e9
---
# Whiteboard

## What it does

Gives you a free canvas to think on. Put notes, words, pictures and web pages where you like, draw arrows
between them and say what each arrow means. It is experimental: still being tried out.

A board is a `.canvas` file, the open JSON Canvas format. A board made in another app that uses it
opens here, and the other way round, and anything Lorewright doesn't know in a file stays as it was.

## The board

**Views**, then **Whiteboard**.

- **Cards.** Double-click bare canvas for a card, and type. **Note** puts a note on the board, and so does
  dragging one from the Outliner or any other list. A note's card shows its name, type and opening words, as
  they are in the note now.
- **Moving.** Drag a card to move it, and its corner to change its size. Drag bare canvas to move about, and
  turn the wheel to zoom.
- **Arrows.** Click a card, then drag one of its four dots to another card, and type what the arrow says. Let
  go over nothing and it leads to a new card.
- **Groups.** **Group** makes a frame with a name. Drag it by its name or its edge, and what is in it goes along.
- **Choosing several.** Shift-click adds a card. The button with the dashed square makes a drag draw a box
  round them. **Group** then puts a frame round what is chosen.
- **Opening.** Double-click a note's card to open the note, or Ctrl-click it for a new tab.

Beside the board is what you clicked: its words, its colour and its arrows. **Linked, and on this board** lists
the cards whose notes are linked with this one but have no arrow yet, and **Draw the arrow** adds it.
**Make it a note** turns a card of words into a note, named by its first line.

Ctrl+Z takes back each change. Delete takes a card off the board, and never deletes the note.

When a note is renamed or moved, its cards follow. If its file is gone, the card says so, and
[[The checker]] lists it.

A note can have a board in it too, live ([[Whiteboard blocks]]).

## On the command line

[[lorewright whiteboards]] lists the boards, or with `--with <note>` those a note is on.
[[lorewright whiteboard]] has `read` (its groups, cards and arrows as text), `new`, `add`, `join` (an arrow)
and `remove`. A board that is open in the app shows each change as it is made.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on whiteboard
lorewright whiteboard new "The next chapter"
lorewright whiteboard add "The next chapter" --text "Who opened the gate?" --colour red
```

Switched off again, the boards are still there as files. Cards then no longer follow a note you rename.

New boards go where most of your boards are, or in `Boards`. The setting **Folder for new boards** names
another folder. A board is never put on a website, even when a published note links to it or has it in a
block.
