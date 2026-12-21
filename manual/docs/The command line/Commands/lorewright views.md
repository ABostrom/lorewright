---
components: [command]
status: done
summary: "Saved views: named queries kept with the vault in .lorewright/queries.toml"
area: "[[The command line]]"
usage: "lorewright views <COMMAND>"
group: find
writes: "yes"
in_app: "[[Content Browser]]"
see_also:
  - "[[Saved views]]"
---
# lorewright views

Saved views: named queries kept with the vault in .lorewright/queries.toml.

## Usage

%% help: start %%
```text
Saved views: named queries kept with the vault in .lorewright/queries.toml

Usage: lorewright views [OPTIONS] <COMMAND>

Commands:
  list  Every saved view and its query
  run   The notes a saved view finds, in the view's order
  save  Save a query as a view (replaces a view of the same name)
  rm    Delete a saved view
  help  Print this message or the help of the given subcommand(s)

Options:
```
%% help: end %%

## Examples

```
lorewright views list
lorewright views run "Towns" --select province,size
lorewright views save "Towns" 'settlement && size >= town'
lorewright views rm "Towns"
```

## Notes

See [[Saved views]].
