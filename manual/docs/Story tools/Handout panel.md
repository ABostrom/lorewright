---
components: [panel]
status: done
summary: See a handout as the players will, export it, or make one from any note
area: "[[Story tools]]"
plugin: "[[Handout plugin]]"
opens_with: ☰, Panels, Handout
dock: right
on_web: "yes"
commands:
  - "[[lorewright handout]]"
  - "[[lorewright handouts]]"
covers:
  - crates/plugins/handout/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Handout panel

## What it shows

On a handout note: a sketch of the page, the prop (what's the GM's), the report, the style picker
and title switch, and **Export PDF**, **Export image** and **Open in browser** (the exact page, to
print from).

## Using it

- On any other note: **Make a handout for <campaign>** makes a handout note whose For the players
  callout holds what the website shows of that note, with `reveals:` set, for you to trim. One
  change, so Undo takes it back.
- On a note that links to handouts (a session plan): **Export them all as PDFs**, each in its own
  style.
- An export runs in the background: **Stop** ends it. PDFs and images need [[Print]] switched on.

A site built for yourself gives handout notes a **Print handout** button.
