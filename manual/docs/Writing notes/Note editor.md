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

- **Preview**: the note as it reads, links clickable, pictures in place, `==highlights==` marked, footnotes (`[^1]` and `^[inline]`) numbered and listed at the end, callouts drawn and folding (a callout type a plugin gives meaning to, like `[!truth]`, in that plugin's colour).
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
- **Pictures**: paste one, or drop picture files on the note ([[Pictures and embeds]]).
- **Spelling**: misspelled words are underlined in Markdown and Split; right-click one to correct it
  ([[Spelling]]).
- **Edits from elsewhere**: when the file changes on disk (Obsidian, git, the command line), the
  editor shows the new text and your cursor keeps its place.
- **Edits from elsewhere while you type**: your typing stays, and a bar over the note asks which text
  to keep. **Keep mine** saves yours over the file's (**Ctrl Alt Z** brings the file's back); **Take
  the file's** drops yours. Nothing is saved to that note until you choose, and the bottom bar says
  so if you go elsewhere. The choice is still there after a restart.
- **Slow plugins** never hold up your typing. One that wants a say in a save gets a second; after
  that the note is saved as you typed it, and the toolbar says so.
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
