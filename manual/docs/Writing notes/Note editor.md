---
components: [panel]
status: done
summary: The note in the middle of the window, in Preview, Live, Split or Markdown
area: "[[Writing notes]]"
opens_with: click a note anywhere; Ctrl E cycles the modes
dock: centre
on_web: read-only
commands:
  - "[[lorewright get]]"
  - "[[lorewright write]]"
covers:
  - crates/app/src/editor.rs
  - crates/app/src/editor/live.rs
  - crates/app/src/editor/marks.rs
  - crates/app/src/editor/preview.rs
  - crates/app/src/editor/selection.rs
  - crates/app/src/blocks.rs
  - crates/app/src/complete.rs
  - crates/panel-view/src/wikilinks.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Note editor

## What it shows

The open note, in one of four modes (**Ctrl E** cycles them):

- **Preview**: the note as it reads, links clickable, pictures in place, `==highlights==` marked, footnotes (`[^1]` and `^[inline]`) numbered and listed at the end, maths (`$x^2$`, or `$$...$$` on its own) drawn, callouts drawn and folding (a callout type a plugin gives meaning to, like `[!truth]`, as that plugin shows it: a claim is a card, with its truth beside the title and who tells, believes or doubts it under the text). Any other callout's `key:: value` lines are shown as words: "Seen by: Edda".
- **Live**: the preview, but you can type in it. The paragraph, heading, list item or table your
  cursor is in shows its Markdown; everything else shows as it reads.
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
- **Selection to note**: select text and press **Ctrl Shift N** ([[Create a note from selected text]]).
- **Right-click** on selected text lists what the switched-on plugins offer for it first (the
  experimental Claim tools plugin's "Mark as false claim", "Mark as secret", "Mark as open
  question"), then Cut, Copy and Paste. Each runs as one undoable change.
- **Pictures**: paste one, or drop picture files on the note ([[Pictures and embeds]]).
- **Spelling**: misspelled words are underlined in Markdown and Split; right-click one to correct it
  ([[Spelling]]).
- **Edits from elsewhere**: when the file changes on disk (another app, git, the command line), the
  editor shows the new text and your cursor keeps its place.
- **Edits from elsewhere while you type**: changes in different places are put together, and a note
  that a command renames is followed. When both changed the same words, your typing stays, and a bar
  over the note asks which text to keep. **Keep mine** saves yours over the file's (**Ctrl Alt Z** brings the file's back); **Take
  the file's** drops yours. Nothing is saved to that note until you choose, and the bottom bar says
  so if you go elsewhere. The choice is still there after a restart.
- **Slow plugins** never hold up your typing. One that wants a say in a save gets a second; after
  that the note is saved as you typed it, and the toolbar says so.
- **Text size**: **Ctrl =** and **Ctrl -** zoom, **Ctrl 0** goes back to the size set in
  [[Settings]].

## Typing in Live mode

- Click where you want to type. The piece you clicked opens as Markdown and closes again when the
  cursor leaves it. The arrow keys walk from one piece to the next.
- Saving, undo, completion and right-click work as they do in Markdown mode, and a selection can run
  over several pieces.
- The note's fields are folded into one line at the top ("5 fields"). Click it to edit them as text,
  or use [[Details]].
- A click on a link follows it. To change a link's text, click beside it, or walk into it with the
  arrow keys.
- The title of a callout that folds is a button, as in the preview: click its words below to type in it.
- Footnotes show their numbers. Hover a number for its words, or click it to go to where they are
  written.
- While you search in the note (**Ctrl F**, with the cursor in the text) all of it shows as Markdown.
- Misspelled words are underlined in the piece you are typing in, not in the ones drawn round it.
- Task checkboxes can't be ticked with a click here; type the `x`.
- Live is remembered: once you pick it, notes open in it until you pick another mode.

## Keys

| Keys | Does |
|---|---|
| Ctrl E | Preview, Live, Split, Markdown |
| Ctrl S | Save now |
| Ctrl Shift O | Go to a heading |
| Ctrl Shift N | Turn the selection into a note |
| Ctrl T / Ctrl W | Open this note in a new tab / close the tab |
| F2 | Rename this note |
| Alt Left / Alt Right | Back / forward |
| Ctrl Z / Ctrl Alt Z | Undo typing / undo the last whole change |
