---
components: [panel]
status: done
summary: Every note as tiles or a table, narrowed by clicks or a query, saved as views
area: "[[Finding things]]"
opens_with: the bottom dock; click its tab, or the button beside it
dock: bottom
on_web: "yes"
commands:
  - "[[lorewright query]]"
  - "[[lorewright views]]"
covers:
  - crates/app/src/browser.rs
  - crates/app/src/browser/**
  - crates/core/src/browse.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Content Browser

## What it shows

- **Left**: TRAITS (with counts), SAVED VIEWS and TAGS. Click a trait to show only those notes;
  traits combine.
- **Top**: the QUERY bar, a sentence that reads the current narrowing back in words ("deceased
  characters of House Orien"), and chips for the fields worth narrowing by.
- **Middle**: the results, as **Grid** (picture tiles: each note's first picture, else its place
  map) or **Table** (a column per field, each with its own filter box, sortable by clicking the
  heading).
- **Right**: the selected note's picture, opening lines and fields, and **More like this**: notes
  that share its traits and values.

## Using it

- **Narrow by clicking**: a trait, a tag, a chip's value, a column's filter (a range for numbers). Every click updates the query bar.
- **Narrow by typing**: write a query in the bar ([[Queries]]); the clicks and chips follow what you
  type. A query that doesn't parse keeps the last results and marks the bar.
- **Save view** keeps the current narrowing under a name ([[Saved views]]). A saved view's menu has
  Update, Rename, Clone and Delete.
- **Pick several**: Ctrl click, Shift click, Ctrl A. Right-click acts on all of them, as one undoable
  change: Open, Open in new tab, Copy link, Show on timeline, Rename…, Move to folder…, Set a
  field…, Add a trait…, Delete… (which warns if anything still links to them).
- **Show on timeline** (under **Show in**) draws only these notes on the [[Timeline]]; **Show in graph** narrows the
  [[Graph panel]] to them.

How each trait's columns, chips, default order and sentence read can be tuned per vault
([[Browse settings]]).
