---
components: [guide]
status: done
summary: Record parents, children and partners, then see the tree and every relation
area: "[[Story tools]]"
audience: writer
uses:
  - "[[Kin]]"
  - "[[Family panel]]"
  - "[[lorewright build]]"
  - "[[lorewright family]]"
---
# Draw a family tree

## Steps

1. On each person, set `parents:` (or `children:`) and `spouse:`. One side is enough.
2. Or open the [[Family panel]]'s Kin tab and use **Add a parent / child / spouse**: it writes both
   notes.
3. `lorewright build --steps kin-pairs` writes the missing sides of links made elsewhere.
4. Read the Tree, Kin and House tabs. Ask anything:

   ```
   lorewright relation "Edda Marrin" "Wren Marrin"
   lorewright family "Isolde Marrin" --steps 3
   ```

5. Paste the Mermaid chart into the house's note to see it in other Markdown apps too.
