---
components: [concept]
status: done
summary: "> [!note] callouts and %% comments %%, and which ones the public never sees"
area: "[[Writing notes]]"
see_also:
  - "[[Hiding from the public]]"
  - "[[Claims and truth]]"
---
# Callouts and comments

## In short

Obsidian's callouts (`> [!note] Title`) and comments (`%% like this %%`) work as in Obsidian.
Some have a meaning of their own in Lorewright.

## Details

| Written | Meaning |
|---|---|
| `%% ... %%` | a comment: never shown on the website, in exports or in handouts |
| `> [!note] Behind the screen` | GM-only: left off the public website, public exports and handouts |
| `> [!note] For the players` | in a handout note, where the printed page starts ([[Handouts]]) |
| `> [!truth] ...` | a true claim, secret unless it says `secret:: false` ([[Claims and truth]]) |
| `> [!claim] ...`, `> [!account] ...` | a claim with its truth and holders, another telling ([[Claims and truth]]) |
| `%% map: start %%` ... `%% map: end %%` | the place map block `lorewright build` writes; don't edit it ([[Place maps]]) |

Inside a callout, `key:: value` lines are fields of the callout (the knowledge format uses them).

## Examples

```markdown
> [!note] Behind the screen
> The ferryman is the cult's lookout.
```
