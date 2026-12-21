---
components: [concept]
status: done
summary: The eras a world's history is cut into, and ages kept deliberately vague
area: "[[Time and history]]"
see_also:
  - "[[Calendar file]]"
covers:
  - crates/plugins/timeline/src/**
  - crates/calendar-model/src/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Ages

## In short

Ages are notes with the `era` trait, put in order by their `preceded_by` / `followed_by` links
(else by start year, else by name), or listed in the [[Calendar file]] with a short `tag` for dates
(`2A`).

## Details

- **Numbering**: `numbering = "age"` restarts years at 1 each age (`2A 450`); `"absolute"` (the
  default) keeps one count.
- **Vague ages**: an age with no years, or marked `vague = true`, draws as a hatched band with no
  scale. Its events show their order only, along `caused_by` / `caused` where the notes say so.
  Nothing ever asks for a year there, and the strip won't let you drag a mark to one. Good for an
  age whose history is meant to stay a mystery.
- **The present**: `present = "4A 250"` draws a line on the strip; a campaign note can set its own
  `present:`.
