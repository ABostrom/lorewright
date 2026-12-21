---
components: [concept]
status: done
summary: "role: head, held over Old Ashstead, reads as Reeve of Old Ashstead"
area: "[[Story tools]]"
see_also:
  - "[[Roles file]]"
  - "[[lorewright titles]]"
covers:
  - crates/plugins/roles/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Roles and titles

## In short

A character's `role` is a neutral key (`head`, `ruler`, `priest`, `steward`) and `role_of` the
place or group it's held over. The words come from the vault's [[Roles file]], by culture and by the
kind of note the role is of. So one key reads "Reeve" in one country and "Kadkhuda" in another,
and changing a culture's word changes every title at once.

## Details

- The most specific entry wins: culture, then the trait of what the role is of.
- A person with no `culture:` takes it from what the role is of, walking up `parent_faction`,
  `controlled_by`, `enclave_of` and `province`.
- A link's display text names the place: `role_of: "[[Khadiyat-e Zinnarat|Zinnarat]]"` reads
  "Khadi of Zinnarat".
- Generators use the same words when they name a village's headperson.

## Examples

```
lorewright titles                    # every character with a role
lorewright titles "Ammon Vey"        # Reeve of Old Ashstead
```
