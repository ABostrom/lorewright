---
components: [area]
status: done
summary: The manual's front page
order: 0
pages: []
see_also:
  - "[[Getting started]]"
---
# Lorewright

Lorewright is an editor for worlds kept as plain Markdown notes. Every note stays an ordinary `.md`
file with YAML frontmatter and `[[wikilinks]]`, so other Markdown apps, git and any text editor still read the
vault. On top of that, Lorewright knows what each note *is*: a town, a person, a war. That knowledge
gives you typed forms instead of raw YAML, links that stay true both ways, a checker that catches
mistakes as you type, queries, maps, a timeline, family trees, generators, handouts and a website.

It was built to be automated, too: everything it does to a note, a [[The command line|command]] does as
well, and a script or an AI agent drives it by writing code
([[Use Lorewright from scripts and agents]]).
This manual is itself a Lorewright vault. Open the `manual` folder of the Lorewright repository in
the app and every page here is a typed note: guides, concepts, panels, commands, plugins, files and
checker rules, linked both ways and checked by the same checker it describes.

## Overview

| Part | What's in it |
|---|---|
| [[Getting started]] | Install the app, open a vault, take the tour, bring a world in from another program |
| [[Writing notes]] | Notes, links, sections, pictures; the editor and its friends |
| [[Traits and fields]] | Teaching Lorewright what your notes are: `.types/`, fields, two-way links |
| [[Finding things]] | Go to note, search, the content browser, queries, saved views, the graph |
| [[The checker]] | What the checker reports, every rule, and how to fix findings |
| [[Maps]] | The world map, maps of places, placing and filling regions |
| [[Time and history]] | Dates, ages, the timeline and the calendar |
| [[Story tools]] | Claims and secrets, family trees, titles, generators, handouts |
| [[Sharing and publishing]] | Git sync, the website, exports for game engines and Foundry VTT |
| [[The command line]] | `lorewright`, for scripts and AI agents |
| [[Writing and using plugins]] | Every built-in plugin, and writing your own |
| [[The app]] | Panels, workspaces, keys, settings and updates |
| [[Working on Lorewright]] | Building from source, tests, speed and releases |

## Start here

New to Lorewright: [[Install Lorewright]], choose **Try the example world**, then [[Take the tour]].

With notes in another app already: [[Coming from another Markdown app]] says what carries over and what's new.

Writing scripts or letting an AI agent work on a vault: [[Use Lorewright from scripts and agents]].
