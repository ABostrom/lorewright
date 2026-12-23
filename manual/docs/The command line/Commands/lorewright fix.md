---
components: [command]
status: done
summary: "Mend checker findings by id (from check --json): fix one-way-link:3f9a2c1b uses its first fix, fix one-way-link:3f9a2c1b=unlist picks one, and =write-it:settlement answers what a fix asks"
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
| `<ids>...` | Finding ids from `check --json`, each optionally `=<fix>` (one of the `fixes` it lists) |
| `--all` | Every finding with a sure answer |

`--all` mends every finding with a sure answer and leaves the ones where the fix is a guess. With --dry-run, shows the diff only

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
