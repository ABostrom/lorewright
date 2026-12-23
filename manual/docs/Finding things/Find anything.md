---
components: [guide]
status: done
summary: By name, by words, by what notes are, by how they are linked
area: "[[Finding things]]"
audience: everyone
uses:
  - "[[Go to note]]"
  - "[[Search]]"
  - "[[Content Browser]]"
  - "[[Queries]]"
  - "[[Saved views]]"
  - "[[Graph panel]]"
next: "[[Trace how two notes are linked]]"
---
# Find anything

## Steps

1. **You know its name**: **Ctrl K**, type a few letters. Aliases count.
2. **You remember a phrase**: **Ctrl Shift F**. Each hit opens at its line.
3. **You want a kind of note**: open the [[Content Browser]], click the trait, then click values to
   narrow ("towns", "in Greyfen"). Or type it: `settlement && province == [[Greyfen]] && size >= town`.
   **Save view** if you'll want it again.
4. **You want what's connected**: open the [[Graph panel]] (☰, Panels, Graph) on the note. **Around**
   shows everything within a few links; **References** shows who links here and quotes the
   sentence; **Chains** shows how two notes are linked.

From the command line (good for agents: answers are short):

```
lorewright query 'settlement && province == [[Greyfen]]' --select size
lorewright refs "Greyfen" --depth 2
lorewright around "Greyfen" --depth 2 --where character
lorewright chains "Isolde Marrin" "Salt Company"
```
