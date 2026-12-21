---
components: [panel]
status: done
summary: What the app is doing in the background, in the bottom bar
area: "[[The app]]"
opens_with: the bottom bar, right; click it for the list
dock: bar
on_web: "no"
covers:
  - crates/app/src/tasks_bar.rs
  - crates/plugin-ui/src/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Background tasks

## What it shows

While something runs: a spinner, what it is, and a progress bar ("Checking for updates", "Redrawing
place maps", a sync round, writing handout PDFs, installing an extension). When it's done, the
outcome for a few seconds; when idle, the last outcome and when.

## Using it

Click it for **Background tasks**: the recent tasks and their outcomes, and **Check for updates**.
