---
components: [guide]
status: done
summary: Point Lorewright at a folder of notes, new or old
area: "[[Getting started]]"
audience: everyone
uses:
  - "[[Vaults]]"
  - "[[Traits]]"
next: "[[Tour]]"
---
# Open a vault

## Before you start

A vault is a folder. If it has a `docs/` folder, the notes are in there; otherwise every `.md` file
in the folder (and its sub-folders) is a note. See [[Vaults]].

## Steps

1. Start Lorewright. The first time, it offers four ways in:
   - **New vault…** asks for a folder, then what the vault is for: a world or a wiki. That gives it a
     few traits to start with, and opens the [[New note dialog]] for the first note.
   - **Open vault…** opens a folder of notes you have, one from another Markdown app included. If the notes are in
     a `docs/` folder, pick the folder that holds `docs/`, not `docs/` itself.
   - **Try the example world** puts a small made-up world in your Documents folder, as
     `Lorewright Example`, and opens it. Its first note lists things to try.
   - **Import from another program…** asks for a folder for a new vault, then for the file World Anvil,
     Kanka, Notion, LegendKeeper or Word gave you ([[Import from World Anvil]], [[Import from Kanka]],
     [[Import from Notion, LegendKeeper or Word]]).
2. Next time it opens the same vault, on the note you had open. **Ctrl O** (or ☰, **Open vault**)
   opens another. To swap between vaults you have opened, click the vault's name in the top bar.
3. If the vault has no `.types/` folder, its notes aren't typed yet: they open, link and search as in
   any Markdown editor. A bar at the top offers to set the vault up. Click **Set up…**, say what the
   vault is for, and tick the folders whose notes should get a trait (`People` as characters, say).
   Only the ticked notes change: a few lines are added at the top of each, and **Ctrl Alt Z** takes
   them out again. **Not now** puts the bar away; ☰, **Set up this vault…** is still there.
4. You can also start from the command line with [[lorewright init]], write your own ([[Design your own traits]]) or switch on the RPG world pack in Settings, Plugins ([[RPG world pack]]), which brings 34 traits
   for a tabletop world.

From the command line, run commands from the vault's folder or pass `--root <folder>`:

```
lorewright --root "D:\Worlds\Saltreach" stats
```

## What next

[[Tour]].
