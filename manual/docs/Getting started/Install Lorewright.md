---
components: [guide]
status: done
summary: Get the app and the command-line tool on Windows, a Mac or Linux
area: "[[Getting started]]"
audience: everyone
uses:
  - "[[Updates]]"
next: "[[Open a vault]]"
---
# Install Lorewright

## Before you start

Builds are published on GitHub at
[ABostrom/lorewright](https://github.com/ABostrom/lorewright/releases). Take the one at the **top** of
that page and open its **Assets**: it is built from the newest change. The one GitHub labels *Latest*
is the last numbered release, which is older.

## Steps

**Windows, installed (recommended).** Download `Lorewright-win-Setup.exe` and run it. It installs
for you alone (no administrator prompt), adds a Start menu entry and keeps itself up to date: see
[[Updates]]. The installer isn't signed yet, so Windows may say it "protected your PC": choose
**More info**, then **Run anyway**. If there is no **Run anyway**, Smart App Control is on, and it
blocks unsigned programs.

**Windows, portable.** Download
[`Lorewright-windows-x64.zip`](https://github.com/ABostrom/lorewright/releases/download/latest/Lorewright-windows-x64.zip), unzip it anywhere and run
`Lorewright.exe`. A portable copy never updates itself; download a new zip when you want one.

**Mac (beta).** It needs macOS 12 or newer, on an Apple or Intel Mac. It has only been tried on
GitHub's build machines, so please
[report](https://github.com/ABostrom/lorewright/issues) what doesn't work.

1. Download `Lorewright-osx-Setup.pkg` from the newest release that has one, and open it. macOS
   says it can't check who made it, because Lorewright isn't registered with Apple yet. Close that
   message.
2. In System Settings, Privacy & Security, scroll down to Security and click **Open Anyway**. The
   button is there for about an hour after you tried to open the file.
3. Go through the installer. The app is in Applications, and keeps itself up to date.

**Linux.** Download `Lorewright.AppImage`, allow it to run and open it:

```
chmod +x Lorewright.AppImage
./Lorewright.AppImage
```

It is the whole app in one file, for 64-bit PCs with Ubuntu 22.04, Debian 12, Fedora 36 or anything newer, and it
keeps itself up to date where it is. If it says it needs FUSE, install your system's `fuse3` package, or run it with
`--appimage-extract-and-run`. It needs a graphics driver with Vulkan or OpenGL, which desktop systems come with.

**The command line.** The Windows app ships the tool beside it as `lorewright-cli.exe`
(in `%LOCALAPPDATA%\Lorewright\current` for an installed copy). Add that folder to your `PATH`, and type
`lorewright-cli` wherever this manual says `lorewright`. The Mac app has it inside; link to it with
`sudo ln -s /Applications/Lorewright.app/Contents/MacOS/lorewright-cli /usr/local/bin/lorewright`. On Linux, download
[`lorewright-linux-x64.tar.gz`](https://github.com/ABostrom/lorewright/releases/download/latest/lorewright-linux-x64.tar.gz), unpack it and put `lorewright` on your `PATH` (a link to it will do), leaving the `packages` folder
beside it: those are its plugins. Check it with:

```
lorewright --version
lorewright --help
```

**From source.** See [[Build from source]].

## What next

[[Open a vault]].
