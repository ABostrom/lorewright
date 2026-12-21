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
covers:
  - extensions/status-checks/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# status-checks

## What it does

Checks a note's `status` against what it holds:

- **empty-canon**: a note marked canon with no text yet;
- **grown-stub**: a note still marked stub that has grown text.

And `lorewright stubs [<trait>]` lists the notes still marked as stubs. A grown-stub finding
offers the **Mark as a draft** action as its fix, which sets `status: draft` ([[Actions]]): the
extension answers with the edit, and Lorewright makes it.

## Trying it

```
lorewright extension install-dev extensions/status-checks
lorewright check
lorewright stubs settlement
lorewright fix --all --dry-run
```
