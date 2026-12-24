---
components: [concept]
status: done
summary: Pasting and dropping pictures, and how embedded ones are found
area: "[[Writing notes]]"
covers:
  - crates/app/src/pictures.rs
---
# Pictures and embeds

## In short

`![[ashwick.jpg]]` shows a picture in the note. It is found by file name anywhere in the vault,
so `images/` is a convention, not a rule.

On the website, on the phone and in handouts `![A ford at dusk](images/ashwick.jpg)`, the way GitHub
writes it, shows the picture too, found by the file name at the end of its path. The words in the
brackets are read out to people who can't see it.

## Adding one

- **Paste** (**Ctrl V**) in Live, Markdown or Split: a screenshot, a picture copied from a browser, or
  picture files copied in the file manager go in where the cursor is.
- **Drop** picture files on the note: they go below the line you drop them on. On the preview they
  go at the end of the note.

The file is copied into the vault and `![[its name]]` is written for you. It goes in the vault's
`images/` folder, or `attachments/`, `assets/`, `media/` or `pictures/` if that is the one the vault
has. A pasted picture is named after the note (`Ashwick picture.png`, then `Ashwick picture 2.png`);
a file keeps its name, with a number if another picture has it. The same picture is never kept twice,
and one already in the vault is linked where it is. [[Sync]] commits it with the note.

Undoing the paste takes the link out of the note; the file stays in the folder.

## Details

- PNG, JPEG, WebP, GIF, SVG and BMP files are kept as they are. TIFF and icon files, and the bitmaps
  Windows puts on the clipboard, become PNG.
- When the clipboard holds text and a picture of it, as from a spreadsheet, the text is pasted.
- Pictures are shown in Preview, Live and Split modes, in [[Hover previews]], on the website and in
  handouts. The [[Content Browser]]'s tile view shows each note's first picture (else its place map).
- A picture that can't be found is reported by the checker as a broken link.
- The map's crops at the top of placed notes (`images/maps/places/`) are written by
  `lorewright build`; don't edit them by hand ([[Place maps]]).

## Examples

```markdown
![[Ashwick from the ford.jpg]]
```
