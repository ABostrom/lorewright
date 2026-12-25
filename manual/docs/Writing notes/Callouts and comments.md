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

Callouts (`> [!note] Title`), folding ones included, and comments (`%% like this %%`) work as in other Markdown apps.
Some have a meaning of their own in Lorewright.

## Details

| Written | Meaning |
|---|---|
| `%% ... %%` | a comment: never shown on the website, in exports or in handouts |
| `<!-- ... -->` | an HTML comment: left off the public website, public exports and handouts, page source included |
| `> [!note] Behind the screen`, `## Behind the Screen` | GM-only: left off the public website, public exports and handouts ([[GM notes]]) |
| `> [!note] For the players` | in a handout note, where the printed page starts ([[Handouts]]) |
| `> [!truth] ...` | a true claim, secret unless it says `secret:: false` ([[Claims and truth]]) |
| `> [!claim] ...`, `> [!account] ...` | a claim with its truth and holders, another telling ([[Claims and truth]]) |
| `%% map: start %%` ... `%% map: end %%` | the place map block `lorewright build` writes; don't edit it ([[Place maps]]) |

The preview draws a callout as a box with an icon, in the colour of its type. With a `-` after the
type (`> [!tip]- Title`) it starts folded, and with a `+` it starts open; click the title to fold or
open it. That lasts until you go to another note and never changes the file. A callout inside a
list or another callout shows a bold title instead of a box, with a small arrow if it folds.

Inside a callout, `key:: value` lines are fields of the callout (the knowledge format uses them).

The editor colours a callout type a plugin gives meaning to in that plugin's colour.
[[lorewright callouts]] lists those types, and `lorewright callouts --css` prints a CSS
snippet that colours them in other Markdown apps that take one.

## Examples

```markdown
> [!note] Behind the screen
> The ferryman is the cult's lookout.
```
