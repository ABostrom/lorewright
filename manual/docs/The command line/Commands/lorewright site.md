---
components: [command]
status: done
summary: "Write the vault as a website: the browser app, every note as HTML, the map and pictures"
area: "[[The command line]]"
usage: "lorewright site"
group: share
writes: "yes"
see_also:
  - "[[Website]]"
  - "[[Hiding from the public]]"
---
# lorewright site

Write the vault as a website: the browser app, every note as HTML, the map and pictures. `--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, no "Behind the screen" callouts).

## Usage

%% help: start %%
```text
Write the vault as a website: the browser app, every note as HTML, the map and pictures. `--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, no "Behind the screen" callouts)

Usage: lorewright site [OPTIONS]

Options:
      --out <OUT>        Folder to write the site into [default: site]
      --public           
      --title <TITLE>    The site's title (default: the vault folder's name)
      --repo <REPO>      GitHub repository (owner/name) the app's Edit button saves to
      --branch <BRANCH>  [default: master]
```
%% help: end %%

## Examples

```
lorewright site --out site
lorewright site --out site --public --repo you/your-world
```

## Notes

See [[Website]], [[Hiding from the public]].
