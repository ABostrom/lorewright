---
components: [command]
status: done
summary: "Every note within n steps, by distance and trait"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n] [--names]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright around

Every note within n steps, by distance and trait.

## Usage

%% help: start %%
`lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n] [--names]`

| Argument | What |
|---|---|
| `<note>` | where to start |
| `--depth <n>` | how many links out, either way (default 1) |
| `--where <q>` | list only notes this query matches |
| `--view <v>` | the same, with a saved view |
| `--fields <a,b>` | walk only these fields (`text` = links in the body) |
| `--no-text` | don't walk links in the body |
| `--through-hubs` | also walk through hub notes (realm, continent...) |
| `--limit <n>` | at most n notes (default 300, 0 for all) |
| `--names` | only their names, one a line and all of them, nearest first |

Notes tied by frontmatter fields all the way come first; those reached through some note's text are listed after them as "through text" (looser ties).
%% help: end %%

## Examples

```
lorewright around Greyfen --depth 2
lorewright around Greyfen --fields province,inside --no-text
```

## Notes

See [[Trace how two notes are linked]].
