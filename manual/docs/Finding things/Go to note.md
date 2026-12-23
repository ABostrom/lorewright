---
components: [panel]
status: done
summary: Jump to any note by name or alias, or create it
area: "[[Finding things]]"
opens_with: Ctrl K or Ctrl P
dock: window
on_web: "yes"
covers:
  - crates/app/src/switcher.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Go to note

## What it shows

Notes whose name or alias matches what you type, best first, each with its traits. Punctuation and
apostrophes are ignored, so `wardens rest` finds Warden's Rest.

## Using it

- **Enter** opens the note.
- **Filter by trait**: `settlement: ash` looks among settlements only.
- **Create**: when nothing has the name you typed, it offers to make it. `settlement: Ashwick`
  makes a settlement.
- The website has the same box (Ctrl K).

## Keys

| Keys | Does |
|---|---|
| Ctrl K, Ctrl P | open it |
| Up / Down, Enter | choose, open |
| Esc | close |
