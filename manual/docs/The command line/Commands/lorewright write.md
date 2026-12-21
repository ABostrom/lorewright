---
components: [command]
status: done
summary: "Write a note's text: one section (--section Description, sub-sections included), or the whole body with --whole"
area: "[[The command line]]"
usage: "lorewright write <note> [<text>] [--section <heading>] [--append] [--whole]"
group: change
writes: "yes"
in_app: "[[Note editor]]"
see_also:
  - "[[Sections]]"
---
# lorewright write

Write a note's text: one section (`--section Description`, sub-sections included), or the whole body with --whole. The text is the last argument, or stdin when it is `-` or left out. --append adds to the end instead of replacing. A section the note lacks is added at the end.

## Usage

%% help: start %%
`lorewright write <note> [<text>] [--section <heading>] [--append] [--whole]`

| Argument | What |
|---|---|
| `<note>` | The note to write in |
| `--section <heading>` | The heading whose section to write (its words, with or without the #s) |
| `--append` | Add to the end of the section (or body) instead of replacing it |
| `--whole` | Replace the whole body (needed without --section, unless --append) |
| `<text>` | The text (Markdown). `-` or left out: read it from stdin |

The text is the last argument, or stdin when it is `-` or left out. --append adds to the end instead of replacing. A section the note lacks is added at the end

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright write Ashwick --section History "Built where the old ford was."
lorewright write Ashwick --section History --append "Flooded in 2A 412."
cat body.md | lorewright write Ashwick --whole -
```

## Notes

See [[Sections]].
