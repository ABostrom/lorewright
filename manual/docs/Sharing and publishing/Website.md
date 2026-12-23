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
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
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

A note's address is its name (`#/n/Millford`). Where notes share a name, such as a README in every
folder, the name leads to the one at the top of the vault, or else the first; each of the others has
its path for an address (`#/n/Mill%2FREADME`), and links go to the one they mean.

`--public` builds the reader's version ([[Hiding from the public]]). `--repo owner/name` adds an
**Edit** button: a reader with a GitHub token (kept in their browser) can save a note straight to
that repository's `--branch` (default `master`).

## Examples

```
lorewright site --out site
lorewright site --out site --public --repo you/your-world
python -m http.server -d site 8000
```
