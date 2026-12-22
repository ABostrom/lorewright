---
components: [concept]
status: done
summary: Links by note name, with display text, headings and blocks
area: "[[Writing notes]]"
see_also:
  - "[[Two-way links]]"
  - "[[Rename and move notes]]"
  - "[[Link unlinked mentions]]"
covers:
  - crates/core/src/note.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Wikilinks

## In short

`[[Note]]` links to the note called Note, wherever it lives. Case doesn't matter.

## Details

| Written | Means |
|---|---|
| `[[Ashwick]]` | the note Ashwick |
| `[[Ashwick\|the ford town]]` | shown as "the ford town" (write `\|` inside a table) |
| `[[Ashwick#History]]` | its History section |
| `[[Ashwick#^old-ford]]` | the paragraph or callout with block id `^old-ford` |
| `![[map.jpg]]` | a picture, shown in place ([[Pictures and embeds]]) |

- **Unwritten links** (to a note that doesn't exist yet) are drawn in italics. Click one to create
  the note; a link in a field creates it as the kind that field takes. The checker lists them as
  warnings, not errors: they are the vault's to-do list (`lorewright missing` ranks them).
- **Typing `[[`** offers note names with their traits; `[[Note#` offers its headings.
- **Hover** a link for a preview card ([[Hover previews]]); **Ctrl click** opens it in a new tab.
- **Renaming** a note rewrites every link to it, keeping display text and anchors
  ([[Rename and move notes]]).
- **Markdown links** to a note's file (`[the ford](../Places/Ashwick.md#history)`) are links too, by
  the file's name. `lorewright import markdown --opt wikilinks=yes` turns them into `[[links]]`.
- A link to a **heading that isn't there** is a warning ([[Broken link to a heading]]).
- Links in frontmatter fields are links like any other: the graph, the checker and "linked from"
  all see them.
- **Inside code** (`` `like this` `` or a fenced block) a link is an example, not a link: it's
  shown as written, and the checker, the graph and the website leave it alone.

## Examples

```markdown
The [[Firebrand Empire|Empire]] holds [[Ashwick]] by right of the [[Treaty of Ash#Terms|treaty's terms]].
```
