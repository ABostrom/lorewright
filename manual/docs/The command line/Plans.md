---
components: [concept]
status: done
summary: "lorewright apply: many steps as one change, one JSON object a line"
area: "[[The command line]]"
see_also:
  - "[[lorewright apply]]"
---
# Plans

## In short

A plan is a file of steps, one JSON object a line, applied as one change: one check, one write,
one undo. It's how a script or an agent makes a set of related edits that should stand or fall
together.

## Details

| `op` | Keys |
|---|---|
| `new` | `traits`, `name`, `in`, `set` |
| `set` | `note` or `where`, `field`, `values` |
| `add`, `remove` | `note` or `where`, `field`, `items` |
| `rename` | `note`, `to`, `alias` |
| `move` | `note` or `where`, `folder` |
| `retype` | `note` or `where`, `add`, `drop` |
| `write` | `note`, `section` (or `whole`), `text`, `append` |

`lorewright apply --help` lists every op and its keys.

## Examples

```json
{"op":"new","traits":["settlement"],"name":"Ashwick","in":"Places","set":{"continent":"Pyrosia"}}
{"op":"set","note":"Ashwick","field":"size","values":["village"]}
{"op":"add","where":"house == [[House Orien]]","field":"tags","items":["orien"]}
{"op":"rename","note":"Ashwick","to":"Ashwick Ford","alias":true}
{"op":"write","note":"Ashwick Ford","section":"History","text":"Built where the old ford was."}
```

```
lorewright apply plan.jsonl --dry-run
lorewright apply plan.jsonl
cat plan.jsonl | lorewright apply -
```
