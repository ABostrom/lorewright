---
components: [command]
status: done
summary: "Saved views: named queries kept with the vault in .lorewright/queries.toml"
area: "[[The command line]]"
usage: "lorewright views <command>"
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
`lorewright views <command>`

### views list

`lorewright views list`

Every saved view and its query.

### views rm

`lorewright views rm <name>`

Delete a saved view.

| Argument | What |
|---|---|
| `<name>` | The view's name |

*It changes the vault.*

### views run

`lorewright views run <name> [--select <a,b>] [--limit <n>]`

The notes a saved view finds, in the view's order.

| Argument | What |
|---|---|
| `<name>` | The view's name |
| `--select <a,b>` | Comma-separated fields to print for each match |
| `--limit <n>` | At most this many (0: all) (default 0) |

### views save

`lorewright views save <name> <query>`

Save a query as a view (replaces a view of the same name).

| Argument | What |
|---|---|
| `<name>` | The view's name |
| `<query>` | The query (`lorewright query --help`) |

*It changes the vault.*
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
