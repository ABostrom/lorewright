---
components: [command]
status: done
summary: "Mend checker findings by id (from check --json): fix one-way-link:3f9a2c1b uses its first fixer, fix one-way-link:3f9a2c1b=unlist picks one"
area: "[[The command line]]"
usage: "lorewright fix [IDS]..."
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
```text
Mend checker findings by id (from `check --json`): `fix one-way-link:3f9a2c1b` uses its first fixer, `fix one-way-link:3f9a2c1b=unlist` picks one. `--all` mends every finding that has a fixer, with its first. With --dry-run, shows the diff only

Usage: lorewright fix [OPTIONS] [IDS]...

Arguments:
  [IDS]...  

Options:
      --all
```
%% help: end %%

## Examples

```
lorewright fix --all --dry-run
lorewright fix --all
lorewright fix one-way-link:3f9a2c1b=unlist
```

## Notes

See [[One-way link]], [[Keep a vault clean]].
