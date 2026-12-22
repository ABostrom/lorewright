---
components: [guide]
status: done
summary: Bring a world in from Notion, LegendKeeper or Word documents
area: "[[Getting started]]"
audience: writer
uses:
  - "[[lorewright import]]"
  - "[[Traits]]"
  - "[[Undo and the journal]]"
next: "[[Design your own traits]]"
---
# Import from Notion, LegendKeeper or Word

## In the app

1. Get the file out of the other program.
   - **Notion**: Export, then **Markdown & CSV**, with subpages. Keep the `.zip` as it is.
   - **LegendKeeper**: Project Settings, Export, **Download .lk file**.
   - **Word**: nothing to do. Give one `.docx`, or a folder of them.
2. Choose **Import from another program…** in the ☰ menu. With no vault open, the first screen has it
   too, and it starts by making a vault for the notes to go in.
3. Choose the program, then its file or folder. Lorewright reads it and lists every note that will come
   in. Nothing is written yet.
4. Say what kinds of note they are. A folder, page or database named after a trait (Characters,
   Settlements) gives its notes that trait. For the others, choose one beside the folder: it goes for the
   folders inside it too. Notes with none come in plain.
5. Press **Import**. It is one change, so **Undo last change** takes all the notes back (pictures copied
   into `images/` stay).

For Word, choose whether each document is a note, or each heading down to a level. A note the vault
already has is left alone, unless you tick the box to replace it.

The window has every format that is switched on: World Anvil ([[Bring a world from World Anvil]]), Kanka
([[Bring a world from Kanka]]), Markdown files and Lorewright's own JSON as well.

## On the command line

The [[Command line basics|command line]] does the same. `--dry-run` changes nothing:

```
lorewright import notion Export.zip --dry-run
lorewright import legendkeeper "My world.lk" --dry-run
lorewright import word "World bible.docx" --opt split=2 --dry-run
```

`--opt trait.People=character` gives a trait to what is under People, and `--opt trait=event` to
everything left. Lorewright refuses an import that leaves notes without a trait where the vault's checker
wants one; `--force` brings them in as they are. `--update` replaces the notes the vault already has.

## What comes over

| | Notion | LegendKeeper | Word |
|---|---|---|---|
| A note is | a page, or a row of a database | a page, its tabs as headings | a document, or each heading down to the level `split` says |
| Fields | a database's columns | the properties beside a page | none |
| Links | between pages, and relations | mentions, and links between pages | to other places in the document |
| Pictures | copied into `images/` | left on LegendKeeper's servers | copied into `images/` |

Two notes can't share a name, so a second Tavern becomes `Tavern (Greyvale)`, after the page it was
under. Letters a file name can't hold are left out or changed.

**LegendKeeper's secrets stay secret.** Hidden pages, and the pages under them, get
`publish: false`. Hidden tabs, hidden properties and Secret blocks go in a "Behind the screen"
callout, which the website, exports and handouts leave out ([[Hiding from the public]]).

## What doesn't

- **Notion**: comments, database views and formulas' workings. A link to a database becomes plain
  words. The HTML export isn't read.
- **LegendKeeper**: maps (the names of their pins come over), boards, calendars, and the dates of
  timeline events (the events come over in order). Pictures are still loaded from LegendKeeper's
  servers, so save any you want to keep before you close the account.
- **Word**: colours, fonts, comments, headers and footers. Deleted words in tracked changes are left
  out and added ones kept. Drawings in Word's own format (EMF, WMF) are listed as skipped. Save old
  `.doc` files as `.docx` first.

## What next

[[Design your own traits]].
