---
components: [file]
status: done
summary: Where the app keeps your preferences, layout, journal and installed plugins, outside any vault
area: "[[The app]]"
path: "%APPDATA%\\Lorewright (Windows), ~/Library/Application Support/Lorewright (Mac), ~/.config/Lorewright (Linux)"
format: folder
written_by: the app
covers:
  - crates/app/src/config.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# App settings folder

## What it holds

Everything that is yours rather than the vault's:

- `config.toml`: theme, fonts, accent, update channel, spelling dictionary, hidden top bar, keys (`[keys]`), the
  vaults you have opened, and the notes last open in each;
- `layout.json`: the window layout and saved workspaces;
- `dictionaries/`: Hunspell dictionaries you added ([[Spelling]]);
- on Windows, the undo journal ([[Undo and the journal]]). On Linux it is in
  `~/.local/share/Lorewright/journal`;
- crash logs.

Plugins you installed are beside it, in `%LOCALAPPDATA%\Lorewright\plugins` on Windows and
`~/.local/share/Lorewright/plugins` on Linux ([[Packages]]).

Nothing here is ever written into a vault, and another app's settings folder is never read.

## Format

```toml
# config.toml (excerpt)
[keys]
"note.go" = ["secondary-k"]
"app.palette" = ["secondary-shift-p", "f1"]
```

`secondary` is Ctrl (Cmd on a Mac). Action ids are listed in Settings, Keyboard shortcuts.
