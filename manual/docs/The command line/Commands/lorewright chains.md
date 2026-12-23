---
components: [command]
status: done
summary: "The ways a and b are linked, shortest first, quoting text links"
area: "[[The command line]]"
plugin: "[[Graph]]"
usage: "lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short] [--count] [--names]"
group: find
writes: "no"
in_app: "[[Graph panel]]"
see_also:
  - "[[Trace how two notes are linked]]"
---
# lorewright chains

The ways a and b are linked, shortest first, quoting text links.

## Usage

%% help: start %%
`lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short] [--count] [--names]`

| Argument | What |
|---|---|
| `<a>` | two notes |
| `<b>` | two notes |
| `--max <n>` | how many chains (default 5) |
| `--len <n>` | longest chain, in steps (default 6) |
| `--fields <a,b>` | walk only these fields (`text` = links in the body) |
| `--no-text` | don't walk links in the body |
| `--through-hubs` | also walk through hub notes (realm, continent...) |
| `--avoid <x,y>` | never pass through these notes |
| `--short` | don't quote the sentence behind each text step |
| `--count` | only how many links apart they are, hubs and any length included, or `none` |
| `--names` | only the notes on the way, one a line (the shortest way; more with --max) |

Shortest chains first, fewest text-only steps leading. `-province->` is a field link out, `<-settlements-` one in, `-text->` a link in the body.
%% help: end %%

## Examples

```
lorewright chains "Isolde Marrin" "Salt Company"
lorewright chains "Isolde Marrin" "Salt Company" --max 5 --short
```

## Notes

See [[Trace how two notes are linked]].
