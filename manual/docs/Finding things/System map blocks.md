---
components: [concept]
status: done
summary: "A system map block: a live map of systems inside a note, or in every system's note"
area: "[[Finding things]]"
see_also:
  - "[[Board blocks]]"
  - "[[Conversation blocks]]"
  - "[[Views on every note of a kind]]"
covers:
  - crates/note-block/**
  - crates/plugins/system-map/src/block.rs
verified_at: 3ef7d224de47fbeadfb12c9c45dd79045c748d98
---
# System map blocks

## In short

A `system-map` block in a note is the [[System map]] in that place: live, with what has fallen behind marked. It
needs the [[System map]] switched on.

## Details

One `key: value` to a line, and all of them can be left out. An empty block is the whole map.

| Key | What it says |
|---|---|
| `near` | in a system's own note, how many steps away from it to go: `near: 1` is what it uses and what uses it |
| `where` | a query the systems must match too ([[Queries]]) |
| `via` | a field that links to the note the map is in: `via: part_of` shows the systems that are part of it |
| `from` | a trait, where the map holds several kinds of note |
| `mentions` | `yes` for a dashed arrow to whatever else a page links to, `no` for none |
| `title` | what is written over it |

In a system's own note, that system is the one lit up. Click another to see what it uses and what is to do about
it, under the map. Double-click to open its note. **Open as tab** shows the same systems in the System map.

The website, exports and handouts have it as a picture whose systems are links. It is without the marks for what
is behind or has open tasks, which would soon be out of date. A system that is kept off a public website
([[Hiding from the public]]) isn't on the map there, and neither is its name.

## Examples

What the system in this note touches:

````
```system-map
near: 1
```
````

The same in the note of every system, without a block in each, from `.types/system.toml`
([[Views on every note of a kind]]):

```toml
name = "system"

[[views]]
title = "What it touches"
system-map = "near: 1"
```
