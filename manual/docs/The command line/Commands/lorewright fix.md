---
components: [command]
status: done
summary: "Mend checker findings by id (from check --json): fix one-way-link:3f9a2c1b uses its first fixer, fix one-way-link:3f9a2c1b=unlist picks one"
area: "[[The command line]]"
usage: "lorewright fix [<ids>...] [--all]"
group: check
writes: "yes"
see_also:
  - "[[One-way link]]"
  - "[[Keep a vault clean]]"
---
# lorewright fix

Mend checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first fixer, `fix one-way-link:3f9a2c1b=unlist` picks one. `--all` mends every finding that has a fixer, with its first. With --dry-run, shows the diff only.

## Usage

%% help: start %%
`lorewright fix [<ids>...] [--all]`

| Argument | What |
|---|---|
| `<ids>...` | Finding ids from `check --json`, each optionally `=<fixer>` (a fix or an action the finding names) |
| `--all` | Every finding that has a fixer, with its first |

`--all` mends every finding that has a fixer, with its first, leaving out fixes that are only a guess. With --dry-run, shows the diff only

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright fix --all --dry-run
lorewright fix --all
lorewright fix one-way-link:3f9a2c1b=unlist
```

## Notes

See [[One-way link]], [[Keep a vault clean]].
