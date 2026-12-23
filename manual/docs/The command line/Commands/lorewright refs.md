---
components: [command]
status: done
summary: "Who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright refs

Who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those.

## Usage

%% help: start %%
`lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]`

| Argument | What |
|---|---|
| `<note>` | the note being referred to |
| `--depth <n>` | 1 (default): who links to it; 2 or 3: also who links to those |
| `--where <q>` | list only referrers this query matches (the walk still goes through anything) |
| `--view <v>` | the same, with a saved view |
| `--limit <n>` | at most n referrers (default 200) |

Field links come grouped by field; each text mention is quoted with its sentence and heading. The quickest way to learn what the vault says about something.
%% help: end %%

## Examples

```
lorewright refs Greyfen
lorewright refs Greyfen --depth 2 --where character
```

## Notes

See [[Trace how two notes are linked]].
