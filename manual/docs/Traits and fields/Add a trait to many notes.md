---
components: [guide]
status: done
summary: Add, drop or set something across every note a query finds
area: "[[Traits and fields]]"
audience: writer
uses:
  - "[[lorewright retype]]"
  - "[[lorewright set]]"
  - "[[lorewright add]]"
  - "[[Queries]]"
---
# Add a trait to many notes

## Steps

Every changing command takes `--where '<query>'` in place of a note, and acts on every match as
one change:

```
lorewright retype --where 'feature && kind contains forest' --add region --dry-run
lorewright retype --where 'feature && kind contains forest' --add region
lorewright set --where 'settlement && province == [[Vasir]]' continent Pyrosia
lorewright add tags reviewed --where 'waterway && continent == [[Pyrosia]]'
lorewright remove tags draft --where 'status == canon'
```

`--dry-run` first shows every file's diff. One **Ctrl Alt Z** (or `lorewright undo`) takes the
whole thing back.

In the app, the [[Content Browser]] can pick several notes and act on them from a right-click menu.
