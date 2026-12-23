---
components: [concept]
status: done
summary: "A board block: a live board of tasks inside a note, with cards to drag there"
area: "[[Finding things]]"
see_also:
  - "[[Table blocks]]"
  - "[[Views on every note of a kind]]"
covers:
  - crates/note-block/**
  - crates/plugins/tasks/src/block.rs
verified_at: 724a1caaa568d9061d0eb26910ce725737efb4ae
---
# Board blocks

## In short

A `board` block in a note is the board of the [[Task board]] in that place: live, with cards to drag, open
and add there. It needs the [[Task board]] switched on.

## Details

One `key: value` to a line, and all of them can be left out:

| Key | What it says |
|---|---|
| `via` | a field that links to the note the board is in: `via: about` in the note of a place shows the tasks about that place |
| `where` | a query the tasks must match too ([[Queries]]) |
| `columns` | the columns to show, with commas between. Without it, all of them |
| `sort` | a field, and `down` for the largest or latest first. Without it, the order the cards were dragged into |
| `limit` | the most cards shown on the website and in exports |
| `title` | what is written over it |

A new card gets what the board asks for: one added on the board of a place is about that place. **Open as
tab** shows the same tasks in the Tasks panel, in every column, and the copy button in that panel's bar gives the block for
what it shows. The last column shows the five finished last.

The website, exports and handouts have it as a list under each column's name, with only the tasks that
audience may read. New tasks are kept off a public website ([[Hiding from the public]]), so a board on a
public page is usually empty, and then nothing is shown.

A kind of note can carry a board as well ([[Views on every note of a kind]]).

## Examples

In the note of a place:

````
```board
title: Still to do
via: about
```
````

What one person has in hand:

````
```board
where: owner == Mira
columns: To do, Doing
sort: due
```
````
