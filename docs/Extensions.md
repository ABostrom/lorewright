# Extensions

Extensions are plugins other people write. They follow [Zed's extensions](https://zed.dev/docs/extensions/developing-extensions)
piece for piece: a folder with an `extension.toml`, Rust compiled to a WebAssembly component
against a versioned WIT interface, run sandboxed by wasmtime, installed once per user.

Inside Lorewright an extension is an ordinary plugin: its checks join the checker, its commands
join the CLI, its types join the schema, and a vault switches it on or off in
`.lorewright/plugins.toml` like any built-in one (Settings, Plugins in the app;
`lorewright plugins --off <id>` in the CLI).

## What an extension can do (API 0.1)

| Part | Declared in `extension.toml` | Answered by |
|---|---|---|
| Checker rules | `[checks.<id>] kind = "...", level = "warning"` | `Extension::run_check` |
| CLI commands | `[commands.<name>] about = "..."` | `Extension::run_command` |
| Export formats | `[exporters.<name>] about = "..."` | `Extension::run_export` |
| Traits | `types/*.toml` (no code) | nothing: data only |

It reads the vault through `lorewright_extension_api::vault`: note names, paths, components,
fields (raw or as values), body, links, and queries. It cannot write files, reach the network,
read the clock or the environment, or see other vaults. Each call gets a fuel and memory budget:
a loop that never ends stops with "ran out of fuel", a panic stops with "crashed", and the
extension starts afresh on its next call.

Panels, edits, generators and the catalogue come in later API versions; see the
proposal for the order.

## Writing one

```
my-extension/
  extension.toml
  Cargo.toml      # crate-type = ["cdylib"], lorewright_extension_api
  src/lib.rs
  types/          # optional
```

```toml
# extension.toml
id = "my-extension"          # lowercase letters, digits, hyphens
name = "My extension"
version = "0.1.0"
schema_version = 1
authors = ["You <you@example.com>"]
description = "One line on what it does"
repository = "https://github.com/you/my-extension"
kind = "rules"               # view, rules, world or tool

[checks.empty-canon]
kind = "canon note with no text"
level = "warning"
```

```rust
use lorewright_extension_api::{self as lw, Extension, Finding, vault};

struct Mine;

impl Extension for Mine {
    fn new() -> Self {
        Mine
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        match check {
            "empty-canon" => Ok(vault::query("status == canon")?
                .into_iter()
                .filter(|n| vault::body(n).unwrap_or_default().trim().is_empty())
                .map(|n| Finding::new(n, "marked canon but has no text yet"))
                .collect()),
            _ => Err(format!("no check called '{check}'")),
        }
    }
}

lw::register_extension!(Mine);
```

`extensions/status-checks` in this repo is a complete example; `extensions/test-extension` is
the host's test fixture.

## Exporters

An exporter gets the export bundle (the notes picked for one audience, with hidden parts
already cut; its shape is in [Export.md](Export.md)) and returns files. The plugin does the
picking and hiding, so an exporter for a new platform is only the conversion:

```toml
[exporters.csv]
about = "one CSV file per trait, a row per note and a column per field"
```

```rust
use std::collections::BTreeMap;
use lorewright_extension_api::{Extension, OutFile, bundle::Bundle};

impl Extension for CsvExport {
    fn new() -> Self { CsvExport }

    fn run_export(
        &self,
        exporter: &str,
        bundle: &Bundle,
        options: &BTreeMap<String, String>,   // --opt key=value
    ) -> Result<Vec<OutFile>, String> {
        let mut csv = String::from("name,path\r\n");
        for n in &bundle.notes {
            csv.push_str(&format!("{},{}\r\n", n.name, n.path));
        }
        Ok(vec![OutFile::new("notes.csv", csv)])
    }
}
```

Then `lorewright export csv --out <dir>`. `extensions/csv-export` is the whole example (quoting,
one file per trait, `--opt text=yes`). Paths are inside `--out`; one that tries to leave it is
refused. `Note::field(name)` gives a field as text, a list joined with `, `.

## Building and installing

```
rustup target add wasm32-wasip2
lorewright extension build <folder>        # cargo build --target wasm32-wasip2, copies extension.wasm
lorewright extension install-dev <folder>  # build, then load it from that folder from now on
lorewright extension install <folder>      # copy a built folder in, as a catalogue install will
lorewright extension list
lorewright extension uninstall <id>
```

Extensions live in the app's data folder (`%LOCALAPPDATA%\Lorewright\extensions` on Windows,
`~/.local/share/Lorewright/extensions` on Linux): `installed/<id>/` and `dev.toml`.
`LOREWRIGHT_EXTENSIONS_DIR` moves it. A dev extension takes the place of an installed one with
the same id. After rebuilding a dev extension, restart the app (the CLI picks it up at once).

## Versions

The interface is `crates/extension-api/wit/since_v0.1.0/extension.wit`, package
`lorewright:extension@0.1.0`. As in Zed, a change to the interface is a new `since_vX` folder,
and the host keeps running extensions built for the older ones (`API_VERSIONS` in
`lorewright-extension-host`). `schema_version` in `extension.toml` versions the manifest the same
way.

## How it is built

| Crate | What it holds |
|---|---|
| `crates/extension-api` (`lorewright_extension_api`) | The WIT, the `Extension` trait, `register_extension!`, the `vault` functions. What extension authors depend on. |
| `crates/extension-host` (`lorewright-extension-host`) | wasmtime and an empty WASI, the `vault` host functions, budgets, `extension.toml`, the install folders, and `ExtensionPlugin`, which registers an extension as a `Plugin`. |

Extensions start lazily: nothing is compiled until a check or command first calls one.
