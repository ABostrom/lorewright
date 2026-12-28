#!/usr/bin/env python3
"""Write the manual's command pages from the CLI's own help.

    python3 scripts/manual-commands.py [--cli path/to/lorewright] [--check]

Each `lorewright` command gets a page in `manual/docs/The command line/Commands/`, named
`lorewright <command>`. A page that exists keeps its own prose: only its frontmatter's generated
keys (summary, usage, plugin, group, writes) and the block between `%% help: start %%` and
`%% help: end %%` are rewritten. `--check` writes nothing and exits 1 when a page is missing or out
of date, for CI.

It asks `lorewright commands --json` first (every command and sub-command with its usage,
arguments, examples and effect); a CLI without that command is read through `lorewright --help`
and `lorewright <command> --help` instead. Run it in a vault with the default plugins on (the
manual is one), so plugin commands are listed.
"""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MANUAL = REPO / "manual"
PAGES = MANUAL / "docs" / "The command line" / "Commands"

# What the help can't say: which plugin note a command belongs to, its group, whether it writes,
# and the app panel that does the same. Keys are command names.
PLUGIN_NOTE = {
    "graph": "Graph", "timeline": "Timeline plugin", "calendar": "Calendar plugin",
    "lineage": "Lineage", "ties": "Ties", "knowledge": "Knowledge", "roles": "Roles",
    "map": "Map plugin", "generate": "Generate plugin", "handout": "Handout plugin",
    "publish": "Publish plugin", "lore-rules": "Lore rules",
    "rpg": "RPG world pack", "vault-rules": "Vault rules", "gm-notes": "GM notes",
    "history": "History plugin", "tasks": "Task board",
    "system-map": "System map", "conversations": "Conversations", "whiteboard": "Whiteboard",
    "beliefs": "Beliefs", "continuity": "Continuity",
    "inventory": "Inventory", "storyboard": "Storyboard",
}
GROUP = {
    "get": "read", "outline": "read", "context": "read", "stats": "read", "history": "read",
    "query": "find", "missing": "find", "orphans": "find", "mentions": "find", "views": "find",
    "refs": "find", "around": "find", "chains": "find", "find": "find",
    "set": "change", "add": "change", "remove": "change", "rename": "change", "move": "change",
    "move-folder": "change", "new": "change", "write": "change", "retype": "change",
    "apply": "change", "undo": "change",
    "check": "check", "rules": "check", "fix": "check", "callouts": "check",
    "actions": "change", "act": "change", "task": "change", "tasks": "find", "systems": "find",
    "family": "ties", "kin": "ties", "relation": "ties", "path": "ties", "ties": "ties",
    "sides": "ties", "tensions": "ties", "titles": "ties",
    "claims": "knowledge", "lies": "knowledge", "believes": "knowledge",
    "who-knows": "knowledge", "view-as": "knowledge",
    "conversations": "knowledge", "conversation": "knowledge",
    "knowledge": "knowledge", "knows": "knowledge", "stance": "knowledge",
    "whiteboards": "find", "whiteboard": "change",
    "inventory": "find", "move-item": "change", "rumours": "find",
    "stories": "find", "story": "change",
    "timeline": "time", "when": "time", "between": "time", "alive": "time", "date": "time",
    "dates": "time", "calendar": "time",
    "maps": "maps", "trace": "maps", "here": "maps",
    "build": "build", "types-rust": "build",
    "site": "share", "export": "share", "handout": "share", "handouts": "share",
    "status": "share", "pull": "share", "publish": "share", "sync": "share",
    "settle": "share",
    "gen": "generate",
    "plugins": "plugins", "package": "plugins",
    "agents": "other", "commands": "other",
}
WRITES = {
    "set", "add", "remove", "rename", "move", "move-folder", "new", "write", "retype", "apply",
    "undo", "fix", "act", "build", "gen", "maps", "date", "dates", "publish", "pull", "sync", "settle", "plugins",
    "package", "views", "mentions", "site", "export", "handout", "handouts", "types-rust",
    "restore",
}
PANEL = {
    "act": "Command palette", "actions": "Command palette",
    "get": "Note editor", "write": "Note editor", "context": "Details", "set": "Details",
    "add": "Details", "remove": "Details", "retype": "Details", "mentions": "Details",
    "new": "New note dialog", "rename": "Outliner", "move": "Outliner", "move-folder": "Outliner",
    "query": "Content Browser", "views": "Content Browser",
    "refs": "Graph panel", "around": "Graph panel", "chains": "Graph panel",
    "find": "Search",
    "family": "Family panel", "kin": "Family panel", "relation": "Family panel",
    "tensions": "Family panel",
    "claims": "Claims panel", "lies": "Claims panel", "believes": "Claims panel",
    "who-knows": "Claims panel", "view-as": "Claims panel",
    "timeline": "Timeline", "when": "Timeline", "between": "Timeline", "alive": "Timeline",
    "date": "Timeline", "calendar": "Calendar",
    "maps": "Map panel", "trace": "Map panel", "here": "Map panel",
    "gen": "Generate panel", "handout": "Handout panel", "handouts": "Handout panel",
    "status": "Publish and Pull", "pull": "Publish and Pull", "publish": "Publish and Pull",
    "sync": "Publish and Pull", "settle": "Resolve sync conflicts", "plugins": "Plugins page", "package": "Plugins page",
    "versions": "Note history", "compare": "Note history", "restore": "Note history",
    "deleted": "Note history", "since": "Note history",
}
# The page that explains the idea behind a command.
SEE = {
    "check": ["The checker", "Fix vault problems"], "rules": ["Rules file"],
    "callouts": ["Callouts and comments", "Hiding from the public"],
    "fix": ["One-way link", "Fix vault problems", "Actions"],
    "actions": ["Actions"], "act": ["Actions"],
    "query": ["Queries"], "views": ["Saved views"], "apply": ["Plans"],
    "set": ["Fields", "Two-way links"], "add": ["Fields"], "remove": ["Fields"],
    "new": ["New note dialog", "Traits"], "retype": ["Traits", "Add a trait to many notes"],
    "rename": ["Rename and move notes"], "move": ["Rename and move notes"],
    "move-folder": ["Rename and move notes"], "write": ["Sections"], "get": ["Sections"],
    "outline": ["Sections"], "mentions": ["Link unlinked mentions"],
    "undo": ["Undo and the journal"], "history": ["Undo and the journal"],
    "refs": ["Find links between two notes"], "around": ["Find links between two notes"],
    "chains": ["Find links between two notes"], "find": ["Search", "Search a vault"],
    "kin": ["Kin"], "relation": ["Kin"], "family": ["Draw a family tree"], "ties": ["Ties"],
    "sides": ["Ties"], "tensions": ["Ties"], "path": ["Ties"], "titles": ["Roles and titles"],
    "claims": ["Claims and truth"], "lies": ["Claims and truth"], "believes": ["Claims and truth"],
    "who-knows": ["Claims and truth"], "view-as": ["Keep secrets with claims"],
    "timeline": ["Dates", "Date your history"], "when": ["Dates"], "between": ["Dates"],
    "alive": ["Dates"], "date": ["Dates"], "dates": ["Dates"],
    "calendar": ["Calendar file", "Set up a calendar"],
    "maps": ["Map files", "Nested maps", "Region fill"], "trace": ["Map panel"],
    "here": ["Map points"], "build": ["Place maps", "Build file"],
    "gen": ["Generators", "Generator files"], "site": ["Website", "Hiding from the public"],
    "export": ["Exports"], "handout": ["Handouts"], "handouts": ["Print handouts for a session"],
    "status": ["Sync"], "pull": ["Sync"], "publish": ["Sync"], "sync": ["Sync", "Sync settings"],
    "settle": ["Resolve sync conflicts", "Sync between computers"],
    "plugins": ["Plugins", "Plugins file"],
    "package": ["Packages", "Write a package", "Plugin catalogue"],
    "types-rust": ["Field types"], "stats": ["Command line basics"],
    "agents": ["Use Lorewright from scripts and agents"],
    "commands": ["Use Lorewright from scripts and agents", "Update this manual"],
    "context": ["Use Lorewright from scripts and agents"], "missing": ["Fix vault problems"],
    "orphans": ["Fix vault problems"],
}
# Plugin commands, by the plugin that brings them, for a CLI that has no `commands --json` to say so.
PLUGIN_CMD = {
    "family": "lineage", "kin": "ties", "relation": "ties", "path": "ties", "ties": "ties",
    "sides": "ties", "tensions": "ties", "refs": "graph", "around": "graph", "chains": "graph",
    "find": "graph", "titles": "roles", "claims": "knowledge", "lies": "knowledge", "believes": "knowledge",
    "who-knows": "knowledge", "view-as": "knowledge", "export": "export", "handout": "handout",
    "handouts": "handout", "calendar": "calendar", "versions": "history", "compare": "history",
    "restore": "history", "deleted": "history", "since": "history",
    "status": "publish", "pull": "publish", "publish": "publish", "sync": "publish",
    "settle": "publish",
    "timeline": "timeline", "when": "timeline", "between": "timeline", "alive": "timeline",
    "date": "timeline", "dates": "timeline", "maps": "map", "trace": "map", "here": "map",
    "gen": "generate",
}
# Starting examples for a new page (the page keeps its own once written).
EXAMPLES = {
    "check": ["lorewright check --summary", "lorewright check --only \"Places/Greyfen\"", "lorewright check --json", "lorewright check --profile"],
    "get": ["lorewright get Harrowmouth", "lorewright get Harrowmouth --fields province,size", "lorewright get Harrowmouth --section Overview", "lorewright get Harrowmouth --body"],
    "outline": ["lorewright outline Harrowmouth"],
    "context": ["lorewright context Harrowmouth", "lorewright context Harrowmouth --json"],
    "query": ["lorewright query 'settlement && size >= town' --select province,size", "lorewright query 'character && spouse == \"\"' --count", "lorewright query --view \"Towns\" --limit 10"],
    "set": ["lorewright set Ashwick size village", "lorewright set Ashwick province Greyfen", "lorewright set controlled_by Tidewardens --where 'settlement && province == [[Greyfen]]'"],
    "add": ["lorewright add \"Salt Company\" leadership \"Linnet Quill\"", "lorewright add tags reviewed --where 'waterway && kind == river'"],
    "remove": ["lorewright remove \"Salt Company\" leadership \"Linnet Quill\"", "lorewright remove tags draft --where 'status == canon'"],
    "rename": ["lorewright rename Ashwick \"Ashwick Ford\"", "lorewright rename Millford \"Old Millford\" --alias"],
    "move": ["lorewright move \"Ashwick Ford\" Places/Greyfen", "lorewright move Places/Greyfen --where 'settlement && province == [[Greyfen]]'"],
    "move-folder": ["lorewright move-folder Places World/Places"],
    "new": ["lorewright new settlement Ashwick", "lorewright new settlement Millford --from Greyfen", "lorewright new character \"Aldric Vey\" --in People --set role=head age=40"],
    "write": ["lorewright write Ashwick --section Overview \"Built where the old ford was.\"", "lorewright write Ashwick --section Overview --append \"Flooded in 212.\"", "cat body.md | lorewright write Ashwick --whole -"],
    "retype": ["lorewright retype Ashwick --add region", "lorewright retype --where 'feature && kind contains forest' --add region"],
    "apply": ["lorewright apply plan.jsonl --dry-run", "lorewright apply plan.jsonl", "lorewright apply --help"],
    "missing": ["lorewright missing --limit 20"],
    "orphans": ["lorewright orphans --only Places"],
    "mentions": ["lorewright mentions \"River Carrow\"", "lorewright mentions \"River Carrow\" --first --link", "lorewright mentions --all --limit 20"],
    "stats": ["lorewright stats", "lorewright stats --json"],
    "plugins": ["lorewright plugins", "lorewright plugins --on rpg", "lorewright plugins --off graph,timeline"],
    "rules": ["lorewright rules"],
    "callouts": ["lorewright callouts", "lorewright callouts --css > callouts.css"],
    "package": ["lorewright package new word-count", "lorewright package install word-count", "lorewright package list", "lorewright package pack word-count --out catalogue", "lorewright package update"],
    "build": ["lorewright build", "lorewright build --steps place-maps,world-map", "lorewright build --note Harrowmouth", "lorewright build --dry-run"],
    "site": ["lorewright site --out site", "lorewright site --out site --public --repo you/your-world"],
    "views": ["lorewright views list", "lorewright views run \"Towns\" --select province,size", "lorewright views save \"Towns\" 'settlement && size >= town'", "lorewright views rm \"Towns\""],
    "history": ["lorewright history"],
    "undo": ["lorewright undo", "lorewright undo --forget"],
    "types-rust": ["lorewright types-rust --out src/fields.rs"],
    "actions": ["lorewright actions", "lorewright actions \"Wren Marrin\""],
    "act": ["lorewright act link-kin-both-ways --note \"Wren Marrin\" --dry-run", "lorewright act link-kin-both-ways --note \"Wren Marrin\""],
    "fix": ["lorewright fix --all --dry-run", "lorewright fix --all", "lorewright fix one-way-link:3f9a2c1b=unlist"],
    "gen": ["lorewright gen list", "lorewright gen village --from Greyfen --seed 7 --save draft.json", "lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json", "lorewright gen --request draft.json --lock", "lorewright gen village --each region"],
    "here": ["lorewright here 0.42,0.61"],
    "trace": ["lorewright trace 0.31,0.40 0.36,0.52", "lorewright trace 0.2,0.3 0.4,0.5 --map Harrowmouth"],
    "maps": ["lorewright maps list", "lorewright maps new Harrowmouth plan.jpg", "lorewright maps place Harrowmouth \"Old Gate\" --at 0.41,0.63", "lorewright maps find \"Old Gate\"", "lorewright maps fill 0.19,0.69 --save Greyfen"],
    "status": ["lorewright status", "lorewright status --json"],
    "pull": ["lorewright pull"],
    "publish": ["lorewright publish -m \"Ashwick's history\" \"docs/Places/Ashwick.md\""],
    "sync": ["lorewright sync -m \"Evening's writing\"", "lorewright sync --no-push", "lorewright sync --refs"],
    "settle": ["lorewright settle", "lorewright settle Harrowmouth=theirs,both", "lorewright settle Greyfen=mine --theirs"],
    "timeline": ["lorewright timeline", "lorewright timeline --where event --from 100 --to 215"],
    "when": ["lorewright when \"The Drowning\""],
    "between": ["lorewright between 94 212 --where event", "lorewright between \"The Drowning\" \"The Hanging of the Iron Gate\""],
    "alive": ["lorewright alive 212", "lorewright alive \"The Drowning\" --where 'affiliation contains [[Tidewardens]]'"],
    "date": ["lorewright date set \"The Drowning\" \"212 Stormgate 15\"", "lorewright date set \"The Drowning\" \"212 Stormgate 16\" --end"],
    "dates": ["lorewright dates migrate --dry-run", "lorewright dates migrate"],
    "family": ["lorewright family \"Isolde Marrin\"", "lorewright family \"Isolde Marrin\" --steps 2"],
    "kin": ["lorewright kin \"Isolde Marrin\" --up 2 --down 1"],
    "relation": ["lorewright relation \"Edda Marrin\" \"Wren Marrin\""],
    "path": ["lorewright path \"Isolde Marrin\" \"Salt Company\"", "lorewright path \"Isolde Marrin\" \"Salt Company\" --via affiliation,rival_factions"],
    "ties": ["lorewright ties \"Isolde Marrin\" --json"],
    "sides": ["lorewright sides Tidewardens", "lorewright sides Tidewardens \"Salt Company\""],
    "tensions": ["lorewright tensions"],
    "refs": ["lorewright refs Greyfen", "lorewright refs Greyfen --depth 2 --where character"],
    "around": ["lorewright around Greyfen --depth 2", "lorewright around Greyfen --fields province,inside --no-text"],
    "find": ["lorewright find \"sea walls\"", "lorewright find gate --where event", "lorewright find who paid for the gate"],
    "chains": ["lorewright chains \"Isolde Marrin\" \"Salt Company\"", "lorewright chains \"Isolde Marrin\" \"Salt Company\" --max 5 --short"],
    "titles": ["lorewright titles", "lorewright titles \"Aldric Vey\""],
    "claims": ["lorewright claims \"The Drowning\""],
    "lies": ["lorewright lies", "lorewright lies --by \"Tobias Quill\""],
    "believes": ["lorewright believes \"Salt Company\"", "lorewright believes \"Salt Company\" --false"],
    "who-knows": ["lorewright who-knows \"The Drowning#^gate-rotten\""],
    "view-as": ["lorewright view-as \"Salt Company\" \"The Drowning\""],
    "export": ["lorewright export", "lorewright export json --out ../lore-export", "lorewright export foundry --out ../pack --where 'region || settlement' --audience public"],
    "handout": ["lorewright handout \"A Letter from Wren\"", "lorewright handout \"A Letter from Wren\" --out letter.png --style aged", "lorewright handout \"A Letter from Wren\" --check"],
    "handouts": ["lorewright handouts", "lorewright handouts --campaign \"The Broken Wall\" --export png", "lorewright handouts --from \"Session 2\" --export pdf"],
    "calendar": ["lorewright calendar", "lorewright calendar day 212 Stormgate 15", "lorewright calendar month 212 Stormgate", "lorewright calendar add \"212 Stormgate 15\" 40 days", "lorewright calendar between \"212 Stormgate 15\" and \"215 Lambing 1\""],
}
GLOBAL = re.compile(r"^\s+(--root|--json|--dry-run|--force|-q, --quiet|-h, --help|-V, --version)\b")


def find_cli(args):
    if "--cli" in args:
        return args[args.index("--cli") + 1]
    for c in (os.environ.get("LOREWRIGHT"), REPO / "target/release/lorewright",
              REPO / "target/debug/lorewright", shutil.which("lorewright")):
        if c and Path(c).exists():
            return str(c)
    sys.exit("no lorewright CLI: build it (cargo build --release -p lorewright) or pass --cli")


def run(cli, *a):
    r = subprocess.run([cli, "--root", str(MANUAL), *a], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def from_json(cli):
    """`lorewright commands --json`: one entry per command and sub-command. Sub-commands
    (`maps place`) are folded into their parent's page."""
    out = run(cli, "commands", "--json")
    if not out:
        return None
    items = json.loads(out)["commands"]
    tops, subs = {}, {}
    for c in items:
        name = c["name"]
        if name == "help":
            continue
        top, _, sub = name.partition(" ")
        (subs.setdefault(top, []) if sub else tops.setdefault(top, [])).append(c)
    for top in subs:
        if top not in tops:
            # A command that is only its sub-commands (`maps list`, `maps new`...).
            about = (run(cli, top, "--help") or "").strip().splitlines()
            tops[top] = [{"name": top, "summary": about[0] if about else "",
                          "usage": f"lorewright {top} <command>", "source": subs[top][0].get("source", "built-in"),
                          "effect": "read", "arguments": []}]
    cmds = []
    for name, [c] in sorted(tops.items()):
        src = c.get("source", "")
        plugin = src.split(" ", 1)[1] if src.startswith("plugin ") else None
        writes = c.get("effect") not in (None, "read") or bool(c.get("effect_with"))
        for sc in subs.get(name, []):
            writes = writes or sc.get("effect") not in (None, "read")
        cmds.append({
            "name": name,
            "about": c.get("summary") or "",
            "usage": c.get("usage") or f"lorewright {name}",
            "help": render(c, subs.get(name, [])),
            "markdown": True,
            "examples": c.get("examples") or [],
            "plugin": plugin,
            "writes": writes,
        })
    return cmds


def cell(s):
    return (s or "").replace("|", "\\|").replace("\n", " ")


def render(c, subs):
    """A command's help as Markdown: usage, arguments, details, then each sub-command."""
    out = []

    def one(c, level):
        out.append(f"`{c['usage']}`")
        out.append("")
        if level and c.get("summary"):
            out.append(c["summary"][:1].upper() + c["summary"][1:].rstrip(".") + ".")
            out.append("")
        args = [a for a in c.get("arguments", []) if a.get("name") not in ("--help", "-h")]
        if args:
            out.extend(["| Argument | What |", "|---|---|"])
            for a in args:
                n = a["name"]
                if a.get("kind") == "positional":
                    shown = f"<{n}>" + ("..." if a.get("repeatable") else "")
                elif a.get("value"):
                    shown = f"{n} <{a['value']}>"
                else:
                    shown = n
                extra = []
                if a.get("default") and "default" not in (a.get("help") or ""):
                    extra.append(f"default {a['default']}")
                if a.get("required") and a.get("kind") != "positional":
                    extra.append("required")
                h = cell(a.get("help")) + (f" ({', '.join(extra)})" if extra else "")
                out.append(f"| `{cell(shown)}` | {h} |")
            out.append("")
        details = (c.get("details") or "").strip()
        if details and not details.startswith(("Arguments:", "Options:", "Usage:")):
            out.extend([details, ""])
        elif details:
            tail = [l for l in details.splitlines() if l.strip() and not l.startswith((" ", "Arguments:", "Options:"))]
            if tail:
                out.extend([" ".join(tail), ""])
        effect = c.get("effect")
        if effect and effect != "read":
            word = {"write": "changes the vault", "files": "writes files outside the notes", "git": "runs git",
                    "computer": "changes the computer"}.get(effect, effect)
            out.extend([f"*It {word}.*", ""])
        elif c.get("effect_with"):
            out.extend([f"*Read-only, unless `{c['effect_with']}` is given.*", ""])

    one(c, 0)
    for sc in sorted(subs, key=lambda x: x["name"]):
        out.append(f"### {sc['name']}")
        out.append("")
        one(sc, 1)
    return "\n".join(out).rstrip()


def from_help(cli):
    top = run(cli, "--help") or ""
    cmds = []
    section = None
    for line in top.splitlines():
        if line.startswith("Commands:"):
            section = "core"
            continue
        if line.startswith("Plugin commands"):
            section = "plugin"
            continue
        if not line.strip() or not line.startswith("  "):
            if line.strip() and not line.startswith(" "):
                section = None if not line.startswith(("Commands", "Plugin")) else section
            continue
        m = re.match(r"^  (\S+)\s{2,}(.*)$", line)
        if not m or section is None or m.group(1) == "help":
            continue
        name = m.group(1)
        h = run(cli, name, "--help") or ""
        if section == "plugin":
            # Plugin commands answer "lorewright <name> <usage>: <about>".
            first = h.strip().splitlines()[0] if h.strip() else f"lorewright {name}"
            usage, _, about = first.partition(": ")
            usage = re.sub(rf"^lorewright {re.escape(name)} {re.escape(name)}\b", f"lorewright {name}", usage)
            help_text = h.strip()
        else:
            u = re.search(r"^Usage: (.*)$", h, re.M)
            usage = u.group(1).replace(" [OPTIONS]", "") if u else f"lorewright {name}"
            about = m.group(2)
            help_text = "\n".join(l for l in h.strip().splitlines() if not GLOBAL.match(l))
        cmds.append({"name": name, "about": about.strip(), "usage": usage.strip(),
                     "help": help_text.strip(), "examples": [],
                     "plugin": PLUGIN_CMD.get(name),
                     "writes": None})
    return cmds


def first_sentence(s):
    s = re.sub(r"`", "", s.strip())
    s = re.split(r"(?<=[.!?])\s|\. `|:\s+`", s)[0].rstrip(".")
    return s[:1].upper() + s[1:] if s else s


def yaml_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def frontmatter(c):
    name = c["name"]
    writes = c["writes"]
    if writes is None:
        writes = name in WRITES
    lines = ["components: [command]", "status: done",
             f"summary: {yaml_str(first_sentence(c['about']))}",
             'area: "[[The command line]]"']
    plugin = PLUGIN_NOTE.get(c["plugin"] or "")
    if plugin:
        lines.append(f'plugin: "[[{plugin}]]"')
    lines.append(f"usage: {yaml_str(c['usage'])}")
    lines.append(f"group: {GROUP.get(name, 'other')}")
    lines.append(f'writes: "{"yes" if writes else "no"}"')
    if name in PANEL:
        lines.append(f'in_app: "[[{PANEL[name]}]]"')
    see = SEE.get(name, [])
    if see:
        lines.append("see_also:")
        lines += [f'  - "[[{s}]]"' for s in see]
    return lines


GENERATED = ("summary", "plugin", "usage", "group", "writes", "in_app")


def help_block(c):
    if c.get("markdown"):
        out = ["%% help: start %%", c["help"]]
    else:
        out = ["%% help: start %%", "```text", c["help"] or c["usage"], "```"]
    out.append("%% help: end %%")
    return "\n".join(out)


def new_page(c):
    see = SEE.get(c["name"], [])
    more = ", ".join(f"[[{s}]]" for s in see)
    about = c["about"].strip().rstrip(".")
    examples = EXAMPLES.get(c["name"]) or c["examples"] or [c["usage"]]
    body = [f"# lorewright {c['name']}", "", about[:1].upper() + about[1:] + ".", "", "## Usage", "",
            help_block(c), "", "## Examples", "", "```", *examples, "```", "", "## Notes", ""]
    body.append(f"See {more}." if more else "Global flags: [[Command line basics]].")
    return "---\n" + "\n".join(frontmatter(c)) + "\n---\n" + "\n".join(body) + "\n"


def refresh(text, c):
    """Rewrite the generated keys and the help block, keeping everything else."""
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    fm_old, body = m.group(1).split("\n"), text[m.end():]
    fresh = {l.split(":", 1)[0]: l for l in frontmatter(c) if not l.startswith(" ")}
    kept, seen, skip = [], set(), False
    for line in fm_old:
        key = line.split(":", 1)[0] if not line.startswith(" ") else None
        if key is not None:
            skip = False
            if key in GENERATED:
                seen.add(key)
                if key in fresh:
                    kept.append(fresh[key])
                continue
        elif skip:
            continue
        kept.append(line)
    for key in GENERATED:
        if key not in seen and key in fresh:
            kept.append(fresh[key])
    block = help_block(c)
    if "%% help: start %%" in body:
        body = re.sub(r"%% help: start %%.*?%% help: end %%", lambda _: block, body, flags=re.S)
    return "---\n" + "\n".join(kept) + "\n---\n" + body


def main():
    args = sys.argv[1:]
    cli = find_cli(args)
    cmds = from_json(cli) or from_help(cli)
    if not cmds:
        sys.exit("the CLI listed no commands")
    PAGES.mkdir(parents=True, exist_ok=True)
    stale = []
    for c in sorted(cmds, key=lambda c: c["name"]):
        path = PAGES / f"lorewright {c['name']}.md"
        old = path.read_text(encoding="utf-8") if path.exists() else None
        new = refresh(old, c) if old else new_page(c)
        if new != old:
            stale.append(path.name)
            if "--check" not in args:
                path.write_text(new, encoding="utf-8")
    word = "out of date" if "--check" in args else "written"
    print(f"{len(cmds)} commands, {len(stale)} pages {word}")
    for s in stale:
        print(f"  {s}")
    if "--check" in args and stale:
        sys.exit(1)


if __name__ == "__main__":
    main()
