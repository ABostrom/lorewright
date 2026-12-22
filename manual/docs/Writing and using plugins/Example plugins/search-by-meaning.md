---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: Finds a half-remembered note from a description in your own words
plugin_id: search-by-meaning
folder: plugins/search-by-meaning
brings:
  - command recall
  - panel Recall
covers:
  - plugins/search-by-meaning/**
verified_at: aa2063151a2c55567468b18ee08242267dd25d57
---
# search-by-meaning

## What it does

`lorewright recall <what you remember>` lists the notes nearest in meaning, best first, whether or not
they use the same words. The **Recall** panel does the same as you type, and with its box empty lists the
notes most like the open one. The language model is inside the package, so it works offline.

The answers are best guesses. For every line with a word in it, use `lorewright find`.

An optional extra: it doesn't come with Lorewright, and is got from the [[Plugin catalogue]].

## Trying it

```
lorewright package get search-by-meaning
lorewright plugins --on search-by-meaning
lorewright recall "the traitor who betrayed the king"
```
