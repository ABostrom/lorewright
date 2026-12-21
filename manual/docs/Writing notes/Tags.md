---
components: [concept]
status: done
summary: "tags: in the frontmatter and #tags in the text, as one list"
area: "[[Writing notes]]"
see_also:
  - "[[Queries]]"
  - "[[Content Browser]]"
covers:
  - crates/core/src/note.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Tags

## In short

A note's tags are its `tags:` field plus every `#tag` word in its body, without the `#`.

## Details

- The [[Content Browser]] has a TAGS section: click a tag to narrow the list.
- Queries test them as the `tags` pseudo-field: `tags contains reviewed`.
- A tag can't hold a space: in `tags: [House Medani]` the list item is one tag, but `#House Medani`
  in the text is the tag `House` followed by the word Medani. Use `house-medani`.

## Examples

```
lorewright query 'tags contains reviewed' --select name
lorewright add tags reviewed --where 'waterway && continent == [[Pyrosia]]'
```
