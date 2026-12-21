---
components: [command]
status: done
summary: "Add or drop traits"
area: "[[The command line]]"
usage: "lorewright retype [<note>] [--add <a,b>] [--drop <a,b>] [--where <query>]"
group: change
writes: "yes"
in_app: "[[Details]]"
see_also:
  - "[[Traits]]"
  - "[[Add a trait to many notes]]"
---
# lorewright retype

Add or drop traits.

## Usage

%% help: start %%
`lorewright retype [<note>] [--add <a,b>] [--drop <a,b>] [--where <query>]`

| Argument | What |
|---|---|
| `<note>` | The note (leave it out with --where) |
| `--add <a,b>` | Comma-separated traits to add (their empty fields come with them) |
| `--drop <a,b>` | Comma-separated traits to drop |
| `--where <query>` | Every note this query matches |

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright retype Ashwick --add landmark
lorewright retype --where 'feature && kind contains forest' --add region
```

## Notes

See [[Traits]], [[Add a trait to many notes]].
