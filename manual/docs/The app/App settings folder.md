---
components: [file]
status: done
summary: Where the app keeps your preferences, layout, journal and extensions, outside any vault
area: "[[The app]]"
path: "%APPDATA%\\Lorewright (Windows), ~/.config/Lorewright (Linux)"
format: folder
written_by: the app
covers: crates/app/src/config.rs
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# App settings folder

## What it holds

Everything that is yours rather than the vault's:

- `config.toml`: theme, fonts, accent, update channel, hidden top bar, keys (`[keys]`), the last
  vault and the last note open in each vault;
- `layout.json`: the window layout and saved workspaces;
- the undo journal ([[Undo and the journal]]);
- extensions, under `%LOCALAPPDATA%\Lorewright\extensions` ([[Extensions]]);
- crash logs.

Nothing here is ever written into a vault, and `.obsidian` is never read.

## Format

```toml
# config.toml (excerpt)
[keys]
"note.go" = ["secondary-k"]
"app.palette" = ["secondary-shift-p", "f1"]
```

`secondary` is Ctrl (Cmd on a Mac). Action ids are listed in Settings, Keyboard shortcuts.
