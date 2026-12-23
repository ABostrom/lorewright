---
components: [command]
status: done
summary: "Find notes"
area: "[[The command line]]"
usage: "lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--count-by <field>] [--sort <field>] [--names] [--limit <n>]"
group: find
writes: "no"
in_app: "[[Content Browser]]"
see_also:
  - "[[Queries]]"
---
# lorewright query

Find notes. `Character && house == [[House Vey]] && age > 16`.

## Usage

%% help: start %%
`lorewright query [<expr>] [--view <name>] [--select <a,b>] [--count] [--count-by <field>] [--sort <field>] [--names] [--limit <n>]`

| Argument | What |
|---|---|
| `<expr>` | The query. Leave it out with --view, or for every note with --sort, --count-by and the like |
| `--view <name>` | Run a saved view instead (by name) |
| `--select <a,b>` | Comma-separated fields to print for each match |
| `--count` | Print only how many match |
| `--count-by <field>` | Print how many of the matches have each value of this field, the commonest first |
| `--sort <field>` | Sort by this field (-field: largest first). Numbers sort as numbers |
| `--names` | Only names: the text is that already, so this is for a plain list with --json |
| `--limit <n>` | At most this many matches (0: all) (default 0) |

`Character && house == [[House Vey]] && age > 16`.

Besides their fields, every note has `name`, `path`, `traits`, `tags`, `body`, `links` (in its text), `links_to` (in its text and fields) and `links_in` (how many notes link to it), and `linked_from == [[Millford]]` finds what a note links to. `house.seat == [[Millford]]` asks the note that `house` links to. A trait, field or note that isn't there is said on stderr.
%% help: end %%

## Examples

```
lorewright query 'settlement && size >= town' --select province,size
lorewright query 'character && spouse == ""' --count
lorewright query --view "Towns" --limit 10
```

## Notes

See [[Queries]].
