---
components: [guide]
status: done
summary: Rename or move notes and folders without breaking a single link
area: "[[Writing notes]]"
audience: everyone
uses:
  - "[[Outliner]]"
  - "[[lorewright rename]]"
  - "[[lorewright move]]"
  - "[[lorewright move-folder]]"
---
# Rename and move notes

## Before you start

Links go by name, not by folder: moving a note never breaks a link; renaming one would, so
Lorewright rewrites them for you.

## Steps

**Rename a note**: **F2** (or right-click in the [[Outliner]], **Rename**). Every link to it
(`[[Ashwick]]`, or `[the ford](Ashwick.md)`) is rewritten, keeping display text and `#heading` / `#^block` anchors, and its places on the maps
follow ([[Map files]]). The command line can keep the old name as an alias (`--alias`).

```
lorewright rename "Ashwick" "Ashwick Ford" --alias
```

**Move a note**: drag it onto a folder, or right-click, **Move to folder**.

```
lorewright move "Ashwick Ford" "Places/Greyfen"
lorewright move --where 'settlement && province == [[Greyfen]]' "Places/Greyfen"
```

**Rename or move a folder**: right-click it, **Rename folder…**, or drag it onto another folder.

```
lorewright move-folder "Places/Greyfen" "Places/The fen"
```

Each is one change: **Ctrl Alt Z** puts everything back.

A Markdown link (`[text](Places/Ashwick.md)`) finds its note by the file's name, so in Lorewright it
survives a move like any other. Its folder isn't rewritten, though: on GitHub the link would break.
