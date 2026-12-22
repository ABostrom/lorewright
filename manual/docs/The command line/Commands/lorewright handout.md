---
components: [command]
status: done
summary: "Write a handout for the players"
area: "[[The command line]]"
plugin: "[[Handout plugin]]"
usage: "lorewright handout <note> [--style <s>] [--paper <size>] [--title] [--no-title] [--out <file>] [--pdf] [--png] [--html] [--check] [--allow-unhidden]"
group: share
writes: "yes"
in_app: "[[Handout panel]]"
see_also:
  - "[[Handouts]]"
---
# lorewright handout

Write a handout for the players.

## Usage

%% help: start %%
`lorewright handout <note> [--style <s>] [--paper <size>] [--title] [--no-title] [--out <file>] [--pdf] [--png] [--html] [--check] [--allow-unhidden]`

| Argument | What |
|---|---|
| `<note>` | A handout note (or any note: then its whole public text) |
| `--style <s>` | Page style (default from the note's format; extra styles in .lorewright/handouts/) |
| `--paper <size>` | Paper size: A4 or Letter (default from the vault's settings) |
| `--title` | Print the note's name as a title |
| `--no-title` | Leave the title off |
| `--out <file>` | Where to write; the extension picks PDF, PNG or HTML |
| `--pdf` | A PDF (what it is without --out: written to exports/handouts/ in the vault, kept out of git) |
| `--png` | A picture of the first page |
| `--html` | The page itself |
| `--check` | Write nothing; report names the players aren't meant to see yet, missing pictures |
| `--allow-unhidden` | Write it even though a switched-off plugin (GM notes, Knowledge) would have kept part of it back |

It holds the "For the players" callout and what follows it, with the GM's parts kept off. PDFs and pictures need the Print plugin, and Chrome or Edge.

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright handout "The Khadi's Summons"
lorewright handout "Magic in Thraysia" --out magic.png --style guide
lorewright handout "The Khadi's Summons" --check
```

## Notes

See [[Handouts]].
