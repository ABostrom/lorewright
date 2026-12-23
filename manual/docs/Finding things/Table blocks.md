---
components: [concept]
status: done
summary: "A table block: a live table of notes inside a note, edited where it stands"
area: "[[Finding things]]"
see_also:
  - "[[Tables panel]]"
  - "[[Board blocks]]"
  - "[[Views on every note of a kind]]"
  - "[[Dataview queries]]"
covers:
  - crates/note-block/**
  - crates/plugins/tables/src/markdown.rs
verified_at: e04ee5d15e0ec90df5d0110b3bb160d594224f36
---
# Table blocks

## In short

A `table` block in a note is the [[Tables panel]] in that place: live, and edited there. The rows are
notes, and typing in one writes to that note. It needs [[Tables]] switched on.

## Details

One `key: value` to a line:

| Key | What it says |
|---|---|
| `from` | the kinds of note to show. This one is enough |
| `where` | a query they must match too ([[Queries]]) |
| `via` | a field that links to the note the table is in: `via: house` in a house's note finds its members. Several fields, with commas between: any of them |
| `sort` | a field, and `down` for the largest or latest first |
| `group` | a field to put them in groups by |
| `columns` | the fields to show, with commas between. Without it, the ones most often filled in |
| `limit` | the most rows shown on the website and in exports |
| `title` | what is written over it |

Changing the columns, the order or the groups in the table changes the block to match. A new row gets
what the table asks for: one made in a house's table is a member of that house.

The copy button in the panel's bar gives the block for what it shows.

The website, exports and handouts have it as a plain table of what that audience may read, so a table on a
public page never lists a hidden note ([[Hiding from the public]]).

[[Dataview queries]] stay as they are. Use one for a list to read or a sum, and a table block for
something to edit.

## Examples

````
```table
from: character
where: status != dead
sort: age down
columns: job, home, age
```
````

In the note of a house:

````
```table
title: Members
from: character
via: house
```
````
