---
components: [command]
status: done
summary: "Change a note's date"
area: "[[The command line]]"
plugin: "[[Timeline plugin]]"
usage: "lorewright date <command>"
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
`lorewright date <command>`

### date set

`lorewright date set <note> <date> [--end]`

Set a note's date (or with --end, when it ended).

| Argument | What |
|---|---|
| `<note>` | The note |
| `<date>` | The date in the world's form (`2A 450`, `c. 450`, `after [[Event]]`) |
| `--end` | Set when it ended instead |

Writes back to the field the date came from where it can, else `date` / `end`

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright date set "The Drowning" "212 Stormgate 15"
lorewright date set "The Drowning" "212 Stormgate 16" --end
```

## Notes

See [[Dates]].
