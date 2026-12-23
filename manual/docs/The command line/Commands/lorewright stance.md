---
components: [command]
status: done
summary: "Set a person's or group's stance on a claim"
area: "[[The command line]]"
plugin: "[[Beliefs]]"
usage: "lorewright stance <who> <claim> <stance>"
group: knowledge
writes: "yes"
---
# lorewright stance

Write what somebody holds of a claim.

## Usage

%% help: start %%
`lorewright stance <who> <claim> <stance>`

| Argument | What |
|---|---|
| `<who>` | A person or a group |
| `<claim>` | The claim, by its note and block id, or a claim note's name |
| `<stance>` | The stance. `misleads` tells something true to deceive, `unaware` overrides what their group teaches, and `nothing` removes the stance |

An existing stance is changed where it is written, on the claim or on their own note. A new one is written on the claim

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins --on beliefs
lorewright stance "Wren Marrin" "The Drowning#^gate-rotten" doubts
lorewright stance "Linnet Quill" "The Drowning#^gate-rotten" unaware --dry-run
```

## Notes

Part of the [[Beliefs]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
