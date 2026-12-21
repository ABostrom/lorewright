---
components: [command]
status: done
summary: "Add items to a list field"
area: "[[The command line]]"
usage: "lorewright add <note> <field> <items>... | lorewright add <field> <items>... --where <query>"
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Fields]]"
---
# lorewright add

Add items to a list field. `add <note> <field> <items...>` or with --where.

## Usage

%% help: start %%
`lorewright add <note> <field> <items>... | lorewright add <field> <items>... --where <query>`

| Argument | What |
|---|---|
| `<args>...` | `<note> <field> <items...>`, or `<field> <items...>` with --where |
| `--where <query>` | Every note this query matches (then leave out the note) |

`add <note> <field> <items...>` or with --where

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright add "House Orien" members "Ammon Vey"
lorewright add tags reviewed --where 'waterway && continent == [[Pyrosia]]'
```

## Notes

See [[Fields]].
