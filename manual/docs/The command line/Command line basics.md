---
components: [concept]
status: done
summary: Where it runs, the global flags, and what every changing command has in common
area: "[[The command line]]"
see_also:
  - "[[Plans]]"
  - "[[Transactions]]"
---
# Command line basics

## In short

Run it from the vault's folder, or pass `--root <folder>`. `lorewright --help` lists every
command, the plugins' and extensions' included; `lorewright <command> --help` explains one.

## Details

**Global flags**

| Flag | Does |
|---|---|
| `--root <folder>` | the vault (default: the current folder) |
| `--json` | answers as JSON, for scripts and agents |
| `--dry-run` | print the diff of what would change, write nothing |
| `--force` | write even if the checker would report more errors |
| `-q` | essentials only |

**Changing commands** (`set`, `add`, `remove`, `rename`, `move`, `new`, `retype`, `write`, `apply`,
`fix`, `build`, `gen --lock`...):

- are one transaction each: checked, written in one go or not at all, journalled
  ([[Transactions]]);
- keep two-way links in step and bump `updated:`;
- take `--where '<query>'` in place of a note where it makes sense, acting on every match as one
  change;
- refuse unknown fields (a typo) unless `--force`, and suggest the name you probably meant;
- can be undone with `lorewright undo`, or Ctrl Alt Z in the app.

**Names**: a note is named by its name (case doesn't matter). A name that matches
nothing gets a did-you-mean.

## Examples

```
lorewright --root ../Renascitur check --summary
lorewright get "Lion's Rest" --fields province,size --json
lorewright set "Lion's Rest" size city --dry-run
```
