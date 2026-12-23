---
components: [command]
status: done
summary: "Set a field (lists take several values)"
area: "[[The command line]]"
usage: "lorewright set <note> <field> <values>... | lorewright set <field> <values>... --where <query>"
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Fields]]"
  - "[[Two-way links]]"
---
# lorewright set

Set a field (lists take several values). Two-way links are kept in step. `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`.

## Usage

%% help: start %%
`lorewright set <note> <field> <values>... | lorewright set <field> <values>... --where <query>`

| Argument | What |
|---|---|
| `<args>...` | `<note> <field> <values...>`, or `<field> <values...>` with --where |
| `--where <query>` | Every note this query matches (then leave out the note) |

Two-way links are kept in step. `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright set Ashwick size village
lorewright set Ashwick province Greyfen
lorewright set controlled_by Tidewardens --where 'settlement && province == [[Greyfen]]'
```

## Notes

See [[Fields]], [[Two-way links]].
