---
components: [command]
status: done
summary: "The vault's handout notes (or a campaign's, or the ones a session links to), and write them all"
area: "[[The command line]]"
plugin: "[[Handout plugin]]"
usage: "lorewright handouts [--campaign C] [--from NOTE] [--export pdf|png|html]"
group: share
writes: "yes"
in_app: "[[Handout panel]]"
see_also:
  - "[[Print handouts for a session]]"
---
# lorewright handouts

The vault's handout notes (or a campaign's, or the ones a session links to), and write them all.

## Usage

%% help: start %%
`lorewright handouts [--campaign C] [--from NOTE] [--export pdf|png|html]`

| Argument | What |
|---|---|
| `--campaign <C>` | only this campaign's handouts |
| `--from <NOTE>` | only the handouts this note (a session) links to |
| `--export <pdf\|png\|html>` | also write each one |

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright handouts
lorewright handouts --campaign Zahirah --export png
lorewright handouts --from "Session 2" --export pdf
```

## Notes

See [[Print handouts for a session]].
