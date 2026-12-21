---
components: [command]
status: done
summary: "Set a field (lists take several values)"
area: "[[The command line]]"
usage: "lorewright set <ARGS>..."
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
```text
Set a field (lists take several values). Two-way links are kept in step. `set <note> <field> <values...>`, or `set <field> <values...> --where <query>`

Usage: lorewright set [OPTIONS] <ARGS>...

Arguments:
  <ARGS>...  

Options:
      --where <WHERE>  Every note this query matches (then leave out the note)
```
%% help: end %%

## Examples

```
lorewright set Ashwick size village
lorewright set Ashwick province Vasir
lorewright set continent Pyrosia --where 'settlement && province == [[Vasir]]'
```

## Notes

See [[Fields]], [[Two-way links]].
