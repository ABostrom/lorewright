---
components: [guide]
status: done
summary: Get the app and the command-line tool on Windows or Linux
area: "[[Getting started]]"
audience: everyone
uses:
  - "[[Updates]]"
next: "[[Open a vault]]"
---
# Install Lorewright

## Before you start

Builds are published on GitHub at
[ABostrom/lorewright](https://github.com/ABostrom/lorewright/releases). The
**latest** pre-release is built from every change to the main branch; tagged releases are the
stable ones.

## Steps

**Windows, installed (recommended).** Download `Lorewright-win-Setup.exe` and run it. It installs
for you alone (no administrator prompt), adds a Start menu entry and keeps itself up to date: see
[[Updates]]. The installer isn't signed yet, so Windows may say it "protected your PC": choose
**More info**, then **Run anyway**. If there is no **Run anyway**, Smart App Control is on, and it
blocks unsigned programs.

**Windows, portable.** Download `Lorewright-windows-x64.zip`, unzip it anywhere and run
`Lorewright.exe`. A portable copy never updates itself; download a new zip when you want one.

**The command line.** The Windows app ships the tool beside it as `lorewright-cli.exe`
(`%LOCALAPPDATA%\Lorewright\current\lorewright-cli.exe` for an installed copy). On Linux, download
`lorewright-linux-x64.tar.gz`, unpack it and put `lorewright` on your `PATH` (a link to it will do), leaving the `packages` folder
beside it: those are its plugins. Check it with:

```
lorewright --version
lorewright --help
```

**From source.** See [[Build from source]].

## What next

[[Open a vault]].
