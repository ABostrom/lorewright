---
components: [panel]
status: done
summary: The open note's claims, each holder's case marked, and the note as someone would tell it
area: "[[Story tools]]"
plugin: "[[Knowledge]]"
opens_with: ☰, Panels, Claims
dock: right
on_web: read-only
commands:
  - "[[lorewright claims]]"
  - "[[lorewright lies]]"
  - "[[lorewright believes]]"
  - "[[lorewright who-knows]]"
  - "[[lorewright view-as]]"
covers:
  - crates/plugins/knowledge/src/**
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Claims panel

## What it shows

The open note's claims, each with its truth and, under its text, who lies about it, tells, believes,
doubts or knows it. Then the claims elsewhere that the note's person or group holds, with a red dot for
a lie and an amber one for a false belief.

## Using it

- **See as**: pick anyone with a stance on a claim in the note to read the note as they would tell
  it: claims they hold as plain text, secrets they've never heard left out, accounts they believe
  told their way. **Back** returns.
- **All claims** lists the whole vault's claims, note by note, with each one's truth and how many
  hold it as a lie, a false belief or the truth.

For a grid of every claim against everybody, switch on [[Beliefs]] (experimental).

A site built for yourself (without `--public`) shows each note's claims too.
