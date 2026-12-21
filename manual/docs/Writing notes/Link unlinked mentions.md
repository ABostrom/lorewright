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
lorewright mentions "Saffron River"           # list them
lorewright mentions "Saffron River" --link    # link every one, as one change
```

Whole words only, one mention a line, and never inside an existing link.
