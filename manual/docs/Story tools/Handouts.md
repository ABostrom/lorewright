---
components: [concept]
status: done
summary: A handout note as a page for the players, with the GM's parts kept off
area: "[[Story tools]]"
see_also:
  - "[[Handout panel]]"
  - "[[Handout settings]]"
covers:
  - crates/plugins/handout/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Handouts

## In short

A handout is a note with the `handout` trait (`campaign`, `format`, `from`, `to`, `delivered`,
`reveals`). Lorewright lays it out as a page and writes it as a PDF, a picture or an HTML page. It
never adds words: what prints is what the note says, less what's the GM's.

## Details

**What prints**

- If the note has a callout titled **For the players**, printing starts there and the rest of the
  note follows. The lead before it (how a letter is sealed) is the prop, for the GM.
- Never printed: whatever the switched-on plugins hide from the players ([[Hiding from the public]]):
  a `Behind the Screen` section, any "Behind the screen" callout, secret `[!truth]` callouts. Nor
  comments (`%% ... %%`, `<!-- ... -->`), the frontmatter or the title line.
- Links print as their words; pictures go inside the page. A last paragraph all in italics or bold
  is the signature.
- A report lists what the text names that `reveals:` leaves out, and anything it names that the
  public site hides.

**Styles**, picked by `format:`:

| Style | For | Look |
|---|---|---|
| letter | letter, journal, diary, note | parchment, no title, signature on the right |
| notice | notice, contract, proclamation, wanted, decree | parchment in a double frame, large centred title |
| guide | player guide, and anything else | clean paper, headings and tables, any length |
| aged | (by hand) | darker, stained parchment with scorched edges |
| map | map, chart, sketch | the picture fills the sheet |
| plain | (by hand) | black on white |

A map handout with no picture gets a clean crop of the world map round the places in `reveals:`,
with only those named. PDFs and pictures are made by [[Print]], with a browser already on the machine (Edge,
Chrome or Chromium, or `LOREWRIGHT_BROWSER`), so Lorewright carries no PDF library. Exports go to
`exports/handouts/`, which git ignores.

## Examples

```
lorewright handouts
lorewright handout "A Letter from Wren"
lorewright handout "A Letter from Wren" --out letter.png --style aged
lorewright handouts --from "Session 2" --export pdf      # the ones a session's note links to
```
