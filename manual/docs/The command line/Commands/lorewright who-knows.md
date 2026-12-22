---
components: [command]
status: done
summary: "Every holder's stance on one claim"
area: "[[The command line]]"
plugin: "[[Knowledge]]"
usage: "lorewright who-knows <Note#^id>"
group: knowledge
writes: "no"
in_app: "[[Claims panel]]"
see_also:
  - "[[Claims and truth]]"
---
# lorewright who-knows

Every holder's stance on one claim.

## Usage

%% help: start %%
`lorewright who-knows <Note#^id>`

| Argument | What |
|---|---|
| `<Note#^id>` | one claim, by its note and block id |

Every stance on the claim, then who holds it through their groups.
%% help: end %%

## Examples

```
lorewright who-knows "The Drowning#^gate-rotten"
```

## Notes

See [[Claims and truth]].
