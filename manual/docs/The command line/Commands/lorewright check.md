---
components: [command]
status: done
summary: "Check notes against the trait schemas"
area: "[[The command line]]"
usage: "lorewright check [--summary] [--only <path>] [--profile]"
group: check
writes: "no"
see_also:
  - "[[The checker]]"
  - "[[Keep a vault clean]]"
---
# lorewright check

Check notes against the trait schemas.

## Usage

%% help: start %%
`lorewright check [--summary] [--only <path>] [--profile]`

| Argument | What |
|---|---|
| `--summary` | Counts only |
| `--only <path>` | Only findings whose path contains this text |
| `--profile` | Time loading the vault and each rule, slowest first, instead of listing findings |
%% help: end %%

## Examples

```
lorewright check --summary
lorewright check --only "Places/Greyfen"
lorewright check --json
lorewright check --profile
```

## Notes

See [[The checker]], [[Keep a vault clean]].
