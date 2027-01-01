# Testing

| What | How |
|---|---|
| Unit and integration tests | `cargo test --workspace` |
| Everything CI runs | `scripts/ci-local.sh` (fmt, clippy `-D warnings`, tests, the web build) |
| The commands the README and manual show | `scripts/manual-examples.py`, on the example world |
| The built-in plugins as packages, as a release runs them | `scripts/check-packages.sh`, after `cargo build -p lorewright` |
| Plus the end-to-end tests | `scripts/ci-local.sh --e2e` |
| Build and publish a release | `scripts/release-local.sh` (below) |
| Speed | `lorewright check --profile`, and [Performance.md](Performance.md) |

`ci-local.sh` stops at the first failure and names the step. Use it whenever GitHub Actions can't
run, and say in the pull request that it passed.

## Releases

`release.yml` builds and publishes a pre-release (the "latest" channel) on every push to `main`,
and a stable release on every `v*` tag, to this repo's releases, where installed copies look for
updates. Copies installed before the repo went public look in `ABostrom/lorewright-releases`
instead; while the repository variable `RELEASES_REPO` is set, each build goes there too, so
they update once onto a build that looks here.

`mac.yml` then builds the Mac app, tries it with `scripts/try-mac-app.sh`, and adds it to the release.
It also runs on a pull request that changes the Mac parts, with all the tests on a Mac.

`scripts/release-local.sh` is the fallback when Actions can't run. It builds what `release.yml`
builds, on Linux (or WSL), and publishes it to this repo: the Velopack installer and update package that installed copies
update to, plus the zip and the Linux CLI on the "latest" pre-release. `--setup` installs the tools
once (MinGW, Wine, .NET and vpk, wasm-bindgen), `--no-publish` only builds into `dist/`, and
`--stable` publishes the version in `Cargo.toml` as a stable release. Claude's cloud sessions may
build but not create releases: there, build with `--no-publish`, copy `dist/` (and the script) to a
machine signed in to `gh` (Git Bash on Windows is fine) and run `--publish-only` there.

The Windows app is cross-compiled for `x86_64-pc-windows-gnu`. GPUI's Direct3D shaders are compiled
by Microsoft's `fxc.exe` (from the Windows SDK package on nuget.org) under Wine, so they match a
Windows build byte for byte; they are cached per `gpui_renderer_d3d11` version. The release workflow
now runs only on `v*` tags or by hand, since a Windows build for every pull request used up the
Actions allowance.

## End-to-end tests

`tests/e2e/` drives the real programs on a small invented vault, which `make-vault.py` writes fresh
for every run (eleven notes, a painted map, dated events, a handout and a two-villager generator).

**Web** (`node tests/e2e/web.mjs`): builds the site twice with `lorewright site` (everything, and
`--public`), serves it, and drives it in headless Chromium (Playwright):

- Go to note (Ctrl K) opens a note, and a wikilink follows;
- the map draws every place, and a pin opens its note;
- the timeline draws its strip and pans when dragged;
- the public build hides what the wiki hides;
- a handout exports with the GM's parts left off;
- no page throws a script error.

**Desktop** (`node tests/e2e/desktop.mjs`): starts the app on a virtual display (Xvfb) with a fresh
home folder, presses keys with xdotool and finds buttons by reading the screen (tesseract), so the
tests don't hard-code where anything is:

- the vault opens, and Go to note opens a note;
- search inside notes finds a note from a misspelt description;
- an edit typed in Markdown view reaches the file on Ctrl S;
- a broken link written by another program shows in the problem count, and goes when it is mended;
- the timeline and the map show;
- dragging a place on the map in Edit map, then Save, moves it in `maps/world.json`;
- Generate, household, Create notes writes two new people and leaves the vault with no problems;
- shortcuts still work after a view covers the note being typed in;
- finding Lineage on the Plugins page and turning it off takes the Family panel away, and switching it on puts it
  back in the same tab;
- the widget gallery draws every widget, and Publish and Note history read git through the app;
- swapping to another vault and back saves what was typed and gives each vault its own tabs;
- the app logs no errors.

Each suite prints `ok` or `FAIL` per flow and exits non-zero if any failed. Pictures and diffs go to
`/tmp/lorewright-e2e` (`E2E_OUT` changes it).

`end-to-end.yml` runs both on GitHub each night that `main` has changed, and on a pull request that
changes these tests. A failed run keeps its pictures for two weeks.

## Screenshot checks

Key screens are compared with `tests/e2e/baselines/*.png` using ImageMagick's `compare`. A screen
passes when, with both pictures blurred a little, at most 0.5% of its pixels differ by more than 12%.
So font smoothing and a blinking caret don't fail it, but a moved panel or a missing map does. A failure leaves a `.diff.png`.

After a deliberate change to the look, refresh the baselines and look at them before committing:

```
node tests/e2e/web.mjs --update
node tests/e2e/desktop.mjs --update
```

The baselines are taken on Linux (Xvfb with Mesa's software Vulkan, and headless Chromium), so run
the suites there; other systems draw fonts differently.

## What the tests need

Rust (stable), Node 18+, Playwright with Chromium (`npm i playwright`, `npx playwright install
chromium`), Python 3 with Pillow, Xvfb, xdotool, ImageMagick and `tesseract-ocr`. With no GPU,
the app needs Mesa's lavapipe (`mesa-vulkan-drivers`); the desktop suite uses it when it's there.
Handout pictures use Playwright's Chromium unless `LOREWRIGHT_BROWSER` names another browser.
