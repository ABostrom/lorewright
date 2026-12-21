---
components: [command]
status: done
summary: "Every saved version of a note, newest first, from git"
area: "[[The command line]]"
usage: "lorewright versions <note> [--limit n]"
group: other
writes: "no"
plugin: "[[History plugin]]"
in_app: "[[Note history]]"
---
# lorewright versions

Every saved version of a note, newest first, from git.

## Usage

%% help: start %%
`lorewright versions <note> [--limit n]`

| Argument | What |
|---|---|
| `<note>` | the note's name (or an alias) |
| `--limit <n>` | list only the newest n |

Each version is a commit that touched the note: its number (1 is the newest), commit, date, author and message. Follows the note back through moves. Use the number with `compare` and `restore`.
%% help: end %%

## Examples

```
lorewright versions Millford
lorewright versions Millford --limit 5 --json
```

## Notes

Global flags: [[Command line basics]].
