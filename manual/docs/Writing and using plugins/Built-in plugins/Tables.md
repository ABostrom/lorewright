---
components: [plugin]
status: done
area: "[[Writing and using plugins]]"
id: tables
crate: crates/plugins/tables
kind: view
default: "off"
panels:
  - "[[Tables panel]]"
commands: []
rules: []
files: []
build_steps: []
traits: []
summary: "Experimental. Notes in a table, edited like a spreadsheet: in a tab, or live inside a note"
covers:
  - crates/plugins/tables/src/**
verified_at: e04ee5d15e0ec90df5d0110b3bb160d594224f36
---
# Tables

## What it does

Brings the [[Tables panel]] and [[Table blocks]]: notes as rows, their fields as columns, and every
cell typed in where it stands. A kind of note can carry one too ([[Views on every note of a kind]]).

It is experimental, so it is off until a vault switches it on: in the app, the Plugins page
(Ctrl Shift X); on the command line, `lorewright plugins --on tables`.

## Switching it off

The panel goes, and a table block shows as the text it is written in (`lorewright plugins --off tables`).
Nothing in the vault changes.

## Under the hood

What a block says is read by `crates/note-block`, and typed fields are edited by `crates/fields`, which
[[Details]] uses too.
