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
  - crates/exchange/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Hiding from the public

## In short

One set of rules, used by `lorewright site --public`, `lorewright export --audience public` (the
default) and handouts.

## Details

Left out:

- every note under `Story/`, and any note with `publish: false`;
- callouts and sections titled "Behind the screen" (`## Behind the Screen` and everything under it,
  down to the next heading of its level);
- `%% comments %%` and HTML comments (`<!-- like this -->`), but not one shown as an example in code;
- `[!truth]` callouts unless they say `secret:: false`, and any claim marked `secret:: true`;
- the `key:: value` lines of `[!claim]` and `[!account]` callouts (the words stay; who lies about
  them doesn't);
- claims and handout buttons altogether, and map places, family ties and links that lead to hidden
  notes.

A link to a hidden note becomes plain text, and a field that points at one loses that item, so no
link or field gives a hidden note away. A name you type as plain words stays. What only a
comment holds, a link or a `#tag`, counts for nothing in public.

## Who decides

The site, exports and handouts don't know any of this markup themselves. Each plugin says which
lines of a note an audience mustn't read, and the core cuts them the same way everywhere. There are
three audiences, least trusted first: the public, the players, the GM. A line hidden from the
players is hidden from the public too.

| Plugin | Hides |
|---|---|
| [[GM notes]] | "Behind the screen" sections and callouts, from the players |
| [[Knowledge]] | secret `[!truth]` callouts whole, and the stance lines of claims and accounts |

While one of these is switched off, its marks mean nothing, so `lorewright site --public`, a public
export and a handout are refused rather than let a secret out. `--allow-unhidden` makes them anyway,
for a vault that has no secrets of that kind. A new plugin can hide its own markup
the same way ([[Write a plugin in Rust]]).
