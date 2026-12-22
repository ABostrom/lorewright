---
components: [concept]
status: done
summary: Embedded pictures, and where they are found
area: "[[Writing notes]]"
---
# Pictures and embeds

## In short

`![[ashwick.jpg]]` shows a picture in the note. It is found by file name anywhere in the vault,
so `images/` is a convention, not a rule.

## Details

- Pictures are shown in Preview, Live and Split modes, in [[Hover previews]], on the website and in
  handouts. The [[Content Browser]]'s tile view shows each note's first picture (else its place map).
- A picture that can't be found is reported by the checker as a broken link.
- The map's crops at the top of placed notes (`images/maps/places/`) are written by
  `lorewright build`; don't edit them by hand ([[Place maps]]).

## Examples

```markdown
![[Ashwick from the ford.jpg]]
```
