---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: system-map
crate: crates/plugins/system-map
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright systems]]"
rules: []
files: []
build_steps: []
traits:
  - system
summary: A project's systems and what each uses, drawn from its notes, with what has fallen behind marked
covers:
  - crates/plugins/system-map/**
verified_at: 3ef7d224de47fbeadfb12c9c45dd79045c748d98
---
# System map

## What it does

Draws a project's systems as a diagram, from the notes about them: a box for each, a frame round those that
belong together, and an arrow to what each uses. It is experimental: still being tried out.

These fields put a note on the map:

| Field | On the map |
|---|---|
| `depends_on` | an arrow to each system it uses |
| `part_of` | the frame it is in: a link to a bigger system or another page, or a plain word |
| `covers`, `verified_at` | whether its code has changed since the page was checked, with [[Code wiki]] on |

A list under the heading "Talks to" says what a page uses as well, and why. This line is an arrow with
words on it: `- [[Tides]]: asks how high the water is`.

A system is a note with the trait `system`. In a vault that has none, it is every page with `covers`, so
a code wiki has a map before anything is done for it. A setting takes a query instead ([[Queries]]).

- Point at a system to light up what it uses and what uses it.
- Click one to see, beside the map, the files that changed, its open tasks (with [[Task board]] on) and
  its pages. Double-click to open its note, or hold Ctrl and click to open it in a new tab.
- **Needs work** leaves only what is behind its code or has open tasks. **Filter** takes words, or a query.
- **Mentions** adds a dashed arrow for any other link in a page's text.
- **Mark as checked** says the page was read against its code as it is now. Tick a task to finish it.
  Ctrl Z takes back the last of these.

With more than twenty systems there is one arrow between two frames; pointing at a system shows its own.

A note can have a map in it too, live, and so can the note of every system ([[System map blocks]]).

Command: [[lorewright systems]] (each one and what it uses; `--needs-work`, `--mermaid` for a chart to paste into a
note, or the name of one for all there is to know about it).

The plugin's README in the repository has the steps for setting it up on a code wiki, written for an
agent to follow: `crates/plugins/system-map/README.md`.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on system-map
lorewright systems
```

Three rules come with it: systems inside each other, a system with no links, and groups that use each other,
which is off to begin with. Switch them in the [[Rules file]] (`system-with-no-links = "off"`,
`groups-that-use-each-other = "warning"`).
