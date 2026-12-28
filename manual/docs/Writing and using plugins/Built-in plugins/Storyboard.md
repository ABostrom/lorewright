---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: storyboard
crate: crates/plugins/storyboard
kind: view
default: "off"
panels: []
commands:
  - "[[lorewright stories]]"
  - "[[lorewright story]]"
rules: []
files: []
build_steps: []
traits:
  - story
  - story-thread
  - story-scene
summary: Stories as threads, chapters and scenes, with the lore each scene needs
covers:
  - crates/plugins/storyboard/**
verified_at: 3dc165e185749d782f34fa7d5c3859b234ac7fc8
---
# Storyboard

## What it does

Plans a story as notes, and gathers what somebody has to read before writing a scene of it. It is
experimental: still being tried out. You write the words, or your agent does. The app never does.

A story is three kinds of ordinary note:

| Trait | Is | Holds |
|---|---|---|
| `story` | the story | its premise, its voice, and its chapters with their scenes in order |
| `story-thread` | something the story follows from scene to scene | `summary`, and the notes it is `about` |
| `story-scene` | one scene | its plan in the fields, its prose in the text |

The chapters are smaller headings under `## Chapters` in the story's note, each with a list of its scenes.
Move a line to move a scene, or drag it on the board:

```markdown
## Voice

Close to Wren. Short sentences.

## Chapters

### The harbour

- [[Low Tide]]
- [[The Count]]
```

A scene that no chapter lists is still part of the story, under **No chapter**.

## The board

The **Storyboard** panel sets a story out with its chapters across and its threads down. Each scene is a card in
the row of its main thread, the first of its `threads`. In the rows of its other threads it is a thin line with
its name. **People** puts the people down the side instead.

- Drag a card to another chapter or another thread, or onto a card to go before it. In a new row the scene gets
  that thread as its main one; under **People**, that person is added to it.
- **Add thread**, **Add chapter** and **Add scene** make new ones. A right click in an empty place adds a scene
  with that chapter and thread.
- The menu of a chapter renames, moves or removes it. The scenes of a removed chapter stay, under **No chapter**.
  A right click on a thread moves its row.
- A click on a card opens its plan beside the board, to fill in there. A click on a thread shows what it is about.
- A thread that is missing from the last chapters says where it was last seen, and a scene with something still to
  settle says how many.
- Ctrl Z takes back the last change.

## A scene's plan

Every field can be left empty.

| Field | Says |
|---|---|
| `summary` | what happens |
| `question`, `turn` | what the reader is waiting to learn, and what has changed by the end |
| `point_of_view`, `people`, `place` | who tells it, who is there, and where |
| `date` | when it happens in the world, wherever it comes in the story |
| `threads`, `caused_by` | the threads it is part of, and the scenes that bring it about |
| `lore` | other notes it needs |
| `hold_back` | what it must not give away |
| `to_settle` | what the lore doesn't say yet |
| `leave_out` | what its context goes without |

## The context

The **Context** panel follows the open note. On a scene it lists what goes in its context, with the words of
each part:

- **Plan**: the fields above, and what each thread is about.
- **Story so far**: the summaries of the earlier scenes, the end of the one before, this scene as written, and
  the summary of the next.
- **Style**: the `Voice` section of the story's note.
- **Lore**: the notes in `point_of_view`, `people`, `place` and `lore`, whole. The arrow beside a note lists
  its sections.

Untick anything the scene can do without. The scene's `leave_out` remembers it, as `[[Note]]`,
`[[Note#Heading]]` or the name of a part, so the command line gives the same text. Nothing is trimmed for you.

- **Suggested** lists notes that the scene's lore and threads link to. **+** adds one to its `lore`.
- **To settle** lists the scene's `to_settle`, and people and places it names that have no note.
- **Chapter** is the context of the whole chapter: whatever any of its scenes has.
- **Copy** puts it on the clipboard, and **Save as file** writes it as Markdown.
- Ctrl Z takes back the last change.

A context is for the writer: it includes text that is [[Hiding from the public|hidden from the public]], and
the panel marks the notes it comes from.

## The story in outline

On a story the panel lists the chapters and scenes with the words written in each, the threads, and everything
still to settle. Chapters, scenes and threads are added there. **Copy text** and **Save as file** give the story's
prose in reading order, without comments, for a word processor.

## Settings

New stories go beside the ones there are, or in `Stories`. They get `publish: false`, which keeps them off the
website. Both can be changed on the [[Plugins page]].

A vault that has a trait of its own with one of these names keeps it.

## Switching it on

It is off until a vault asks for it:

```
lorewright plugins --on storyboard
lorewright story new "The Ninth Bell"
lorewright story add-scene "The Ninth Bell" "Low Tide" --chapter "The harbour"
lorewright add "Low Tide" people "Wren Marrin" "Tobias Quill"
lorewright set "Low Tide" place Harrowmouth
lorewright story context "Low Tide"
lorewright story add-chapter "The Ninth Bell" "The gate"
lorewright story move-scene "Low Tide" --chapter "The gate"
lorewright story outline "The Ninth Bell"
lorewright story text "The Ninth Bell"
```

Switched off again, the stories are still there as notes.
