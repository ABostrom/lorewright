---
components: [command]
status: done
summary: "Remove items from a list field (or clear a scalar)"
area: "[[The command line]]"
usage: "lorewright remove <note> <field> [<items>...] | lorewright remove <field> [<items>...] --where <query>"
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Fields]]"
---
# lorewright remove

Remove items from a list field (or clear a scalar). Like `add`.

## Usage

%% help: start %%
`lorewright remove <note> <field> [<items>...] | lorewright remove <field> [<items>...] --where <query>`

| Argument | What |
|---|---|
| `<args>...` | `<note> <field> [<items...>]` (no items clears the field), or the same without the note with --where |
| `--where <query>` | Every note this query matches (then leave out the note) |

Like `add`

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright remove "Salt Company" leadership "Linnet Quill"
lorewright remove tags draft --where 'status == canon'
```

## Notes

See [[Fields]].
