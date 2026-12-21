---
components: [command]
status: done
summary: "Make a note from its traits' templates"
area: "[[The command line]]"
usage: "lorewright new <TRAITS> <NAME>"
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
```text
Make a note from its traits' templates. `new settlement "Ashford" --in Places --set province=Greyvale`

Usage: lorewright new [OPTIONS] <TRAITS> <NAME>

Arguments:
  <TRAITS>  Comma-separated traits; the first decides the template's body
  <NAME>    

Options:
      --in <FOLDER>    Folder under docs/. Without it (or --from), where notes of its first trait mostly live [default: ""]
      --set <SETS>...  field=value, one or more (`--set race=Leonin house="House Medani"`); lists split on ';'
      --from <FROM>    Make it in the context of this note: a character from a house gets the house and affiliation, a settlement from a region gets the province and continent, and the folder is where that kind of note already lives nearest it
```
%% help: end %%

## Examples

```
lorewright new settlement Ashwick
lorewright new settlement Ashwick --from Vasir
lorewright new character "Ammon Vey" --in People --set role=head age=40
```

## Notes

See [[New note dialog]], [[Traits]].
