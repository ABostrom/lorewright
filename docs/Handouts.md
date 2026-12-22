# Handouts

A handout is a note with the `handout` component (`campaign`, `format`, `from`, `to`,
`delivered`, `reveals`), kept in `Story/<Campaign>/Handouts/`. The handout plugin
(`crates/plugins/handout`) lays one out as a page for the players and writes it as a PDF, a
picture or an HTML page. It never adds words: what prints is what the note says.

## What prints

- If the note has a callout titled **For the players**, printing starts there. The callout is
  unwrapped, and the rest of the note follows it (a guide's tables). The lead before the first
  callout, such as how a letter is sealed, is the GM's: the panel shows it as "the prop", and it
  never prints.
- Without that callout, the whole note prints.
- Never printed: a `Behind the Screen` section (to the next heading of its level or higher), any
  callout titled "Behind the screen", `[!truth]` callouts, `%% comments %%`, the frontmatter and
  the `# Title` line.
- Links print as their words. Embedded pictures go inside the page.
- One newline is a line break, as Obsidian shows it. A last paragraph all in italics or bold is the
  signature: on the right in a letter.

The builder reports what the text names that `reveals:` leaves out, and anything it names that the
public site hides (`Story/`, `publish: false`). These are reports, not errors.

## Styles

`format:` picks the style; `--style` or the panel overrides it.

| Style | For `format:` | Look |
|---|---|---|
| letter | letter, journal, diary, note | Parchment, no title, signature on the right |
| notice | notice, contract, proclamation, wanted, poster, decree | Parchment in a double frame, large title, centred |
| guide | player guide, and anything else | Clean paper, Cinzel headings, tables, any number of pages |
| aged | (by hand) | An old letter: darker, stained parchment with scorched edges |
| map | map, chart, sketch, drawing | The picture fills the sheet, any words small beneath it |
| plain | (by hand) | Black on white |

Notices, guides and plain pages print the note's name as a title; letters and maps don't (their
note's name is the GM's label). `--title`, `--no-title` or the panel's title switch override it.

**Map excerpts.** A map handout with no picture of its own gets one: a clean crop of the world map
around the places in its `reveals:`, with only those named (a dot for a town, the name for a
region or river) and nothing else marked, so it gives nothing else away. Embed a picture instead
(`![[chart.jpg]]`) to use your own.

**Paper.** A4 unless the vault says `paper = "Letter"` in `.lorewright/handouts.toml`; `--paper`
overrides it for one export. A vault restyles any style, or adds its own, with
`.lorewright/handouts/<style>.css`: it is added after the built-in style, so it needs only the
changes. Its own styles show in the panel and are accepted by `--style`.

## Export

The page is one self-contained HTML file (the Cinzel font and pictures inside). PDF and PNG are
made by the **Print** plugin (`crates/plugins/print`, the contract `lorewright.print`) with a browser
already on the machine, run headless, so Lorewright carries no PDF library and the handout plugin
runs no program of its own:
`LOREWRIGHT_BROWSER`, else Chrome, Chromium or Edge on the PATH, else their usual install folders
(Edge is always there on Windows). The PNG is the first A4 page at twice screen size, for a screen
or a VTT; the PDF has every page. With no browser, or with Print switched off, HTML
still works: open it and print.

Exports go to `exports/handouts/<Note>.<ext>` in the vault unless `--out` names a file. They are
made only when asked, and stay out of git: the first export writes `exports/.gitignore` (which
ignores everything under `exports/`).

Writing several at once (`handouts --export`, **Export them all**) leaves out a handout whose GM parts
would print because the plugin that hides them is switched off, and says so; `handout` refuses it too,
unless `--allow-unhidden` is given.

## CLI

```
lorewright handouts                                  # every handout note: campaign, format, style
lorewright handouts --from "Session 2 - The North Road" --export pdf   # every handout a session links to
lorewright handouts --campaign "The Broken Wall" --export png  # a campaign's
lorewright handout "A Letter from Wren"             # PDF to exports/handouts/
lorewright handout "A Letter from Wren" --out m.png   # the kind follows the extension
lorewright handout <note> --style notice --title --html
lorewright handout <note> --check                    # only the report: names not in reveals, hidden notes
```

`--json` gives the report as JSON with every name.

## In the app

The **Handout** button opens the panel. On a handout note it shows a sketch of the page, the prop,
the report, the style picker and title switch, and **Export PDF**, **Export image** and **Open in
browser** (the exact page, to print from). On any other note it offers **Make a handout for
<campaign>**: a new handout note in `Story/<Campaign>/Handouts/` whose For the players callout
holds what the website shows of that note, with `reveals:` set to it, for the GM to trim. It is one
change, so Undo takes it back. Exports run in the background and can be stopped. On a note that links to handouts (a session plan), **Export them all
as PDFs** writes each in its own style, ready to print for the session.

## Later

Place markers chosen by hand on map excerpts; seals and stamps (a picture named by a field, pressed at
the foot of a letter); a handout from a selection in the editor; and, with the knowledge work,
which players have been given which handout.
