---
components: [concept]
status: done
summary: Plugins anyone can write, as sandboxed WebAssembly, installed once per user
area: "[[Plugins and extensions]]"
see_also:
  - "[[Write an extension]]"
  - "[[Extension catalogue]]"
  - "[[lorewright extension]]"
covers:
  - crates/extension-api/**
  - crates/extension-host/**
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Extensions

## In short

An extension is a folder with an `extension.toml` and Rust compiled to a WebAssembly component
against a versioned interface. Lorewright runs it sandboxed (wasmtime). Inside Lorewright it is an
ordinary plugin: its checks join the checker, its commands the CLI, its formats `export`, its
traits the schema, and a vault switches it like any other.

## Details

**What one can bring** (API 0.1):

| Part | Declared in `extension.toml` | Answered by |
|---|---|---|
| Checker rules | `[checks.<id>] kind = "...", level = "warning"` | `Extension::run_check` |
| CLI commands | `[commands.<name>] about = "..."` | `Extension::run_command` |
| Export formats | `[exporters.<name>] about = "..."` | `Extension::run_export` |
| [[Actions]] (undoable edits) | `[actions.<id>] label = "...", about = "..."`, optional `traits = [...]`, `selection = true` | `Extension::run_action` |
| Reading the code repository | `capabilities = ["repo"]` | `lorewright_extension_api::repo` |
| Traits | `types/*.toml` (no code) | nothing: data only |

**The sandbox.** It reads the vault through `lorewright_extension_api::vault`: note names, paths,
traits, fields, body, links and queries. It cannot write files, reach the network, read the clock
or the environment, or see other vaults. Each call has a fuel and memory budget: a loop that never
ends stops with "ran out of fuel", a panic with "crashed", and the extension starts afresh next
call. Extensions start lazily: nothing is compiled until a check or command first calls one.

**Capabilities** beyond reading notes are asked for in `extension.toml` and shown before install.
The first is `repo`: the code repository the vault documents, read-only, file names and history
only, never contents ([[code-wiki]]).

**Where they live**: the app's data folder (`%LOCALAPPDATA%\Lorewright\extensions` on Windows,
`~/.local/share/Lorewright/extensions` on Linux): `installed/<id>/` and `dev.toml` for dev
extensions loaded from their source folder. `LOREWRIGHT_EXTENSIONS_DIR` moves it.

**Versions**: the interface is `crates/extension-api/wit/since_v0.1.0/extension.wit`, package
`lorewright:extension@0.1.0`. A change to it is a new `since_vX` folder, and the host keeps running
extensions built for older ones. API 0.1 isn't frozen until the public catalogue opens.

An extension never writes a file: an action returns the edits it wants, and Lorewright makes them.
Panels and generators come in later API versions.
