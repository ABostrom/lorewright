---
components: [panel]
status: done
summary: "Notes as rows and their fields as columns, edited like a spreadsheet, in a tab or inside a note"
area: "[[Finding things]]"
plugin: "[[Tables]]"
opens_with: ☰, Panels, Table; or Open as tab on a table in a note
dock: centre
on_web: read-only
see_also:
  - "[[Table blocks]]"
  - "[[Views on every note of a kind]]"
covers:
  - crates/plugins/tables/src/**
  - crates/panel-view/src/cells.rs
verified_at: e04ee5d15e0ec90df5d0110b3bb160d594224f36
---
# Tables panel

Experimental: switch on [[Tables]] first.

## What it shows

One kind of note, or a [[Saved views|saved view]]: a row for each note, a column for each field. Pick
a kind at the top left. It starts with the fields most of those notes have filled in; **Columns** adds and
takes away others. A click on a heading sorts by it, and **Group** puts the notes under headings of
their own.

**Narrow** takes words, or a query such as `age > 30` ([[Queries]]), and **Save view** keeps
what is shown for the [[Content Browser]] and the command line too.

## Using it

Every cell is a field of a note, and what is typed is written there at once.

- **Type in a cell.** Choose it and type to write over it; Enter or a double click opens what is there.
  A link, a choice from a list and a yes or no offer what fits, and `+ Millford` makes the note a link
  needs.
- **A value a field can't have** stays in its box, with the reason under the table.
- **Many at once**: drag over cells and type, and every one gets it. **Fill**: drag the corner of what is
  chosen down or up.
- **Copy and paste** to and from a spreadsheet. If one cell doesn't fit, nothing is pasted and it says
  which.
- **A new note**: type its name in the last row. Paste a list of names there to make several.
- **The name** is a cell too: typing over it renames the note, and the links to it follow.

Whatever was done, **Undo** takes it all back in one step.

## Keys

| Keys | What |
|---|---|
| arrows, Tab, Shift Tab | go to another cell |
| Shift with arrows, Ctrl A | choose several |
| Enter, F2 | open the cell; Enter again writes it and goes down |
| Escape | leave it as it was |
| Delete | empty the cells chosen |
| Ctrl C, Ctrl V | copy and paste |
| Ctrl D | fill down from the top cell |
| Ctrl Z | undo the last change made here |

On a name, Enter opens the note.
