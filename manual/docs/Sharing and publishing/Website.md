---
components: [concept]
status: done
summary: "lorewright site: the vault as a static website with the browser, map, timeline and calendar"
area: "[[Sharing and publishing]]"
see_also:
  - "[[Hiding from the public]]"
  - "[[lorewright site]]"
covers:
  - crates/site/**
  - crates/web/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Website

## In short

`lorewright site --out site` writes a static website: `index.html` and `app.js` (the browser app),
the core compiled to WebAssembly, `vault.json` with every note's fields and HTML, the maps and the
pictures notes embed. Any static host serves it: GitHub Pages, Netlify, `python -m http.server`.

## Details

The site has:

- Go to note (Ctrl K), with did-you-mean on a missing page;
- the [[Content Browser]] with trait facets, queries (run by the real core) and [[Saved views]];
- the map, with nested maps, ringed places and the breadcrumb;
- the [[Timeline]] (narrowed by a query) and the [[Calendar]];
- each note's graph and family; hover previews with a mouse;
- on a site built for yourself (no `--public`): each note's claims and a **Print handout** button
  on handouts.

`--public` builds the reader's version ([[Hiding from the public]]). `--repo owner/name` adds an
**Edit** button: a reader with a GitHub token (kept in their browser) can save a note straight to
that repository's `--branch` (default `master`).

## Examples

```
lorewright site --out site
lorewright site --out site --public --repo ABostrom/renascitur
python -m http.server -d site 8000
```
