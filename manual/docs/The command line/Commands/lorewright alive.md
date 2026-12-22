---
components: [command]
status: done
summary: "Who was alive at a date (or during a note's span)"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright alive <date> [--where <query>]"
group: time
writes: "no"
in_app: "[[Timeline]]"
see_also:
  - "[[Dates]]"
---
# lorewright alive

Who was alive at a date (or during a note's span).

## Usage

%% help: start %%
`lorewright alive <date> [--where <query>]`

| Argument | What |
|---|---|
| `<date>` | A date (`2A 450`) or a note, for its span |
| `--where <query>` | Only people this query matches |
%% help: end %%

## Examples

```
lorewright alive 212
lorewright alive "The Drowning" --where 'affiliation contains [[Tidewardens]]'
```

## Notes

See [[Dates]].
