---
components: [example]
status: done
area: "[[Writing and using plugins]]"
summary: Two checks on a note's status, and a stubs command
plugin_id: status-checks
folder: examples/status-checks
brings:
  - check empty-canon
  - check grown-stub
  - action mark-draft
  - command stubs
  - panel Stubs
covers:
  - examples/status-checks/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# status-checks

## What it does

Checks a note's `status` against what it holds:

- **empty-canon**: a note marked canon with no text yet;
- **grown-stub**: a note still marked stub that has grown text.

And `lorewright stubs [<trait>]` lists the notes still marked as stubs. A grown-stub finding
offers the **Mark as a draft** action as its fix, which sets `status: draft` ([[Actions]]): the
plugin says what to change, and Lorewright makes the change.

## Trying it

```
lorewright package install examples/status-checks
lorewright check
lorewright stubs settlement
lorewright fix --all --dry-run
```
