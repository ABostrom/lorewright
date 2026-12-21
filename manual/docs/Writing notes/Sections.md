---
components: [concept]
status: done
summary: Headings divide a note; traits can ask for the ones they expect
area: "[[Writing notes]]"
see_also:
  - "[[Traits]]"
  - "[[Note editor]]"
---
# Sections

## In short

A section is a heading and everything under it up to the next heading of the same level or higher.

## Details

- A trait can list the sections its notes usually have (`body = [...]` in its `.types` file). A new
  note of that trait starts with them, empty ([[Traits]]).
- **Ctrl Shift O** jumps to a heading of the open note.
- `[[Note#Heading]]` links to a section.
- From the command line, `lorewright get <note> --section History` reads one section,
  `lorewright outline <note>` lists headings with line counts, and
  `lorewright write <note> --section History [--append]` replaces or adds to one, sub-sections
  included. That is how scripts and agents edit a body without rewriting the whole file.

## Examples

```
lorewright outline Ashwick
lorewright write Ashwick --section History --append "Flooded in 2A 412."
```
