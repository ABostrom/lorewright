---
components: [command]
status: done
summary: "The note as that holder would read it"
area: "[[The command line]]"
plugin: "[[Knowledge]]"
usage: "lorewright view-as <holder> <note>"
group: knowledge
writes: "no"
in_app: "[[Claims panel]]"
see_also:
  - "[[Keep secrets with claims]]"
---
# lorewright view-as

The note as that holder would read it.

## Usage

%% help: start %%
`lorewright view-as <holder> <note>`

| Argument | What |
|---|---|
| `<holder>` | a person or group |
| `<note>` | the note to read |

The note as the holder would read it: claims they hold as plain text, secrets and claims they've never heard left out, accounts they believe told their way.
%% help: end %%

## Examples

```
lorewright view-as "Salt Company" "The Drowning"
```

## Notes

See [[Keep secrets with claims]].
