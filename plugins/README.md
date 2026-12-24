# Optional extras

Plugins that don't come with Lorewright, for whoever wants them. Get one from the Plugins page's Browse
tab, or with

```
lorewright package get search-by-meaning
```

An experimental one starts switched off: turn it on in the vaults that want it.

| | |
|---|---|
| [`search-by-meaning`](search-by-meaning) | finds the note you half remember, asked for in your own words |
| [`concerto`](concerto) | exports a world for the Concerto game engine, as one file it can query |

Each is a crate of its own, written as [docs/Packages.md](../docs/Packages.md#making-one) says. To build one
from here instead: `lorewright package install plugins/<name>`. One with a `fetch.py` needs that run
first, for a file too big to keep in git.

Every build of `main` packs them, and publishes them with their `index.json` in the
[latest release](https://github.com/ABostrom/lorewright/releases/tag/latest). To add yours, open a pull
request with its folder.
