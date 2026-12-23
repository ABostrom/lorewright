---
components: [command]
status: done
summary: "List the vault's handout notes, and with --export write each one"
area: "[[The command line]]"
plugin: "[[Handout plugin]]"
usage: "lorewright handouts [--campaign <c>] [--from <note>] [--export <kind>]"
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
`lorewright handouts [--campaign <c>] [--from <note>] [--export <kind>]`

| Argument | What |
|---|---|
| `--campaign <c>` | Only this campaign's handouts |
| `--from <note>` | Only the handouts this note (a session) links to |
| `--export <kind>` | Also write each one, to exports/handouts/ |

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright handouts
lorewright handouts --campaign "The Broken Wall" --export png
lorewright handouts --from "Session 2" --export pdf
```

## Notes

See [[Print handouts for a session]].
