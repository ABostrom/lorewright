---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: print
crate: crates/plugins/print
kind: tool
default: "on"
panels: []
commands: []
rules: []
files: []
build_steps: []
traits: []
summary: Makes the PDFs and pictures other plugins ask for, with the browser on this computer
covers:
  - crates/plugins/print/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Print

## What it does

Turns a page into a PDF or a picture for the plugins that ask, such as [[Handout plugin]]. It uses
the Edge, Chrome or Chromium already on the computer, out of sight; `LOREWRIGHT_BROWSER` names
another.

## Switching it off

[[Handouts]] can still be written as HTML pages, and printed from the browser.
