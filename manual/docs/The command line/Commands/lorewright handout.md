---
components: [command]
status: done
summary: "Write a handout for the players"
area: "[[The command line]]"
plugin: "[[Handout plugin]]"
usage: "lorewright handout <note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--pdf|--png|--html] [--check]"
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
`lorewright handout <note> [--style S] [--paper A4|Letter] [--title|--no-title] [--out FILE.pdf|.png|.html] [--pdf|--png|--html] [--check]`

| Argument | What |
|---|---|
| `<note>` | a handout note (or any note: then its whole public text) |
| `--style <S>` | page style (default from the note's format; extra styles in .lorewright/handouts/) |
| `--paper <A4\|Letter>` |  |
| `--title` | print the note's name as a title, or not |
| `--out <FILE>` | where to write; the extension picks PDF, PNG or HTML |
| `--pdf` | the kind, when --out is left out (default PDF, written beside the vault, kept out of git) |
| `--check` | write nothing; report names the players aren't meant to see yet, missing pictures |

Needs Chrome or Edge for PDF and PNG. The players' part is the "For the players" callout.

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
