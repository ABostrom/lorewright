---
components: [command]
status: done
summary: "Characters' titles (\"Reeve of Old Ashstead\"); without a note, every character with a role"
area: "[[The command line]]"
plugin: "[[Roles]]"
usage: "lorewright titles [note]"
group: ties
writes: "no"
see_also:
  - "[[Roles and titles]]"
---
# lorewright titles

Characters' titles ("Reeve of Old Ashstead"); without a note, every character with a role.

## Usage

%% help: start %%
`lorewright titles [note]`

| Argument | What |
|---|---|
| `<note>` | a character; leave it out for every character with a role |

How each role reads in its culture ("Reeve of Old Ashstead"), from role, role_of and the vault's .lorewright/roles.toml.
%% help: end %%

## Examples

```
lorewright titles
lorewright titles "Ammon Vey"
```

## Notes

See [[Roles and titles]].
