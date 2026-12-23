---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: tasks
crate: crates/plugins/tasks
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright task]]"
  - "[[lorewright tasks]]"
rules: []
files: []
build_steps: []
traits:
  - task
summary: Tasks as notes, on a board of cards, and beside the pages they are about
covers:
  - crates/plugins/tasks/**
verified_at: ba1b71023786a0a86e655228585dec8081bf27e9
---
# Task board

## What it does

Keeps what there is to do in the vault, as cards on a board. It is experimental: still being tried out.

A task is an ordinary note with the trait `task`, so it can be linked, searched and queried like any
other. Its fields:

| Field | Holds |
|---|---|
| `status` | the column the card is in: `To do`, `Doing` or `Done` to begin with |
| `priority` | `urgent`, `high`, `normal` or `low` |
| `owner` | whose it is |
| `about` | the pages it is about |
| `blocked_by` | tasks that have to be done first |
| `due`, `finished` | the day it should be done, and the day it was |

A task is **ready** when it is in the first column and everything it waits for is done. One that still
waits is faded, and says for what.

- The **Tasks** panel is the board. Drag cards from column to column, or up and down one. Drop a page on a
  card to say the task is about it. Click a card to open it, or hold Ctrl to open its note in a new tab. The
  bar above shows only what is ready or only one person's, and turns the board into a list. **Narrow** takes
  words, or a query ([[Queries]]). Ctrl Z takes back the last change made on the board.
- The **Page tasks** panel shows the tasks about the open page, and adds one.
- A `board` block in a note is the board in that place, such as the tasks about the page it is on
  ([[Board blocks]]).
- Two [[Actions]]: make a task from the selected text, and finish the open task.

Commands: [[lorewright tasks]] (the open ones; `--ready`, `--about <note>`), and [[lorewright task]] with `next` (the first that
is ready, with its text), `add`, `start`, `done` and `move`. An agent can work through a board with
`task next --start` and `task done`.

Fields that the vault adds to `task` in its [[Types folder]] show on the open card, each with the box that fits it.

The columns are a setting, on the [[Plugins page]]: change them and `status` follows. New tasks are kept off
the public website unless you switch that setting off.

Other plugins can ask it for the tasks: the contract `lorewright.tasks`. It also answers `lorewright.note-view`, which draws a board
block on the website and in exports.

## Switching it off

It is off until a vault asks for it:

```
lorewright plugins --on tasks
lorewright task add "Draw the old pier" --about Greyfen
lorewright tasks
```

Switched off again, the tasks are still there as notes. Its two rules can go quiet one by one in the
[[Rules file]] (`task-in-no-column = "off"`, `tasks-wait-in-a-circle = "off"`).
