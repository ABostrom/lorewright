---
components: [command]
status: done
summary: "Check notes against the trait schemas"
area: "[[The command line]]"
usage: "lorewright check"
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
```text
Check notes against the trait schemas

Usage: lorewright check [OPTIONS]

Options:
      --summary      Counts only
      --only <ONLY>  Only findings whose path contains this text [default: ""]
      --profile      Time loading the vault and each rule, slowest first, instead of listing findings
```
%% help: end %%

## Examples

```
lorewright check --summary
lorewright check --only "Places/Vasir"
lorewright check --json
lorewright check --profile
```

## Notes

See [[The checker]], [[Keep a vault clean]].
