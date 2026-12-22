---
components: [concept]
status: done
summary: One Markdown file, named once across the vault
area: "[[Writing notes]]"
see_also:
  - "[[Frontmatter]]"
  - "[[Note names]]"
  - "[[Traits]]"
covers:
  - crates/core/src/note.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Notes

## In short

A note is one `.md` file. Its name is the file name without `.md`, and links find it by that name
alone, wherever its folder is. So every name must be unique across the vault.

## Details

- **Frontmatter** at the top holds its fields, between `---` lines ([[Frontmatter]]).
- **`components:`** in the frontmatter lists its traits: what kind of note it is ([[Traits]]).
- **The body** is Markdown: headings divide it into [[Sections]], `[[links]]` join it to other
  notes ([[Wikilinks]]).
- **Aliases** (`aliases:` in the frontmatter) are other names it answers to in [[Go to note]] and
  in the checker's unlinked mentions. Links still use its real name: `[[Real Name|alias]]`.

Lorewright never changes a note behind your back. Every write is a change you made (typing, a
form, a command, a generator you locked in, a build you ran), planned and checked first, written
in one go, and journalled so it can be undone ([[Undo and the journal]]).

## Examples

```markdown
---
components: [settlement]
province: "[[Greyfen]]"
size: town
aliases:
  - Old Ashwick
---
# Ashwick

A ford town on the [[River Carrow]].
```
