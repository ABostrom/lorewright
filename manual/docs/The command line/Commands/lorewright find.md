---
components: [command]
status: done
summary: "Every line holding all the words, best notes first, with its heading; if no line has them all, the notes that come nearest"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright find <words> [--where q | --view v] [--limit n] [--body] [--names] [--regex]"
group: find
writes: "no"
in_app: "[[Search]]"
see_also:
  - "[[Search]]"
  - "[[Search a vault]]"
---
# lorewright find

Every line holding all the words, with its note and heading; "two words" in quotes must appear together.

## Usage

%% help: start %%
`lorewright find <words> [--where q | --view v] [--limit n] [--body] [--names] [--regex]`

| Argument | What |
|---|---|
| `<words>` | words to find in a line, case ignored ("salt road" in quotes: a whole phrase) |
| `--where <q>` | only in notes this query matches |
| `--view <v>` | the same, with a saved view |
| `--body` | only the text, not frontmatter fields |
| `--limit <n>` | at most n lines (default 60, 0 for all) |
| `--names` | only the names of the notes with such a line, one a line and all of them |
| `--regex` | the words are one regular expression, tried on each line (case ignored) |

Lines come grouped by note, the best match first, each under the heading it sits beneath; a frontmatter hit shows as its field. Apostrophes don't matter: larks finds Lark's. When no line has all the words, up to ten notes that come nearest follow instead (`close` in the JSON, never in `hits`): there word endings don't matter and small typos are forgiven, so a half-remembered description will do. Use it for prose nothing links to; `refs` and `chains` for how notes are tied.
%% help: end %%

## Examples

```
lorewright find "sea walls"
lorewright find gate --where event
lorewright find who paid for the gate
```

## Notes

See [[Search]], [[Search a vault]].
