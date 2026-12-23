---
components: [guide]
status: done
summary: Give every house its members and every town who lives there, without a query in each note
area: "[[Traits and fields]]"
audience: writer
uses:
  - "[[Types folder]]"
  - "[[Table blocks]]"
  - "[[Board blocks]]"
  - "[[System map blocks]]"
  - "[[Dataview queries]]"
covers:
  - crates/core/src/types.rs
  - crates/app/src/editor/embeds.rs
verified_at: e04ee5d15e0ec90df5d0110b3bb160d594224f36
---
# Views on every note of a kind

## Before you start

You need a `.types/` folder ([[Types folder]]). For a table one can type in, switch on [[Tables]].

A new vault has some already, which show once [[Tables]] is on: a house its members, a settlement who lives there, a
character and a faction what happened to them, and in a wiki a page its parts and the decisions about it.
In a vault from before, add the ones you like as below. The files a new one gets are in
[the presets](https://github.com/ABostrom/lorewright/tree/main/crates/starter/presets).

## Steps

1. **Open the trait's file**, such as `.types/house.toml`, and add a view:

   ```toml
   [[views]]
   title = "Members"
   table = """
   from: character
   via: house
   columns: job, status, age
   """
   ```

   `via: house` means "whose `house` field links to this note". Every house now shows its members under
   its text. Nothing is written in the notes.

2. **Add as many as are useful.** Each has a title, and beside it what it is: `table`
   ([[Table blocks]]), `board` ([[Board blocks]]), `system-map` ([[System map blocks]]) or `dataview`
   ([[Dataview queries]]), where `this` is the note it is shown on:

   ```toml
   [[views]]
   title = "What befell them"
   dataview = """
   LIST WHERE contains(who, this.file.link) SORT day
   """
   ```

3. **Switch one off** with `off = true` under its title, or take it out. To change or switch off one that a plugin
   brings, put a view of the same title in your own file:

   ```toml
   [[views]]
   title = "Members"
   off = true
   ```

**Change these views**, over them in the note, opens the file.

They show in the editor's Live and Preview modes and on the website, exports left as the notes are. A public website
shows only what its readers may see, and a view with nothing in it isn't shown there. In a table, **+ New member** makes a
note that already links back to the house.

## What next

[[Table blocks]] has everything a table can say, and [[Board blocks]] everything a board can.
