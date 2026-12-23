---
components: [panel]
status: done
summary: The top bar, the ☰ menu, the bottom bar, and moving panels about
area: "[[The app]]"
opens_with: always there; Ctrl Shift B hides the top bar
dock: window
on_web: "no"
covers:
  - crates/app/src/main.rs
  - crates/app/src/vaults.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Window and menus

## What it shows

**Top bar**: ☰ (the menu), the vault's name (click it to swap to another vault), **Views** (the panels plugins bring: Map, Timeline,
Family, Claims...), **Restart to update** when an update is ready, **Go to
note**, and ^ to hide the bar.

**☰ menu**: Open vault, **Switch vault ▸** (once you have opened more than one), New vault, Example world, Import from another program, Set up this vault (while it has no
traits), Go to note, Search, New note, Undo, **Panels ▸** (every panel, the
plugins' included), **Workspaces ▸**, Hide or show the top bar, Command palette, Plugins, Settings,
Check for updates, Quit.

**Bottom bar**: the note count, the problem count (click for the list), [[Background tasks]], plugin buttons such as **Publish**, and the version and update
channel (click for [[Settings]]).

## Using it

- The vault's name lists the vaults opened on this computer, the last used first. Click one to swap
  to it: what you typed is saved first, and each vault keeps the notes it had open in tabs. The ×
  takes a vault off the list and leaves its folder alone.
- Drag a panel's tab to move it to another dock, beside another panel, or into a tab group.
  Drag a dock's edge to resize it.
- Each side has a button that hides it, at the window's edge on its own tab bar. Click the same
  corner again to bring it back. The bottom dock's is at the left of its tabs.
- **F6** / **Shift F6** move the keyboard between panels.
- With the top bar hidden, the bottom bar gets a ☰ and a button to bring the bar back.
- The layout is saved when you quit; [[Workspaces]] keep named layouts.
