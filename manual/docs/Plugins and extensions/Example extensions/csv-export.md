---
components: [extension]
status: done
area: "[[Plugins and extensions]]"
summary: Notes as spreadsheets, one CSV file per trait
ext_id: csv-export
folder: extensions/csv-export
brings:
  - exporter csv
capabilities: []
covers: extensions/csv-export/**
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# csv-export

## What it does

`lorewright export csv`: one CSV file per trait, a row per note and a column per field.
`--opt text=yes` adds each note's text.

## Trying it

```
lorewright extension install-dev extensions/csv-export
lorewright export csv --out ../sheets --where character
```
