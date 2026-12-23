---
components: [command]
status: done
summary: "Take the next task, make one, or move one along"
area: "[[The command line]]"
usage: "lorewright task <command>"
group: change
writes: "yes"
plugin: "[[Task board]]"
---
# lorewright task

Take the next task, make one, or move one along.

## Usage

%% help: start %%
`lorewright task <command>`

### task add

`lorewright task add <title> [--about <note>] [--blocked-by <task>] [--priority <level>] [--owner <who>] [--due <day>] [--tag <tag>] [--text <text>] [--to <column>]`

Make a task.

| Argument | What |
|---|---|
| `<title>` | What there is to do, in a few words: the note's name |
| `--about <note>` | A page it is about; give it again for another |
| `--blocked-by <task>` | A task that has to be done first; give it again for another |
| `--priority <level>` | How much it matters |
| `--owner <who>` | Whose it is |
| `--due <day>` | The day it should be done by, as YYYY-MM-DD |
| `--tag <tag>` | A tag; give it again for another |
| `--text <text>` | More about it, as Markdown. Lines such as `- [ ] Sketch it` are ticked off on the card |
| `--to <column>` | The column to put it in, instead of the first |

*It changes the vault.*

### task done

`lorewright task done <task>`

Finish a task: move it to the last column, and say what was waiting only for it.

| Argument | What |
|---|---|
| `<task>` | The task |

*It changes the vault.*

### task move

`lorewright task move <task> <column>`

Move a task to any column.

| Argument | What |
|---|---|
| `<task>` | The task |
| `<column>` | The column, by name |

*It changes the vault.*

### task next

`lorewright task next [--owner <who>] [--about <note>] [--start]`

The first task that is ready to start, with its text.

| Argument | What |
|---|---|
| `--owner <who>` | Whose: theirs, or nobody's yet. Without it, anybody's |
| `--about <note>` | Only tasks about this note |
| `--start` | Take it: move it to the second column, as `task start` does |

Exits 1 when there is none

*It changes the vault.*

### task start

`lorewright task start <task> [--owner <who>]`

Start a task: move it to the second column.

| Argument | What |
|---|---|
| `<task>` | The task |
| `--owner <who>` | Whose it is from now on |

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins --on tasks
lorewright task add "Draw the old pier" --about Greyfen --priority high
lorewright task add "Colour the old pier" --blocked-by "Draw the old pier"
lorewright task next --start --owner Ada --json
lorewright task done "Draw the old pier"
lorewright task move "Colour the old pier" Doing
```

## Notes

Part of the [[Task board]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
