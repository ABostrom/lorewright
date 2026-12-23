---
components: [guide]
status: done
summary: Build the public website and put it on GitHub Pages
area: "[[Sharing and publishing]]"
audience: everyone
uses:
  - "[[Website]]"
  - "[[Hiding from the public]]"
  - "[[lorewright site]]"
---
# Publish a website

## Before you start

Mark what players mustn't see: GM notes under `Story/`, `publish: false` on others, "Behind the
screen" callouts, `[!truth]` secrets ([[Hiding from the public]]).

## Steps

1. Build it:

   ```
   lorewright site --out site --public --repo you/your-world
   ```

2. Look at it locally: `python -m http.server -d site 8000`, then open `http://localhost:8000`.
   Try Go to note, the map, a hidden note's name (it shouldn't be found).
3. Publish the `site` folder: push it to a `gh-pages` branch, or let a GitHub Actions workflow
   build and deploy it on every push to the main branch.
4. Readers with write access can use **Edit** with their own GitHub token.
