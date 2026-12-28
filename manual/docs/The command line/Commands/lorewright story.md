---
components: [command]
status: done
summary: "Work on one story: a note with chapters, each with its scenes in order"
area: "[[The command line]]"
plugin: "[[Storyboard]]"
usage: "lorewright story <command>"
group: change
writes: "yes"
---
# lorewright story

Work on one story: a note with chapters, each with its scenes in order. A scene is a note with its plan in its fields and its prose in its text.

## Usage

%% help: start %%
`lorewright story <command>`

### story add-chapter

`lorewright story add-chapter <story> <name>`

Add a chapter after the others.

| Argument | What |
|---|---|
| `<story>` | The story |
| `<name>` | The chapter's name |

*It changes the vault.*

### story add-scene

`lorewright story add-scene <story> <name> [--chapter <chapter>]`

Add a scene, at the end of a chapter if one is given.

| Argument | What |
|---|---|
| `<story>` | The story |
| `<name>` | The scene's name |
| `--chapter <chapter>` | The chapter, by its name or its number. A name that is new adds a chapter |

*It changes the vault.*

### story add-thread

`lorewright story add-thread <story> <name>`

Add a thread: something the story follows from scene to scene.

| Argument | What |
|---|---|
| `<story>` | The story |
| `<name>` | The thread's name |

*It changes the vault.*

### story context

`lorewright story context <note> [--chapter <chapter>]`

What to read before writing a scene or a chapter: the plan, the voice, the story so far and the lore.

| Argument | What |
|---|---|
| `<note>` | The scene, or the story with `--chapter` |
| `--chapter <chapter>` | A chapter of the story, by its name or its number |

Notes, headings and parts in the scene's `leave_out` stay out of it

### story move-scene

`lorewright story move-scene <scene> [--chapter <chapter>] [--before <scene>] [--no-chapter]`

Move a scene to the end of a chapter, before another scene, or out of the chapters.

| Argument | What |
|---|---|
| `<scene>` | The scene |
| `--chapter <chapter>` | To the end of this chapter, by its name or its number |
| `--before <scene>` | Before this scene |
| `--no-chapter` | Out of every chapter. It stays in the story |

*It changes the vault.*

### story new

`lorewright story new <name>`

Start a story, in a folder of its own.

| Argument | What |
|---|---|
| `<name>` | The story's name |

*It changes the vault.*

### story outline

`lorewright story outline <story>`

The chapters and scenes in order, with each scene's summary and words.

| Argument | What |
|---|---|
| `<story>` | The story |

### story settle

`lorewright story settle <story>`

What the story's scenes list in `to_settle`.

| Argument | What |
|---|---|
| `<story>` | The story |

### story text

`lorewright story text <story>`

The whole story in reading order, as Markdown.

| Argument | What |
|---|---|
| `<story>` | The story |
%% help: end %%

## Examples

```
lorewright plugins --on storyboard
lorewright story new "The Ninth Bell"
lorewright story add-scene "The Ninth Bell" "Low Tide" --chapter "The harbour"
lorewright story add-thread "The Ninth Bell" "The Debt"
lorewright story add-chapter "The Ninth Bell" "The gate"
lorewright story move-scene "Low Tide" --chapter "The gate"
lorewright story outline "The Ninth Bell"
lorewright story context "Low Tide"
lorewright story context "The Ninth Bell" --chapter 1
lorewright story text "The Ninth Bell"
```

## Notes

Global flags: [[Command line basics]].
