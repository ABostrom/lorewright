---
components: [extension]
status: done
area: "[[Plugins and extensions]]"
summary: Two checks on a note's status, and a stubs command
ext_id: status-checks
folder: extensions/status-checks
brings:
  - check empty-canon
  - check grown-stub
  - command stubs
capabilities: []
covers: extensions/status-checks/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# status-checks

## What it does

Checks a note's `status` against what it holds:

- **empty-canon**: a note marked canon with no text yet;
- **grown-stub**: a note still marked stub that has grown text.

And `lorewright stubs [<trait>]` lists the notes still marked as stubs.

## Trying it

```
lorewright extension install-dev extensions/status-checks
lorewright check
lorewright stubs settlement
```
