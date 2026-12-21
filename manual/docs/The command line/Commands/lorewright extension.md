---
components: [command]
status: done
summary: "Extensions: plugins other people write, run sandboxed (docs/Extensions.md)"
area: "[[The command line]]"
usage: "lorewright extension <command>"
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
`lorewright extension <command>`

### extension build

`lorewright extension build <dir>`

Build an extension folder's Rust code for wasm32-wasip2 into its extension.wasm.

| Argument | What |
|---|---|
| `<dir>` | The extension's folder (holds extension.toml) |

*It changes the computer.*

### extension catalogue

`lorewright extension catalogue`

The catalogue's extensions, and which are installed or have an update.

### extension get

`lorewright extension get <id>`

Install (or update) an extension from the catalogue by id.

| Argument | What |
|---|---|
| `<id>` | The extension's id in the catalogue |

*It changes the computer.*

### extension install

`lorewright extension install <dir>`

Install a built extension folder (extension.toml, extension.wasm, types/) for this user.

| Argument | What |
|---|---|
| `<dir>` | The built extension's folder |

*It changes the computer.*

### extension install-dev

`lorewright extension install-dev <dir>`

Build an extension folder and load it from there from now on, while you write it.

| Argument | What |
|---|---|
| `<dir>` | The extension's folder |

*It changes the computer.*

### extension list

`lorewright extension list`

The extensions installed on this computer, and where from.

### extension pack

`lorewright extension pack <dir> --out <path>`

Pack a built extension folder as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's index.json (what the catalogue's CI runs).

| Argument | What |
|---|---|
| `<dir>` | The built extension's folder |
| `--out <path>` | The catalogue folder (required) |

*It changes the computer.*

### extension uninstall

`lorewright extension uninstall <id>`

Remove an extension by id (a dev extension is only forgotten, never deleted).

| Argument | What |
|---|---|
| `<id>` | The extension's id |

*It changes the computer.*

### extension update

`lorewright extension update`

Install every catalogue update for the extensions installed here.

*It changes the computer.*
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
