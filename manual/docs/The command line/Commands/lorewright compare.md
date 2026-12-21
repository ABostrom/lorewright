---
components: [command]
status: done
summary: "What changed in a note between two versions"
area: "[[The command line]]"
usage: "lorewright compare <note> [<older>] [<newer>]"
group: other
writes: "no"
plugin: "[[History plugin]]"
in_app: "[[Note history]]"
---
# lorewright compare

What changed in a note between two versions.

## Usage

%% help: start %%
`lorewright compare <note> [<older>] [<newer>]`

| Argument | What |
|---|---|
| `<note>` | the note's name (or an alias) |
| `<older>` | a version: its number from `versions`, or a commit, tag or branch (default: the newest saved one) |
| `<newer>` | another version (default: the note as it is now, unsaved edits included) |

Prints each field that changed, before and after, then the text as a diff.
%% help: end %%

## Examples

```
lorewright compare Millford            # unsaved edits since the last commit
lorewright compare Millford 3          # since version 3
lorewright compare Millford 3 2
lorewright compare Millford session-4 --json
```

## Notes

Global flags: [[Command line basics]].
