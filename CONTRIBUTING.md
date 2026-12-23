# Contributing to Lorewright

Thanks for helping. Lorewright is a desktop app, command line tool and website builder for
vaults of typed Markdown notes with `[[wikilinks]]`, written in Rust.

## Before you start

- For a bug, open an issue with what you did, what you expected and what happened. A small vault
  that shows it (a few notes and the `.types/` files) makes it much quicker to fix.
- For a bigger change, open an issue first so we can agree on the shape before you write it.
- Features that only some vaults need often fit better as a plugin of your own: see
  [docs/Packages.md](docs/Packages.md) and [docs/Plugins.md](docs/Plugins.md).

## Building and testing

```
cargo test --workspace
scripts/ci-local.sh          # what CI runs: fmt, clippy -D warnings, tests, the web build
scripts/ci-local.sh --e2e    # plus the end-to-end tests (docs/Testing.md)
```

Latest stable Rust (Rust 2024 edition). On Linux the app needs
`libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev`.

## Pull requests

- Keep one change per pull request, with tests for new behaviour.
- `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings` must be clean.
- Never let a change rewrite a user's notes behind their back: every write goes through
  `lorewright_core::tx`, so it is checked, atomic and can be undone.
- Write user-facing text in plain, short sentences.

By sending a pull request you agree that your work is released under the project's
[MIT licence](LICENSE).
