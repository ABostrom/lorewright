---
components: [command]
status: done
summary: "Read a note: its fields, or just some of them, or one section of its body"
area: "[[The command line]]"
usage: "lorewright get <note>... [--fields <a,b>] [--names] [--follow <levels>] [--section <heading>] [--body] [--brief] [--limit <characters>] [--from <line>]"
group: read
writes: "no"
in_app: "[[Note editor]]"
see_also:
  - "[[Sections]]"
---
# lorewright get

Read a note: its fields, or just some of them, or one section of its body.

## Usage

%% help: start %%
`lorewright get <note>... [--fields <a,b>] [--names] [--follow <levels>] [--section <heading>] [--body] [--brief] [--limit <characters>] [--from <line>]`

| Argument | What |
|---|---|
| `<note>...` | The note's name, an alias or its path. Case and apostrophes are forgiven. Several notes are answered one after another (with --json, as a list) |
| `--fields <a,b>` | Comma-separated fields to show (default: all). `province.ruler` is a field of the note province links to |
| `--names` | Only what those fields hold, one a line: the names of the notes they link to |
| `--follow <levels>` | Follow those fields from note to note, this many links far; 0 goes on to the end |
| `--section <heading>` | Show only this section of the body (heading text) |
| `--body` | Include the whole body |
| `--brief` | Only the opening of the section (or of the body), and the headings below it with their sizes |
| `--limit <characters>` | Stop at the last line end within this many characters, and say how to go on |
| `--from <line>` | Go on from this line, as the last answer or `outline --json` counts them |
%% help: end %%

## Examples

```
lorewright get Harrowmouth
lorewright get Harrowmouth --fields province,size
lorewright get Harrowmouth --section Overview
lorewright get Harrowmouth --body
```

## Notes

See [[Sections]].
