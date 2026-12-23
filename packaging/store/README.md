# Lorewright in the Microsoft Store

Windows warns about the installer on the releases page because it isn't signed. The Store signs the
package it publishes, for free, so a copy installed from there brings no warning.
`scripts/store-package.ps1` makes that package (an `.msix`) from the same build as the installer.

## The first time

1. Open a developer account at <https://storedeveloper.microsoft.com> as an **individual**. It is
   free, and asks for a photo ID and a selfie.
2. In Partner Center, add an app (MSIX) and reserve the name **Lorewright**.
3. Copy **Package/Identity/Name**, **Package/Identity/Publisher** and
   **PublisherDisplayName** from **Product identity** into `AppxManifest.xml`, over the stand-ins.
   They are not secret: every published package shows them.
4. Release as below, with the listing text further down.

## Every release

1. Push the `v*` tag. When its run of the **release** workflow is done, download
   **Lorewright-Store** from the run's page and unzip it.
2. In Partner Center, start a submission, upload the `.msix` and submit it. Certification can take a
   few days; the Store then updates everyone's copy.

## The listing

- **Category:** Productivity. **Price:** free.
- **Privacy policy:** <https://github.com/ABostrom/lorewright/blob/main/PRIVACY.md>
- **Website:** <https://github.com/ABostrom/lorewright>
- **Support:** <https://github.com/ABostrom/lorewright/issues>

**Short description**

> A free editor for worldbuilders and game masters. Your world stays in plain Markdown files, and
> Lorewright keeps the people, places and events in it connected.

**Description**

> Lorewright is a free, open source editor for worldbuilders and game masters. Your notes are plain
> Markdown files in a folder of your own, so nothing locks them in, and a folder you already use
> with another Markdown app opens as it is.
>
> Tell Lorewright what a note is (a character, a town, a faction, an event) and it gives the note the
> right fields, keeps links between notes going both ways and points out what doesn't add up.
>
> From the same notes you get a map, a timeline, family trees, a graph of how everything connects,
> handouts for your players and a website of your world that leaves the game master's secrets out.
>
> Every change can be undone, even after a restart, and renaming a note updates every link to it.
>
> Publishing and syncing with a git repository need Git for Windows, which is a separate free
> download. Everything else works without it.

**Why it needs `runFullTrust`** (asked for in the submission options)

> Lorewright is a desktop (Win32) program written in Rust. It opens and saves Markdown files in the
> folder the user chooses, watches that folder for changes made by other programs, and runs the
> user's own Git for syncing when they set that up.

**Notes for certification**

> No account is needed. Start the app, choose "Open vault…" and pick any folder of Markdown (.md)
> files. An example is the `manual` folder of https://github.com/ABostrom/lorewright (Code, Download
> ZIP). Plugins are WebAssembly modules that run in a sandbox with no network access and work only
> on the notes in the open folder.

## Signing the installer itself

The installer on the releases page stays unsigned for now. What was looked at, in December 2026:

- **[SignPath Foundation](https://signpath.org/terms)** signs open source programs for free.
  Lorewright meets its rules on licence and builds, but it also asks for "a certain verifiable
  reputation", and turns down projects without an established user base. Apply once
  Lorewright has users to point to. Its terms also want a "Code signing policy" section on the
  project's page, and a person to approve each signing.
- **[Azure Artifact Signing](https://learn.microsoft.com/azure/trusted-signing/quickstart)** takes
  individuals only in the USA and Canada.
- **[Certum's open source certificate](https://shop.certum.eu/open-source-code-signing-on-simplysign.html)**
  costs about €49 and takes individuals. It puts the holder's legal name on every copy, and Windows
  still warns until enough people have installed copies signed with it.
