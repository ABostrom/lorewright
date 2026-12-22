---
components: [guide]
status: done
summary: Turn a Kanka campaign export into a vault, with its links and pictures kept and its secrets hidden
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
# Bring a world from Kanka

## Before you start

On Kanka, open your campaign's **Export** page, choose **JSON** and download the zip when Kanka says it is
ready. It is free, once a day. The Markdown export won't do: it leaves out how entries are linked.

**Without the command line**: in the app, choose **Import from another program…** in the ☰ menu, then
**Kanka**. It shows what will come in before it writes anything. The steps are in
[[Import from Notion, LegendKeeper or Word]]. **Add the RPG world pack** there
gives items, buildings and the like their traits.

## Steps

1. Make a vault, and switch on the traits for a game's world, so that an item or a tavern has one:

   ```
   lorewright init
   lorewright plugins --on rpg
   ```

2. See what would happen. Nothing is written:

   ```
   lorewright import kanka my-campaign.zip --dry-run
   ```

3. Bring it in. It is one change, and `lorewright undo` takes the notes back:

   ```
   lorewright import kanka my-campaign.zip
   ```

The zip or the folder it unzips to both work.

**What becomes what**

| On Kanka | Here |
|---|---|
| An entry | a note, in a folder for its module, with the nearest trait your vault has. A location's type settles whether it is a settlement, a region or a landmark |
| Mentions, families, races, organisations, parents | `[[links]]`: in fields such as `location` and `province` where the vault has them, [[Two-way links\|kept both ways]], and otherwise under "Details" |
| Relations | a line each under "Connections" |
| Posts | a heading each |
| Traits, attributes, inventory, abilities, quest elements, eras, map pins | a list under a heading |
| Pictures | files in `images/`, shown in the note |
| Tags and aliases | `tags:` and `aliases:` |
| Your own modules | a folder each, with a trait of the same name if there is one |

**Settings**

| `--opt` | What |
|---|---|
| `quest=event` | give a kind of entry a trait you choose. Any kind works: `item`, `family`, `ship` |
| `flat=yes` | file notes where their trait usually lives, not in a folder for each module |
| `unpublished=yes` | give every note `publish: false`, to look through before you share anything |

**What stays hidden**

- Private entries get `publish: false`, and other notes don't name them outside the GM's part.
- Posts, relations, attributes and the rest that aren't visible to everybody go in a last section, "Behind
  the screen", which readers never get ([[Hiding from the public]]).

Kanka's export doesn't say which roles or players may see an entry. If you hid things that way rather
than with "private", import with `--opt unpublished=yes`.

**What doesn't come**

- The campaign's own description, family trees, dashboards, bookmarks, dice rolls, conversations and
  whiteboards.
- Where pins sit on a map: the note lists them, but they aren't placed on Lorewright's map.
- A calendar comes as a note to read, not as the vault's calendar.

Import once, then write here. Importing again skips every note the vault has; with `--update` it
puts Kanka's text back over yours.

## What next

`lorewright check` lists anything left to mend ([[The checker]]). Then [[Put your world on a map]].
