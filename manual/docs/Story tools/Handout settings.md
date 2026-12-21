---
components: [file]
status: done
summary: ".lorewright/handouts.toml and handouts/<style>.css: paper size and your own styles"
area: "[[Story tools]]"
path: .lorewright/handouts.toml
format: toml
plugin: "[[Handout plugin]]"
written_by: you
covers:
  - crates/plugins/handout/**
verified_at: 2793690e997949c83185a6435d4d0e14761a9391
---
# Handout settings

## What it holds

The paper size, and per-style CSS that restyles a built-in style or adds a new one.

## Format

```toml
# .lorewright/handouts.toml
paper = "Letter"     # A4 unless it says otherwise; --paper overrides it once
```

`.lorewright/handouts/<style>.css` is added after the built-in style of that name, so it needs
only the changes. A file with a new name is a new style: it shows in the panel and `--style`
accepts it.
