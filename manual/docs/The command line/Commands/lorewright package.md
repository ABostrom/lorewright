---
components: [command]
status: done
summary: "Packages: plugins of the 2.0 interface, run in a sandbox"
area: "[[The command line]]"
usage: "lorewright package <command>"
group: extensions
writes: "yes"
in_app: "[[Plugins page]]"
see_also:
  - "[[Packages]]"
  - "[[Write a package]]"
  - "[[Extension catalogue]]"
---
# lorewright package

Packages: plugins of the 2.0 interface, run in a sandbox. Start one, build it, share it and install it (docs/Packages.md).

## Usage

%% help: start %%
`lorewright package <command>`

### package build

`lorewright package build <dir> [--out <folder>]`

Build a plugin's crate, or a workspace of them, into packages: a folder each, with plugin.toml and plugin.wasm.

| Argument | What |
|---|---|
| `<dir>` | The crate's folder |
| `--out <folder>` | Where the packages go, each in a folder named after its id (default: target/packages in the crate's folder) |

*It writes files outside the notes.*

### package catalogue

`lorewright package catalogue`

The packages in the catalogue, and which are installed or have an update.

### package get

`lorewright package get <id>`

Install a package from the catalogue, or update it.

| Argument | What |
|---|---|
| `<id>` | The package's id in the catalogue |

*It changes the computer.*

### package install

`lorewright package install <dir>`

Install a plugin from its folder, for every vault on this computer.

| Argument | What |
|---|---|
| `<dir>` | The crate's folder, or a built package's |

A crate is built first. Install it again to update it

*It changes the computer.*

### package list

`lorewright package list`

The packages installed on this computer, and any this Lorewright can't run.

### package new

`lorewright package new <dir> [--lorewright <folder>]`

Start a plugin: a small Rust crate that builds, runs and has a test.

| Argument | What |
|---|---|
| `<dir>` | The folder to make |
| `--lorewright <folder>` | Build it with the plugin kit of this checkout of Lorewright instead of the published one |

The folder's name is the plugin's id

*It writes files outside the notes.*

### package pack

`lorewright package pack <dir> --out <folder>`

Pack a plugin as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's index.json (what the catalogue's CI runs).

| Argument | What |
|---|---|
| `<dir>` | The crate's folder, or a built package's |
| `--out <folder>` | The catalogue folder (required) |

A crate is built first

*It writes files outside the notes.*

### package uninstall

`lorewright package uninstall <id>`

Remove an installed plugin.

| Argument | What |
|---|---|
| `<id>` | The plugin's id |

*It changes the computer.*

### package update

`lorewright package update`

Install every update the catalogue has for the packages installed here.

*It changes the computer.*
%% help: end %%

## Examples

```
lorewright package new word-count
lorewright package install word-count
lorewright package list
lorewright package pack word-count --out catalogue
lorewright package update
```

## Notes

See [[Packages]], [[Write a package]], [[Extension catalogue]].
