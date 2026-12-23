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

`[[Note]]` links to the note called Note, wherever it lives. Case doesn't matter, and nor does
how an accented letter is stored (a Mac may write it in a file's name as two characters). Where notes share a name, the
one at the top of the vault comes first, then one in the linking note's own folder or below it.

## Details

| Written | Means |
|---|---|
| `[[Ashwick]]` | the note Ashwick |
| `[[Ashwick\|the ford town]]` | shown as "the ford town" (write `\|` inside a table) |
| `[[Places/Ashwick]]` | the Ashwick in the Places folder, where two notes share the name |
| `[[../Places/Ashwick]]` | the same, starting from this note's own folder |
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
- **Markdown links** to a note's file (`[the ford](../Places/Ashwick.md#history)`) are links too, with
  or without the `.md` (`[the ford](Ashwick)`; a space is `%20`, or put the path in `<...>`). A bare name
  finds the note wherever it lives, but a path has to be right: a link to a folder the note isn't in leads
  nowhere, and [[Broken link in the text|the checker]] says where the note is. `lorewright import markdown --opt wikilinks=yes` turns them
  into `[[links]]`. Web addresses, and links to pictures and other files, aren't links between notes.
- A link to a **heading that isn't there** is a warning ([[Broken link to a heading]]).
- Links in frontmatter fields are links like any other: the graph, the checker and "linked from"
  all see them.
- **Inside code** (`` `like this` `` or a fenced block) a link is an example, not a link: it's
  shown as written, and the checker, the graph and the website leave it alone.

## Examples

```markdown
The [[Salt Company|Company]] blames the wardens for [[The Drowning#Causes|what happened]].
```
