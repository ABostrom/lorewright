# Lorewright

A typed, Obsidian-compatible Markdown vault editor in Rust. Notes stay plain `.md` with YAML
frontmatter and `[[wikilinks]]`; traits (schemas in the vault's `.types/` folder) add typed links,
live checks, queries and generators on top. Spec: see the project's design doc.

## Status

Milestone 2, the headless core:

- `lorewright-core`: loads a vault, reads `.types/`, runs structural checks.
- `lorewright` CLI: `lorewright --root <vault repo> check [--summary] [--only <path text>]`.

On the Renascitur vault its report is byte-for-byte identical to `scripts/check_vault.py`.

## Develop

```
cargo test
cargo run -p lorewright -- --root ../Renascitur check --summary
```

Rust 2024 edition, latest stable crates.
