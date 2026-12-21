---
components: [guide]
status: done
summary: Rebind any action in Settings
area: "[[The app]]"
audience: everyone
uses:
  - "[[Settings]]"
  - "[[Keys and commands]]"
---
# Change a key

## Steps

1. **Ctrl ,** opens [[Settings]]; go to **Keyboard shortcuts**.
2. Find the action and type its new keys in its box as they're written in the palette:
   `Ctrl Shift L`, or several with `or`: `F1 or Ctrl Shift P`. Keys already taken by another action
   are refused, and the row says by what.
3. **Default** (shown once you've changed a row) puts the default keys back. An empty box leaves the
   action on the palette and menus only.

Your keys are kept in `config.toml` under `[keys]` ([[App settings folder]]).
