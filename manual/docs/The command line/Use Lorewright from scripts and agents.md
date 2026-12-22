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

Lorewright was built to be automated from the start: the command line does what the app does to your
notes, through the same code, so a script gets the same two-way links, checks and undo. With the app open
on the vault, you see each change as it lands.

**There is no MCP server, because an agent doesn't need one.** It runs commands and writes code that
runs commands, and reads only what it asked for.

Put `lorewright` on the `PATH` ([[Install Lorewright]]; on Windows it is called `lorewright-cli`). Add
`--json` to every call whose answer a program reads. The examples are the example world's.

## Steps

1. **Give the agent the skill.** `lorewright agents --write` puts an Agent Skills `SKILL.md` and a
   full command reference into the vault (`.claude/skills/lorewright/` for Claude Code,
   `.agents/skills/lorewright/` for Codex and Gemini CLI, and a pointer in `AGENTS.md` and
   `GEMINI.md`). The agent then knows every command this vault has, its plugins' included.
   `lorewright commands --json` gives the same list to a script: every command's usage,
   arguments, defaults, examples and what it changes.
2. **Orient.** `lorewright stats` for the shape of the vault; `lorewright rules` and the
   `.types/` folder for what kinds of note exist.
3. **Read narrowly.** Ask for exactly what you need:

   ```
   lorewright context Harrowmouth                  # fields, headings, links in and out, in one call
   lorewright get Harrowmouth --fields province,leadership
   lorewright get Harrowmouth --section Overview
   lorewright query 'settlement && province == [[Greyfen]]' --select size --json
   lorewright refs Harrowmouth --json             # who mentions it, with the sentence
   ```

4. **Change through commands**, never by editing files directly, so two-way links, `updated:` and
   the checks all apply:

   ```
   lorewright set Harrowmouth size city
   lorewright write Harrowmouth --section History --append "Walled in 1."
   lorewright new character "Aldric Vey" --from "Millford" --set role=head
   ```

5. **Try first.** `--dry-run` on any of them prints the diff.
6. **For anything bigger, write code.** Read with `--json`, work out the changes, and send them as one
   plan ([[Plans]]), so they stand or fall together and one undo takes them all back:

   ```python
   import json, subprocess

   def lorewright(*args, **more):
       done = subprocess.run(["lorewright", *args, "--json"], capture_output=True, text=True, encoding="utf-8", **more)
       return json.loads(done.stdout or done.stderr)

   # Mark every place nobody is written into yet.
   homes = {p["location"].strip("[]") for p in lorewright("query", "character", "--select", "location")}
   empty = [s["name"] for s in lorewright("query", "settlement") if s["name"] not in homes]
   plan = [{"op": "add", "note": name, "field": "tags", "items": ["needs-people"]} for name in empty]
   print(lorewright("apply", "-", "--dry-run", input="\n".join(map(json.dumps, plan))))
   ```

7. **Check.** `lorewright check --json`. A change that would add errors was already refused; this
   is for what was there before.
8. **Undo** with `lorewright undo` if it went wrong. The app shares the journal.

**Ask, don't invent.** A blank field is better than a plausible made-up fact; `lorewright gen ...
--each <trait>` and `lorewright missing` show what the lore hasn't settled yet.
