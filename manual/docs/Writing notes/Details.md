---
components: [panel]
status: done
summary: The open note's traits and fields as a form, its problems, and what links to it
area: "[[Writing notes]]"
opens_with: on the right by default; the button at the right end of its tab bar hides and shows that side
dock: right
on_web: read-only
commands:
  - "[[lorewright context]]"
  - "[[lorewright set]]"
  - "[[lorewright retype]]"
  - "[[lorewright mentions]]"
covers:
  - crates/plugins/details/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Details

## What it shows

From the top:

1. **Traits**: what the note is. **+ trait** adds one (its fields arrive empty, ready to fill); the ×
   on a trait drops it.
2. **Fields**: a form, one row per field. What the note has comes first, in its order, then its
   traits' fields that are still empty. Each row gets the control its type calls for
   ([[Field types]]):

   | Type | Control |
   |---|---|
   | enum | a dropdown of its values |
   | link | a note picker, showing notes of the kinds the field takes |
   | list of links | chips, each clickable, and **+** to add one |
   | list | chips of words, and a box to add one (Enter adds) |
   | number, date, text | a box; it saves when you leave it or press Enter |

   A field no trait defines is still shown, edited by what it holds. A link to a note not yet
   written is in italics: click it to create the note, as the kind of note the field takes.
3. **Problems**: what the checker reports on this note ([[The checker]]). The button under one shows
   how it can be mended, in the [[Problems]] panel.
4. **Linked from**: every note that links here, through a field or in its text.
5. **Unlinked mentions**: notes that name this one (or an alias) in plain text without a link.
   **Link it** turns one into a link ([[Link unlinked mentions]]).

## Using it

Every edit here is a change like any other: checked, written with its two-way partners
([[Two-way links]]) and undoable with **Ctrl Alt Z**. If a change would add a checker error it is
refused, and the panel says why.
