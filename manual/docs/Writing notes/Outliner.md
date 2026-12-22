---
components: [panel]
status: done
summary: The vault's folders and notes, on the left
area: "[[Writing notes]]"
opens_with: on the left by default; the button at the left end of its tab bar hides and shows that side
dock: left
on_web: no
commands:
  - "[[lorewright move]]"
  - "[[lorewright move-folder]]"
  - "[[lorewright rename]]"
covers:
  - crates/plugins/outliner/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Outliner

## What it shows

Every folder and note under the vault's notes folder. The open note is revealed and highlighted;
folders you opened stay open.

## Using it

- **Filter**: type in the box at the top to narrow to matching names.
- **Open**: click, or move with the arrow keys and press **Enter**. Right-click, **Open in new tab**.
- **Move**: drag a note or a folder onto another folder. Links don't change (they go by name), and
  the move is undoable.
- **Right-click a note**: Open, Open in new tab, Rename…, Move to folder…, Copy link, Delete….
- **Right-click a folder**: New note here…, Rename folder….
- **Saved views** from the [[Content Browser]] are listed under SAVED VIEWS: click one to run it.
- A folder emptied by a move is removed.

## Keys

| Keys | Does |
|---|---|
| Up / Down | move the selection |
| Enter | open the selected note |
| F6 | move to the next panel |
