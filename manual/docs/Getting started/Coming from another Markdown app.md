---
components: [guide]
status: done
summary: What carries over from another app's vault, and what Lorewright adds
area: "[[Getting started]]"
audience: writer
uses:
  - "[[Vaults]]"
  - "[[Wikilinks]]"
  - "[[Traits]]"
  - "[[Undo and the journal]]"
next: "[[Design your own traits]]"
---
# Coming from another Markdown app

## Before you start

Nothing to convert. Lorewright reads the same files, and leaves the other app's settings folder alone: keep both
open on one vault if you like. Lorewright notices changes made outside it and reloads.

## Steps

**First**, open the vault with **Open vault…** and click **Set up…** in the bar at the top. It offers a
trait for each folder whose name says what is in it, such as `People` or `Cities`. Tick the ones you
want. Notes you leave out stay as they are, and the checker doesn't count them as problems.

**What carries over as it is**

- Notes, folders, YAML frontmatter, `[[wikilinks]]` with `|display text` and `#heading` or `#^block`
  anchors, `![[embeds]]`, `aliases:`, `tags:` and `#tags`, callouts (`> [!note]`, folding with `-` and `+`), `==highlights==`, footnotes, maths (`$x^2$`) and
  `%% comments %%`. See [[Wikilinks]] and [[Callouts and comments]].
- Templates: a trait can name the template note it came from ([[Templates]]).
- A Timelines plugin's `aat-event-start-date` keys are read as dates ([[Dates]]).

**What is different**

- **Typed notes.** `components: [settlement]` makes a note a settlement, and its fields become a
  form ([[Traits]], [[Details]]).
- **Links are kept both ways.** Set a town's province and the province lists the town
  ([[Two-way links]]).
- **A live checker** reports broken links, wrong kinds of target and one-way links as you type
  ([[The checker]]).
- **Every change is undoable**, even renames across a hundred notes, even after a restart
  ([[Undo and the journal]]).
- **Renames are safe**: every link (wikilinks and Markdown's `[text](note.md)`), anchor and map pin
  follows ([[Rename and move notes]]).
- **It comes with** maps, timeline, calendar, family trees, generators, handouts, git
  sync and a website.
- **Settings are the app's**, kept in the [[App settings folder]], not in the vault.

**What it doesn't do (yet)**: other apps' plugins (Lorewright has its own [[Packages|plugins]]) and
DataviewJS (other [[Dataview queries]] work). `.canvas` boards open with the [[Whiteboard]] plugin on.

## What next

[[Design your own traits]].
