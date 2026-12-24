---
components: [command]
status: done
summary: "Make a note from its traits' templates"
area: "[[The command line]]"
usage: "lorewright new <traits> <name> [--in <folder>] [--set <field=value>] [--from <note>] [--all-fields]"
group: change
writes: "yes"
in_app: "[[New note dialog]]"
see_also:
  - "[[New note dialog]]"
  - "[[Traits]]"
---
# lorewright new

Make a note from its traits' templates. `new settlement "Ashford" --in Places --set province=Greyvale`.

## Usage

%% help: start %%
`lorewright new <traits> <name> [--in <folder>] [--set <field=value>] [--from <note>] [--all-fields]`

| Argument | What |
|---|---|
| `<traits>` | Comma-separated traits; the first decides the template's body |
| `<name>` | The new note's name |
| `--in <folder>` | Folder under docs/. Without it (or --from), where notes of its first trait mostly live |
| `--set <field=value>` | field=value, one or more (`--set size=village province="The High Downs"`); lists split on ';' |
| `--from <note>` | Make it in the context of this note: a character from a house gets the house and affiliation, a settlement from a region gets the province and continent, and the folder is where that kind of note already lives nearest it |
| `--all-fields` | Write every field its traits have, the ones with no value too (`harbour: ''`) |

`new settlement "Ashford" --in Places --set province=Greyvale`

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright new settlement Ashwick
lorewright new settlement Millford --from Greyfen
lorewright new character "Aldric Vey" --in People --set role=head age=40
```

## Notes

See [[New note dialog]], [[Traits]].
