---
components: [guide]
status: done
summary: Find notes that name this one without linking it, and link them
area: "[[Writing notes]]"
audience: writer
uses:
  - "[[Details]]"
  - "[[lorewright mentions]]"
---
# Link unlinked mentions

## Steps

**In the app**: open the note. At the bottom of [[Details]], **Unlinked mentions** lists each note
that names it (or one of its aliases) in plain text, with the sentence. **Link it** turns that
mention into a link.

**From the command line**:

```
lorewright mentions "River Carrow"           # list them
lorewright mentions "River Carrow" --link    # link every one, as one change
```

**Misspelt names**: `--misspelt` also lists places with one mistake in the name, with the spelling at the end of the line.

```
lorewright mentions "River Carrow" --misspelt
```

- One mistake is a letter missing, extra or wrong, two letters swapped, or a space or an apostrophe left out.
- Left out, because they are more often another word: names of other notes, words written in small letters
  elsewhere in the vault, a wrong first letter, a wrong number, a letter added to or missing from the end of a one-word name,
  and names shorter than five letters.
- Read the list before correcting anything: a name that has no note of its own can still look like a mistake.
  `--misspelt` doesn't work with `--link` for that reason.

Whole words only, one mention a line, and never inside an existing link.
