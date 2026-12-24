---
components: [concept]
status: done
summary: A template note a trait can start its notes from
area: "[[Traits and fields]]"
see_also:
  - "[[New note dialog]]"
covers:
  - crates/core/src/ops.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Templates

## In short

A trait may name a template note: `template = "templates/Settlement.md"`. A new note of that
trait takes its frontmatter keys from the template, in the template's order, then any of the
trait's fields the template leaves out, then the trait's `body` sections as headings.

## Details

- No template is needed: without one, a new note gets the trait's fields and sections.
- [[lorewright new]] writes the fields that were given a value, and leaves out the empty ones its traits
  define unless you add `--all-fields`. A key only the template has stays. [[Details]] shows every field
  either way.
- Made in the app, a new note's values start empty: `''` for a value, `[]` for a list, `stub` for `status`, today
  for `created` and `updated`. A template's own default values are not copied.
- In an app that merges properties, inserting a second trait's template into a note adds its fields; then check `components:` lists both.
