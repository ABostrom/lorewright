---
components: [panel]
status: done
summary: The note in the middle of the window, in Preview, Split or Markdown
area: "[[Writing notes]]"
opens_with: click a note anywhere; Ctrl E cycles the modes
dock: centre
on_web: read-only
commands:
  - "[[lorewright get]]"
  - "[[lorewright write]]"
covers:
  - crates/app/src/editor.rs
  - crates/app/src/complete.rs
  - crates/app/src/wikilinks.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Note editor

## What it shows

The open note, in one of three modes (**Ctrl E** cycles them):

- **Preview**: the note as it reads, links clickable, pictures in place, callouts drawn (a callout type a plugin gives meaning to, like `[!truth]`, in that plugin's colour).
- **Split**: Markdown on the left, preview on the right.
- **Markdown**: the file's text, highlighted.

## Using it

- **Saving** happens a moment after you stop typing. **Ctrl S** saves at once. A save is checked
  like any other change, and lands in the journal ([[Undo and the journal]]).
- **Completion**: typing `[[` offers note names with their traits; `[[Note#` offers its headings. In
  the frontmatter, a new line offers the fields the note's traits define, an enum field offers its
  values, and a link field lists notes of the kinds it takes first.
- **Links**: click to follow, **Ctrl click** to open in a new tab ([[Note tabs]]), hover for a
  preview ([[Hover previews]]). An unwritten link (italic) creates its note when clicked.
- **Headings**: **Ctrl Shift O** jumps to one.
- **Selection to note**: select text and press **Ctrl Shift N** ([[Turn selected text into a note]]).
- **Right-click** on selected text lists what the switched-on plugins offer for it first (the
  experimental Claim tools plugin's "Make it a false claim", "Make it a secret truth", "Make it an open
  question"), then Cut, Copy and Paste. Each runs as one undoable change.
- **Edits from elsewhere**: when the file changes on disk (Obsidian, git, the command line), the
  editor reloads it, unless you have unsaved typing in it.
- **Text size**: **Ctrl =** and **Ctrl -** zoom, **Ctrl 0** goes back to the size set in
  [[Settings]].

## Keys

| Keys | Does |
|---|---|
| Ctrl E | Preview, Split, Markdown |
| Ctrl S | Save now |
| Ctrl Shift O | Go to a heading |
| Ctrl Shift N | Turn the selection into a note |
| Ctrl T / Ctrl W | Open this note in a new tab / close the tab |
| F2 | Rename this note |
| Alt Left / Alt Right | Back / forward |
| Ctrl Z / Ctrl Alt Z | Undo typing / undo the last whole change |
