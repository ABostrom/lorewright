---
components: [panel]
status: done
summary: More than one note open at once
area: "[[Writing notes]]"
opens_with: Ctrl T, Ctrl click a link, or Open in new tab
dock: centre
on_web: no
covers:
  - crates/app/src/editor.rs
  - crates/app/src/editor/files.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Note tabs

## What it shows

Each tab is a [[Note editor]] of its own. Tabs can be dragged beside each other to read two notes
side by side.

## Using it

- **Ctrl T** opens the current note in a new tab; **Ctrl click** a link or choose **Open in new tab**
  in the [[Outliner]] to open another note in one.
- The tab you used last is the one the Outliner, links and Back act on.
- A tab hidden behind another panel that gets a new note shows a dot until you look at it.
- Tabs are kept in the saved layout, by note, so they come back after a restart.

## Keys

| Keys | Does |
|---|---|
| Ctrl T | open this note in a new tab |
| Ctrl W | close this tab |
