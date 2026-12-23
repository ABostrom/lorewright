---
components: [area]
status: done
summary: What the checker reports, every rule, and how to fix findings
order: 5
pages:
  - "[[Keep a vault clean]]"
  - "[[Problems]]"
  - "[[Rules file]]"
  - "[[Alias clash]]"
  - "[[Broken link in a field]]"
  - "[[Broken link in the text]]"
  - "[[Broken link to a heading]]"
  - "[[Duplicate name]]"
  - "[[File name]]"
  - "[[Mixed stance]]"
  - "[[No components]]"
  - "[[One-way link]]"
  - "[[Self link]]"
  - "[[Stale map pin]]"
  - "[[Unknown claim]]"
  - "[[Unknown component]]"
  - "[[Unknown truth]]"
  - "[[Wrong target]]"
---
# The checker

## Overview

The checker reads the whole vault and reports what is wrong or unfinished: broken links, links to
the wrong kind of note, links that only go one way, two notes with one name. It runs:

- **live in the app**, after every save: the bottom bar's problem count, the [[Problems]] panel it opens,
  and each note's own in [[Details]];
- **as a gate on every change**: a change that would add errors is refused ([[Transactions]]);
- **on the command line**: `lorewright check` ([[lorewright check]]), with fixes from `lorewright fix`
  ([[lorewright fix]]);
- **on GitHub**, if the vault's workflow runs it.

The core runs the rules but has none of its own. The ones that keep a vault sound come from the
[[Vault rules]] plugin, first in every report; other plugins add their own. A vault
sets how loud each one is ([[Rules file]]). Errors block; warnings never do,
and their rules never hold up a change: only a check runs them.

## Start here

[[Keep a vault clean]], in the [[Problems]] panel or on the command line. The rules: [[File name]], [[No components]], [[Unknown component]],
[[Duplicate name]], [[Wrong target]], [[One-way link]], [[Broken link in a field]],
[[Broken link in the text]], [[Broken link to a heading]], [[Alias clash]], [[Self link]], [[Stale map pin]],
[[Unknown truth]], [[Mixed stance]], [[Unknown claim]].
