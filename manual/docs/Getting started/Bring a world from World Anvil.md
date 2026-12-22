---
components: [guide]
status: done
summary: Turn a World Anvil world export into a vault, with its links kept and its secrets hidden
area: "[[Getting started]]"
audience: writer
uses:
  - "[[lorewright import]]"
  - "[[Traits]]"
  - "[[Two-way links]]"
  - "[[GM notes]]"
  - "[[Undo and the journal]]"
next: "[[Put your world on a map]]"
---
# Bring a world from World Anvil

## Before you start

On World Anvil, export the world **as JSON** (the HTML pages can't be read). Exporting needs one of
their paid plans.

World Anvil doesn't publish what its export looks like, so the importer was written from how its
public API gives articles. Look at the result before you build on it, and if something comes in
wrong, open an issue that says which kind of article it was.

**Without the command line**: in the app, choose **Import from another program…** in the ☰ menu, then
**World Anvil**. It shows what will come in before it writes anything. The steps are in
[[Import from Notion, LegendKeeper or Word]]. **Add the RPG world pack** there
gives items, buildings and the like their traits.

## Steps

1. Make a vault, and switch on the traits for a game's world, so that an item or a building has one:

   ```
   lorewright init
   lorewright plugins --on rpg
   ```

2. See what would happen. Nothing is written:

   ```
   lorewright import worldanvil my-world.zip --dry-run
   ```

3. Bring it in. It is one change, and `lorewright undo` takes it all back:

   ```
   lorewright import worldanvil my-world.zip
   ```

The zip or the folder it unzips to both work. `--opt flat=yes` leaves World Anvil's categories out of
the folders, and `--opt trait=<trait>` gives a trait to articles that no trait in your vault fits.

**What becomes what**

| On World Anvil | Here |
|---|---|
| An article | a note, in a folder for its category, with the nearest trait: a person is a character, a species a race, a forest a feature |
| A timeline's entry | an event, with its year as the date |
| Links to other articles | `[[links]]`, and fields such as `province` and `parents` where the vault has them, [[Two-way links\|kept both ways]] |
| The editor's other boxes | a heading each, or a line under "Details" when short |
| BBCode | Markdown: headings, lists, tables, quotes, spoilers as folded callouts |
| Tags and other names | `tags:` and `aliases:` |

**What stays hidden**

- Private articles, drafts and articles for subscriber groups get `publish: false`.
- Secrets, text for subscriber groups, comments, the scrapbook, storyteller seeds and author's notes
  go in a last section, "Behind the screen", which readers never get ([[Hiding from the public]]).

**What doesn't come**

- **Pictures** still come from World Anvil's address: the export lists them but doesn't hold them. Save
  the ones you want to keep into `images/` before you close your account there.
- **Maps** and their pins, family trees, stat blocks, manuscripts, calendars and page styles.

Import once, then write here. Importing again skips every note the vault has; with `--update` it
puts World Anvil's text back over yours.

## What next

`lorewright check` lists anything left to mend ([[The checker]]). Then [[Put your world on a map]].
