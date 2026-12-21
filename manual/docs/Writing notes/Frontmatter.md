---
components: [concept]
status: done
summary: The YAML block that holds a note's fields, and how Lorewright writes it
area: "[[Writing notes]]"
see_also:
  - "[[Fields]]"
  - "[[Details]]"
covers:
  - crates/core/src/fm.rs
verified_at: f77f4377083936e36476d387503a5118ab82b652
---
# Frontmatter

## In short

The block between the first two `---` lines. Lorewright reads it as YAML and writes it back in the
same shape: it changes only the fields you changed and leaves every other key where it was.

## Details

Conventions Lorewright follows when it writes, and that the checker and other tools expect:

- Links are quoted: `province: "[[Vasir]]"`.
- Lists go one item per line:
  ```yaml
  leadership:
    - "[[Kheros Medani]]"
  ```
- An empty value is `''`; an empty list is `[]`.
- `components:` can be a list on one line, `[settlement, landmark]`, or one per line.
- `updated:` is set to today on every note a change touches.

Unknown keys are kept. A key no trait defines is still shown in [[Details]], edited by what it holds (a link, a list, a date) and is still
searchable and queryable; `lorewright set` refuses to *add* a field no trait has unless you pass
`--force`, which catches typos.

## Examples

```yaml
---
components: [character]
house: "[[House Orien]]"
affiliation:
  - "[[The Ember Court]]"
role: steward
born: 2A 412
status: draft
---
```
