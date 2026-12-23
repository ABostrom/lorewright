---
components: [panel]
status: done
summary: Everything the checker found, with a button on what can be mended
area: "[[The checker]]"
opens_with: the problem count in the bottom bar, or Ctrl Shift M
dock: right
on_web: "no"
commands:
  - "[[lorewright check]]"
  - "[[lorewright fix]]"
covers:
  - crates/app/src/problems.rs
---
# Problems

## What it shows

Every problem in the vault, under the rule that found it ([[The checker]]). A red dot is an error, a
yellow one a warning. Click a rule to fold it away, and a problem to open its note.

## Using it

1. Press the button beside a problem: **Fix…** when there is one way to mend it, **Choose a fix…**
   when there are several. **Fix by hand** means Lorewright can't tell what was meant.
2. Pick one. The lines it changes show below, red for what goes and green for what comes, in every
   note it touches. Nothing is picked beforehand where it would be a guess.
3. **Make this change** writes exactly that. **Undo** takes it back, as does **Ctrl Alt Z**.

A link to a note that isn't written yet can make the note. When the kind isn't clear from the field,
**Choose its kind…** asks.

**Fix those…** at the top does every problem that has one sure answer, as one change with one undo. It
shows them all first. The rest wait for you.

Plugins offer fixes for what their own rules find, and they show here too. The same fixes run on the
command line: [[lorewright fix]].
