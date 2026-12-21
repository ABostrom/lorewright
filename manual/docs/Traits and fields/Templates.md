---
components: [concept]
status: done
summary: An Obsidian template a trait can start its notes from
area: "[[Traits and fields]]"
see_also:
  - "[[New note dialog]]"
covers:
  - crates/core/src/ops.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Templates

## In short

A trait may name an Obsidian template: `template = "templates/Settlement.md"`. A new note of that
trait takes its frontmatter keys from the template, in the template's order, then any of the
trait's fields the template leaves out, then the trait's `body` sections as headings.

## Details

- No template is needed: without one, a new note gets the trait's fields and sections.
- A new note's values start empty: `''` for a value, `[]` for a list, `stub` for `status`, today
  for `created` and `updated`. A template's own default values are not copied.
- In Obsidian, inserting a second trait's template into a note merges the properties, as it
  always has; then check `components:` lists both.
