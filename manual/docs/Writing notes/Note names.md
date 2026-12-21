---
components: [concept]
status: done
summary: What a note's name may hold, and why
area: "[[Writing notes]]"
see_also:
  - "[[Rename and move notes]]"
covers:
  - crates/core/src/vault.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Note names

## In short

A name must be unique across the vault and must not hold `/ \ : * ? " < > | # ^ [ ]` or control
characters: file systems and links can't carry them.

## Details

- **Straight apostrophes only.** `Lion’s Rest` with a curly apostrophe would sit beside
  `Lion's Rest` as a second note for the same place, so new names and renames refuse curly quotes
  and say so.
- **Windows' reserved names** (`CON`, `PRN`, `AUX`, `NUL`, `COM1`...) are refused.
- **Case.** Links ignore case, so `Ashwick` and `ashwick` are one name. Renaming only the case
  works, even on Windows' case-insensitive disks.
- **Another name.** Put it in `aliases:` rather than making a second note. Two notes for one thing
  that plays two roles should be one note with two traits ([[Traits]]).

The checker reports two notes with one name as `duplicate name` ([[Duplicate name]]).
