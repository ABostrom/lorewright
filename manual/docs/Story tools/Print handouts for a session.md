---
components: [guide]
status: done
summary: Every handout a session plan links to, as PDFs in their own styles
area: "[[Story tools]]"
audience: game-master
uses:
  - "[[Handouts]]"
  - "[[Handout panel]]"
  - "[[lorewright handouts]]"
---
# Print handouts for a session

## Steps

1. Link the handouts from the session's note.
2. Check each one: open it with the [[Handout panel]] showing, read the report, fix `reveals:`.
3. On the session note, **Export them all as PDFs**. Or:

   ```
   lorewright handouts --from "Session 2 - The North Road" --export pdf
   ```

4. They're in `exports/handouts/`, ready to print.
