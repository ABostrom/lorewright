---
components: [command]
status: done
summary: "Notes that name this one (or an alias) in plain text without linking it"
area: "[[The command line]]"
usage: "lorewright mentions [<note>] [--all] [--first] [--link] [--limit <n>]"
group: find
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Link unlinked mentions]]"
---
# lorewright mentions

Notes that name this one (or an alias) in plain text without linking it.

## Usage

%% help: start %%
`lorewright mentions [<note>] [--all] [--first] [--link] [--limit <n>]`

| Argument | What |
|---|---|
| `<note>` | The note whose name to look for (leave out with --all) |
| `--all` | Every note in the vault, counted: how often each is named without a link. Counts only mentions written with a capital, so a note called Nature isn't credited with "nature" |
| `--first` | Only the first mention in each note, written with a capital, and only in notes that don't link it anywhere yet (the wiki habit: link a name the first time a note uses it) |
| `--link` | Turn every mention listed into a link |
| `--limit <n>` | How many to list (default 50) |

With --all, every note named somewhere without a link, most-mentioned first: the links still to make

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright mentions "Saffron River"
lorewright mentions "Saffron River" --link
```

## Notes

See [[Link unlinked mentions]].
