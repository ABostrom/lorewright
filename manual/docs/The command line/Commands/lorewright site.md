---
components: [command]
status: done
summary: "Write the vault as a website: the browser app, every note as HTML, the maps and pictures"
area: "[[The command line]]"
usage: "lorewright site [--out <dir>] [--public] [--allow-unhidden] [--title <t>] [--repo <owner/name>] [--branch <b>]"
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
`lorewright site [--out <dir>] [--public] [--allow-unhidden] [--title <t>] [--repo <owner/name>] [--branch <b>]`

| Argument | What |
|---|---|
| `--out <dir>` | Folder to write the site into (default site) |
| `--public` | Keep the wiki's hiding rules (for a site others will read) |
| `--allow-unhidden` | With --public: write it even though a switched-off plugin's secrets would show |
| `--title <t>` | The site's title (default: the vault folder's name) |
| `--repo <owner/name>` | GitHub repository the app's Edit button saves to |
| `--branch <b>` | The branch the Edit button commits to (default master) |

`--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, and what the switched-on plugins hide: "Behind the screen" with GM notes, secret `[!truth]` callouts with Knowledge). While a plugin that hides secrets is off, a public site that would carry them is refused.

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright site --out site
lorewright site --out site --public --repo you/your-world
```

## Notes

See [[Website]], [[Hiding from the public]].
