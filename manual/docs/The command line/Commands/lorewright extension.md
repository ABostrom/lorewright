---
components: [command]
status: done
summary: "Extensions: plugins other people write, run sandboxed (docs/Extensions.md)"
area: "[[The command line]]"
usage: "lorewright extension <COMMAND>"
group: extensions
writes: "yes"
in_app: "[[Plugins page]]"
see_also:
  - "[[Extensions]]"
  - "[[Extension catalogue]]"
---
# lorewright extension

Extensions: plugins other people write, run sandboxed (docs/Extensions.md).

## Usage

%% help: start %%
```text
Extensions: plugins other people write, run sandboxed (docs/Extensions.md)

Usage: lorewright extension [OPTIONS] <COMMAND>

Commands:
  list         The extensions installed on this computer, and where from
  build        Build an extension folder's Rust code for wasm32-wasip2 into its extension.wasm
  install-dev  Build an extension folder and load it from there from now on, while you write it
  install      Install a built extension folder (extension.toml, extension.wasm, types/) for this user
  uninstall    Remove an extension by id (a dev extension is only forgotten, never deleted)
  catalogue    The catalogue's extensions, and which are installed or have an update
  get          Install (or update) an extension from the catalogue by id
  update       Install every catalogue update for the extensions installed here
  pack         Pack a built extension folder as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's index.json (what the catalogue's CI runs)
  help         Print this message or the help of the given subcommand(s)

Options:
```
%% help: end %%

## Examples

```
lorewright extension list
lorewright extension install-dev extensions/status-checks
lorewright extension catalogue
lorewright extension update
```

## Notes

See [[Extensions]], [[Extension catalogue]].
