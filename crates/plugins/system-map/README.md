# System map

A project's systems and what each uses, drawn from the notes about them. Those that have fallen behind
their code, or have tasks open, are marked. It comes with Lorewright, switched off while it is being
tried out: `lorewright plugins --on system-map`, or the Plugins page.

A system is an ordinary note. These fields put it on the map:

```yaml
---
components: [system]
part_of: "[[World]]"
depends_on:
  - "[[Tides]]"
  - "[[Day and night]]"
covers:
  - src/weather/**
verified_at: 7800a5600
---
# Weather
```

| Field | On the map |
|---|---|
| `depends_on` | an arrow to each system it uses |
| `part_of` | a frame round everything that has the same one. A link to a bigger system or any other page, or a plain word: `part_of: At sea` |
| `covers`, `verified_at` | its colour: whether the code it describes has changed since the page was checked. The Code wiki plugin says so |

A list in the page's text says what it uses too, and why. Its arrows have the words on them:

```md
## Talks to

- [[Tides]]: asks how high the water is
- [[Crew]], [[Ship handling]]: warns them of a storm
```

A line counts when it begins with its links. Use the list, `depends_on` or both: a system in both is one
arrow. The heading is a setting.

Which notes are systems is the first of these that finds any: the query in the **Which notes are
systems** setting, the notes with the trait `system`, every page with `covers`. So a code wiki has a map
before anything is done for it, and the two link fields can be used on a page of any kind.

A page that is `part_of` a system but isn't one itself is listed as one of its pages, and the system is
marked when that page falls behind.

## In a note

A `system-map` block shows the map in a note, live in the app and as a picture on the website. In the note of a
system, `near: 1` is what it uses and what uses it. For that in every system's note, put this in
`.types/system.toml`:

```toml
name = "system"

[[views]]
title = "What it touches"
system-map = "near: 1"
```

## In the app

**System map** draws it all. Point at a system to light up what it uses and what uses it. Click one to
see the files that changed, its open tasks and its pages, beside the map; double-click to open its
note, or Ctrl and a click for a new tab.

- **Needs work** leaves only what is behind its code or has open tasks. **Narrow**, beside it, takes words
  or a query.
- **Mentions** adds a dashed arrow for any other link in a page's text: a good list of what may be missing.
- **Mark as checked** writes the commit checked out into the page's `verified_at`. Read the page against
  its code first. A tick finishes a task. Ctrl Z takes either back.
- With more than twenty systems there is one arrow between two frames, not one for each pair of
  systems. Pointing at a system shows its own, with their words. On a smaller map the words are always
  there.

The Task board and Code wiki plugins give it tasks and the state of the code. With either off, the map
does without.

## On the command line

```
lorewright systems                        # each system, what it is in, what it uses, how it stands
lorewright systems --needs-work --json    # only those behind their code or with open tasks
lorewright systems "Weather"              # one of them: its pages, tasks and changed files
lorewright systems --mermaid              # the map as a chart, to paste into a note
```

## Setting it up on a code wiki

These steps are for an agent (or a person) with a wiki whose pages say which code they cover. Run them
in the wiki's folder.

1. **Switch it on.** `code-wiki` compares pages with their code, `tasks` is optional.

   ```
   lorewright plugins --on code-wiki
   lorewright plugins --on system-map
   lorewright plugins --on tasks
   ```

2. **Say where the code is**, if the wiki is a repository of its own inside the code's. In
   `.lorewright/repo.toml`, the way from the wiki's folder to the code's:

   ```toml
   root = ".."
   ```

3. **Look at what is there.** Every page with `covers` is a system already.

   ```
   lorewright systems
   lorewright check
   ```

   If the checker reports `no-components` for every page, either give the pages a trait, or switch that
   rule off in `.lorewright/rules.toml`:

   ```toml
   [rules]
   no-components = "off"
   ```

4. **Decide what a box is.** One box for each thing a person on the project would name. If some pages
   with `covers` are only details of a system, give the real systems the trait and leave the others
   without: as soon as one note has it, only those that have it are boxes.

   ```
   lorewright retype Weather --add system
   lorewright set "How storms are chosen" part_of Weather
   ```

5. **Group them.** Five to eight groups read well. The best group is a page of its own ("World", "At
   sea") that says what its parts have in common. A plain word does too; `set` only takes notes, so write
   that one into the file.

   ```
   lorewright set Weather part_of World
   ```

6. **Say what uses what**, from the code: its includes, imports and calls. Only what the system would not
   work without, and only in one direction, from the one that uses to the one that is used.

   ```
   lorewright set "Ship handling" depends_on Weather Tides Input
   ```

   Better, say why as well, in a list on the page. A few words that begin with what it does read best on
   an arrow: "asks for the wind", not "Weather is used here". If the pages have such a list already under
   another heading, name that in the **Headings for what a system uses, and why** setting.

   ```
   echo "- [[Weather]]: asks for the wind" | lorewright write "Ship handling" --section "Talks to" --append
   ```

   `lorewright systems "Ship handling"` then lists under **Mentions** what its page links to in any other
   way. Each is either missing or only mentioned. Don't guess: leave out what the code
   doesn't show.

7. **Check it.** `lorewright check` reports links to no page, globs that match no file, systems inside
   each other and systems with no links at all. `lorewright systems --mermaid` shows the whole map as text. Then open **System map** in the
   app and look.

8. **Tell the next agent.** `lorewright agents --write` puts the commands into the wiki's skill file.

To keep it true, when the code of a system changes:

1. `lorewright pages <changed files>` names the pages about them.
2. Read each against the code. Correct the text, `covers` and `depends_on`.
3. `lorewright set "<page>" verified_at <commit>`, with the commit it was checked against. Never do this
   for a page nobody has read again: the map would call it up to date.
4. `lorewright systems --needs-work` says what is left.

## Settings

| | |
|---|---|
| Which notes are systems | a query, such as `system \|\| service`. Empty: as above |
| Fields for what a system uses | `depends_on` to begin with; several with commas between |
| Headings for what a system uses, and why | `Talks to` to begin with; several with commas between |
| Field for what a system belongs to | `part_of` to begin with |

| The checker says | When |
|---|---|
| systems inside each other | what a system is part of is, in the end, part of it |
| system with no links | it says nothing of what it uses and no other system says it uses it. Quiet while no page says what it uses |
| groups that use each other | a circle of groups, with the systems that make it. Off to begin with |

Each can be switched in `.lorewright/rules.toml`:

```toml
[rules]
groups-that-use-each-other = "warning"
system-with-no-links = "off"
```

## How it is made

| | |
|---|---|
| `types/` | the trait, and the two fields a page of any kind may have |
| `src/model.rs` | the notes read into systems, groups and what joins them |
| `src/facts.rs` | what other plugins know, asked for by contract: `lorewright.code-wiki` and `lorewright.tasks` |
| `src/plan.rs` | where everything goes. The layout is `crates/drawing`, which Diagrams uses too |
| `src/draw.rs` | the plan as shapes on a canvas |
| `src/panel.rs`, `src/cli.rs` | the panel and the command |
