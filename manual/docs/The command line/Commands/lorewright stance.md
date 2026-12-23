---
components: [command]
status: done
summary: "Write what somebody holds of a claim"
area: "[[The command line]]"
plugin: "[[Who knows what]]"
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
| `<stance>` | What they hold. `misleads` is telling something true to mislead, `unaware` has never heard it whatever their group teaches, and `nothing` takes out what is written, so their group's belief is theirs again |

It goes where it is written already, on the claim or on their own note, and a new one goes on the claim

*It changes the vault.*
%% help: end %%

## Examples

```
lorewright plugins --on beliefs
lorewright stance "Wren Marrin" "The Drowning#^gate-rotten" doubts
lorewright stance "Linnet Quill" "The Drowning#^gate-rotten" unaware --dry-run
```

## Notes

Part of the [[Who knows what]] plugin, which is off until a vault switches it on. Global flags: [[Command line basics]].
