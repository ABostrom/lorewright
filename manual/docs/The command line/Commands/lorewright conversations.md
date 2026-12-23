---
components: [command]
status: done
summary: "The vault's conversations, and who is in them"
area: "[[The command line]]"
plugin: "[[Conversations]]"
usage: "lorewright conversations [--with <who>]"
group: knowledge
writes: "no"
---
# lorewright conversations

The vault's conversations, and who is in them.

## Usage

%% help: start %%
`lorewright conversations [--with <who>]`

| Argument | What |
|---|---|
| `--with <who>` | Only those this person or group is in |
%% help: end %%

## Examples

```
lorewright plugins --on conversations
lorewright conversations
lorewright conversations --with "Tobias Quill" --json
```

## Notes

Part of the [[Conversations]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
