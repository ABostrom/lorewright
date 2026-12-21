---
components: [command]
status: done
summary: "Write the vault as a website: the browser app, every note as HTML, the map and pictures"
area: "[[The command line]]"
usage: "lorewright site [--out <path>] [--public] [--title <title>] [--repo <repo>] [--branch <branch>]"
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
`lorewright site [--out <path>] [--public] [--title <title>] [--repo <repo>] [--branch <branch>]`

| Argument | What |
|---|---|
| `--out <path>` | Folder to write the site into (default site) |
| `--public` | Keep the wiki's hiding rules (for a site others will read) |
| `--title <title>` | The site's title (default: the vault folder's name) |
| `--repo <repo>` | GitHub repository (owner/name) the app's Edit button saves to |
| `--branch <branch>` | The branch the Edit button commits to (default master) |

`--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, no "Behind the screen" callouts)

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright site --out site
lorewright site --out site --public --repo you/your-world
```

## Notes

See [[Website]], [[Hiding from the public]].
