---
components: [command]
status: done
summary: "Change a note's date"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright date <COMMAND>"
group: time
writes: "yes"
in_app: "[[Timeline]]"
see_also:
  - "[[Dates]]"
---
# lorewright date

Change a note's date.

## Usage

%% help: start %%
```text
Change a note's date

Usage: lorewright date [OPTIONS] <COMMAND>

Commands:
  set   Set a note's date (or with --end, when it ended). Writes back to the field the date came from where it can, else `date` / `end`
  help  Print this message or the help of the given subcommand(s)

Options:
```
%% help: end %%

## Examples

```
lorewright date set "The Sundering" "2A 450"
lorewright date set "The Sundering" "2A 452" --end
```

## Notes

See [[Dates]].
