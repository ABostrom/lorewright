---
components: [panel]
status: done
summary: Resolve notes changed in the same place on two computers
area: "[[Sharing and publishing]]"
plugin: "[[Publish plugin]]"
opens_with: '"to resolve" in the bottom bar, Resolve conflicts in Publish, or the Views menu'
dock: centre
on_web: "no"
commands:
  - "[[lorewright settle]]"
covers:
  - crates/plugins/publish/src/settle_panel.rs
  - crates/plugins/publish/src/settle.rs
  - crates/sync/src/clash.rs
---
# Resolve sync conflicts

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
- A note deleted on one side offers **Keep** and **Delete**. A picture or another file is kept
  whole, one or the other.
- **Resolve and sync** is ready once every spot has a choice. It brings everything in and pushes it.

## Change a resolution

Nothing in the vault changes until you press **Resolve and sync**, and conflicts can wait as long as
you like. Both versions are kept: open **Resolve conflicts** from the **Views** menu, click a note under
**Recently resolved**, choose something else, and press **Change the note**. What you wrote in it since
stays. That is a change like any other, so Ctrl Alt Z takes it back. The list keeps the last 30, on
this computer.
