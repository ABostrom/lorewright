# Task board

What there is to do, as cards on a board. It comes with Lorewright, switched off while it is being tried
out: `lorewright plugins --on tasks`, or the Plugins page.

A task is an ordinary note with the trait `task`, so it can be linked, searched, queried and synced
like any other:

```yaml
---
components: [task]
status: To do
priority: high
owner: Mira
about: ["[[Save system]]"]
blocked_by: ["[[Choose the save format]]"]
due: 2027-01-02
tags: [saves]
---
# Autosave every five minutes

- [x] Decide when
- [ ] Do it
```

| Field | Holds |
|---|---|
| `status` | the column the card is in. New tasks start in the first; those in the last are done |
| `priority` | `urgent`, `high`, `normal` or `low` |
| `owner` | whose it is: a name, or a link |
| `about` | the pages it is about, each of which shows it |
| `blocked_by` | tasks that have to be done first |
| `due`, `finished` | the day it should be done, and the day it was (filled in) |
| `order` | its place in the column, once a card was dragged there |

A task is **ready** when it is in the first column and everything in `blocked_by` is done.

## In the app

**Tasks** is the board. Drag a card to another column, or between two others; drop a page on a card to
say the task is about it. A click opens the card: its fields, its text and its ticks. Ctrl and a
click opens its note in a new tab. The bar above narrows the board to what is ready, to one person, or by
words or a query, and switches to the same tasks as a list. Ctrl Z takes back the last change made there.
Cards nobody dragged lie by priority, then by the day they are due.

**Page tasks** has the open page's tasks beside it, with a box to add one.

Fields the vault adds to `task` in `.types/task.toml` are on the open card too, each with the box that fits it.

Two actions: **Make a task from the selection** and **Finish this task**.

## In a note

A `board` block is the board in that place, with the same cards to drag, open and add:

````
```board
title: Still to do
via: about
```
````

`via: about` shows the tasks about the note it is in, and a card added there is about it too. The other keys
are `where`, `columns`, `sort`, `limit` and `title`. A trait can carry one, so that every note of its kind
shows its tasks:

```toml
[[views]]
title = "Tasks"
board = "via: about"
```

The website and exports have it as a list under each column, with only what their readers may see.

## On the command line

```
lorewright tasks --ready                             # what could be started now
lorewright task next --start --owner Ada --json      # take the first of them
lorewright task done "Autosave every five minutes"   # and say what that frees
lorewright task add "Draw the pier" --about "Old Harbour" --priority high
lorewright task move "Draw the pier" Doing
```

## Settings

| | |
|---|---|
| Columns | from left to right, `To do, Doing, Done` to begin with. Changing them changes what `status` may be |
| Folder for new tasks | where most tasks are already, unless it says otherwise |
| Keep new tasks off the public website | on to begin with: a new task gets `publish: false` |

A status that is no column is reported (`task-in-no-column`), and so are tasks that wait for each other
(`tasks-wait-in-a-circle`).

## How it is made

| | |
|---|---|
| `types/task.toml` | the trait |
| `src/board.rs` | the notes read into columns of cards, in order |
| `src/write.rs` | every change, for the panels, the commands and the actions alike |
| `src/panel.rs`, `src/card.rs`, `src/here.rs` | the board and list, the open card, the page's tasks |
| `src/block.rs` | a board in a note: what its text asks for, and the list drawn on the website |
| `src/cli.rs` | the commands |
| `api` | the contract `lorewright.tasks`: every task, with its links as paths and whether it is ready |
