---
components: [area]
status: done
summary: What the checker reports, every rule, and how to fix findings
order: 5
pages:
  - "[[Fix vault problems]]"
  - "[[Problems]]"
  - "[[Rules file]]"
  - "[[Continuity file]]"
  - "[[Alias clash]]"
  - "[[Broken link in a field]]"
  - "[[Broken link in the text]]"
  - "[[Broken link to a heading]]"
  - "[[Hidden field]]"
  - "[[Cause after effect]]"
  - "[[Custom date rule]]"
  - "[[Duplicate name]]"
  - "[[End before start]]"
  - "[[Family dates]]"
  - "[[File name]]"
  - "[[Holder dates]]"
  - "[[Living status]]"
  - "[[Mixed stance]]"
  - "[[No components]]"
  - "[[No overlap]]"
  - "[[One-way link]]"
  - "[[Outside its event]]"
  - "[[Participant dates]]"
  - "[[Self link]]"
  - "[[Stale map pin]]"
  - "[[Two holders at once]]"
  - "[[Two places at once]]"
  - "[[Unknown claim]]"
  - "[[Unknown component]]"
  - "[[Unknown truth]]"
  - "[[Wrong era]]"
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

[[Fix vault problems]], in the [[Problems]] panel or on the command line. The rules: [[File name]], [[No components]], [[Unknown component]],
[[Duplicate name]], [[Wrong target]], [[One-way link]], [[Broken link in a field]],
[[Broken link in the text]], [[Broken link to a heading]], [[Hidden field]], [[Alias clash]], [[Self link]], [[Stale map pin]],
[[Unknown truth]], [[Mixed stance]], [[Unknown claim]]. The [[Continuity]] plugin, off by default, adds rules for dates
that contradict each other.
