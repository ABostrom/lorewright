---
components: [concept]
status: done
summary: How an installed copy updates itself, and the two channels
area: "[[The app]]"
see_also:
  - "[[Install Lorewright]]"
covers:
  - crates/app/src/update.rs
  - crates/app/src/background.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Updates

## In short

An installed copy (from `Lorewright-win-Setup.exe`, `Lorewright-osx-Setup.pkg` on a Mac, or `Lorewright.AppImage` on Linux) checks GitHub for updates when it starts and
every four hours, downloads one in the background, and shows **Restart to update** in the top bar.
A portable copy on Windows never updates itself. A copy from the Microsoft Store is updated by the Store, and
never asks GitHub.

## Details

- **Channels** (Settings, Updates): **Every new build** takes the pre-releases built from every
  change to the main branch; **Tagged releases only** waits for stable ones.
- **Check for updates** in the ☰ menu or the palette checks now; the outcome shows in
  [[Background tasks]]: up to date, ready (restart), not installed (portable), or couldn't reach
  GitHub.
- The Mac app is built after the Windows one, so a new version reaches Macs up to an hour later.
- While the window is in the background, timed checks wait until you come back to it, and the app
  draws less, so a game running beside it keeps its frame rate.
- Releases come from
  [ABostrom/lorewright](https://github.com/ABostrom/lorewright/releases). Copies installed before the code was open source looked in
  `ABostrom/lorewright-releases`; they update once from there and then follow the new place.
