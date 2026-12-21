---
components: [concept]
status: done
summary: What the public website, public exports and handouts leave out
area: "[[Sharing and publishing]]"
see_also:
  - "[[Callouts and comments]]"
  - "[[Claims and truth]]"
covers:
  - crates/site/src/**
  - crates/plugins/export/src/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Hiding from the public

## In short

One set of rules, used by `lorewright site --public`, `lorewright export --audience public` (the
default) and handouts.

## Details

Left out:

- every note under `Story/`, and any note with `publish: false`;
- callouts titled "Behind the screen", and `%% comments %%`;
- `[!truth]` callouts unless they say `secret:: false`;
- the `key:: value` lines of `[!claim]` and `[!account]` callouts (the words stay; who lies about
  them doesn't);
- claims and handout buttons altogether, and map places, family ties and links that lead to hidden
  notes.

A link to a hidden note becomes plain text, and a field that points at one loses that item, so
nothing public ever names a hidden note.
