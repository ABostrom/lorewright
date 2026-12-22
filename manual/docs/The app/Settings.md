---
components: [panel]
status: done
summary: Theme, fonts, text size, accent colour, plugins, keys and the update channel
area: "[[The app]]"
opens_with: Ctrl , or ☰, Settings
dock: centre
on_web: "no"
covers:
  - crates/app/src/settings_view.rs
  - crates/app/src/look.rs
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Settings

## What it shows

| Section | Choices |
|---|---|
| Theme | Ember Forge, Ink and Gold, Arcane Night, Parchment Atlas |
| Text font, Heading font | System, Inter, Georgia..., or any installed font |
| Text size | the size Ctrl 0 goes back to |
| Accent colour | the theme's own, Ember, Gold, Sea glass, Oxblood, Violet, Moss |
| Editor font | the Markdown text in Markdown and Split modes, and tables and code while you type in them in Live |
| Highlighting colours | the Markdown highlighting, and the colour of each kind of note its [[Types folder|types]] give one |
| Spelling | British English, American English, a dictionary of your own, or Off ([[Spelling]]) |
| Plugins | opens the [[Plugins page]], where each plugin's switch for this vault is |
| Keyboard shortcuts | every action's keys, as text you can change ([[Change a key]]) |
| Updates | Every new build, or Tagged releases only ([[Updates]]) |

## Using it

Changes apply at once and are kept in the app's own settings ([[App settings folder]]), not in the
vault, except the plugin switches, which belong to the vault ([[Plugins file]]).
