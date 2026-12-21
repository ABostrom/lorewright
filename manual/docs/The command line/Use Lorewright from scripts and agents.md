---
components: [guide]
status: done
summary: Read narrowly, change through commands, check, and undo if needed
area: "[[The command line]]"
audience: scripter
uses:
  - "[[Command line basics]]"
  - "[[Plans]]"
  - "[[lorewright context]]"
  - "[[lorewright refs]]"
  - "[[lorewright query]]"
  - "[[lorewright write]]"
  - "[[lorewright check]]"
  - "[[lorewright agents]]"
  - "[[lorewright commands]]"
---
# Use Lorewright from scripts and agents

## Before you start

Put `lorewright` on the `PATH` (on Windows, the app's `lorewright-cli.exe`). Add `--json` to every
call whose answer a program reads.

## Steps

0. **Give the agent the skill.** `lorewright agents --write` puts an Agent Skills `SKILL.md` and a
   full command reference into the vault (`.claude/skills/lorewright/` for Claude Code,
   `.agents/skills/lorewright/` for Codex and Gemini CLI, and a pointer in `AGENTS.md` and
   `GEMINI.md`). The agent then knows every command this vault has, its plugins' included.
   `lorewright commands --json` gives the same list to a script: every command's usage,
   arguments, defaults, examples and what it changes.
1. **Orient.** `lorewright stats` for the shape of the vault; `lorewright rules` and the
   `.types/` folder for what kinds of note exist.
2. **Read narrowly.** Ask for exactly what you need:

   ```
   lorewright context "Lion's Rest"                  # fields, headings, links in and out, in one call
   lorewright get "Lion's Rest" --fields province,leadership
   lorewright get "Lion's Rest" --section History
   lorewright query 'settlement && province == [[Vasir]]' --select size --json
   lorewright refs "Lion's Rest" --json             # who mentions it, with the sentence
   ```

3. **Change through commands**, never by editing files directly, so two-way links, `updated:` and
   the checker gate all apply:

   ```
   lorewright set "Lion's Rest" size city
   lorewright write "Lion's Rest" --section History --append "Walled in 2A 450."
   lorewright new character "Ammon Vey" --from "Old Ashstead" --set role=head
   ```

   Related edits go in one [[Plans]] file, so they stand or fall together.
4. **Try first.** `--dry-run` on any of them prints the diff.
5. **Check.** `lorewright check --json`. A change that would add errors was already refused; this
   is for what was there before.
6. **Undo** with `lorewright undo` if it went wrong. The app shares the journal.

**Ask, don't invent.** A blank field is better than a plausible made-up fact; `lorewright gen ...
--each <trait>` and `lorewright missing` show what the lore hasn't settled yet.
