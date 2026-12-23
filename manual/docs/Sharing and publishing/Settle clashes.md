---
components: [panel]
status: done
summary: Choose what to keep when a note changed on two computers
area: "[[Sharing and publishing]]"
plugin: "[[Publish plugin]]"
opens_with: '"to settle" in the bottom bar, Choose what to keep in Publish, or the Views menu'
dock: centre
on_web: "no"
commands:
  - "[[lorewright settle]]"
covers:
  - crates/plugins/publish/src/settle_panel.rs
  - crates/plugins/publish/src/settle.rs
  - crates/sync/src/clash.rs
---
# Settle clashes

## What it shows

Each note that changed both here and elsewhere, in the same place. Most changes never get here: two
people can write in one note, and [[Sync]] puts their changes together. Only the spots where both
changed the same words or the same field are left for you, with **Mine** and **Theirs** side by side
and the words that differ marked.

## Using it

- For each spot, choose **Mine**, **Theirs** or **Both**. Both keeps the two paragraphs, one after
  the other, or every name in a list. A field that holds one thing has no Both. Clicking a version
  chooses it too.
- **Mine everywhere** and **Theirs everywhere** choose for the whole note.
- **How the note will read** shows the note with your choices in it.
- A note deleted on one side offers **Keep it** and **Delete it**. A picture or another file is kept
  whole, one or the other.
- **Settle and sync** is ready once every spot has a choice. It brings everything in and pushes it.

## Changing your mind

Nothing in the vault changes until you press **Settle and sync**, and clashes can wait as long as
you like. Both versions are kept: open Settle clashes from the **Views** menu, click a note under
**Settled lately**, choose something else, and press **Change the note**. What you wrote in it since
stays. That is a change like any other, so Ctrl Alt Z takes it back. The list keeps the last 30, on
this computer.
