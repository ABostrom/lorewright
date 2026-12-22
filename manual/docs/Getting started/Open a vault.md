---
components: [guide]
status: done
summary: Point Lorewright at a folder of notes, new or old
area: "[[Getting started]]"
audience: everyone
uses:
  - "[[Vaults]]"
  - "[[Traits]]"
next: "[[Take the tour]]"
---
# Open a vault

## Before you start

A vault is a folder. If it has a `docs/` folder, the notes are in there; otherwise every `.md` file
in the folder (and its sub-folders) is a note. See [[Vaults]].

## Steps

1. Start Lorewright. The first time, it asks for a vault: click **Open vault…** and pick the folder.
   Pick the folder that holds `docs/` and `.types/`, not `docs/` itself.
2. Next time it opens the same vault, on the note you had open. **Ctrl O** (or ☰, **Open vault**)
   switches to another.
3. If the vault has no `.types/` folder, its notes aren't typed yet: they open, link and search as in
   any Markdown editor. To type them, start from a few traits with [[lorewright init]] (one set for
   lore, one for a wiki), write your own ([[Design your own traits]]) or switch on the RPG world pack in Settings, Plugins ([[RPG world pack]]), which brings 34 traits
   for a tabletop world.

From the command line, run commands from the vault's folder or pass `--root <folder>`:

```
lorewright --root "D:\Worlds\Renascitur" stats
```

## What next

[[Take the tour]].
