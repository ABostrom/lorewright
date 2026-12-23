"""Arms: ways an agent could answer a task. Each runs real commands in the vault and keeps every
command and its output, so cost is measured on what an agent would have read.

  grep        link-aware grep: find, grep and cat, allowing for the ways a link can be written
              (narrow patterns, -l where it only needs file names, reading only what it must)
  naive-grep  literal grep: the same without those allowances. Exact-case patterns, and a line
              that links a note and also names it counts as linked
  one-off     one script per question, as an agent that writes code would: a single pipeline where
              one is enough, else a short Python program that reads every link in one pass. The
              whole script is paid for on every question
  saved-script  one helper file (vault_helper.py) that answers every family, written into the vault
              once. Its text is a one-time cost, reported beside the questions, not in them
  lorewright  the Lorewright CLI, reading its --json output (more verbose than its text output,
              so this arm's cost is if anything overstated)
  lorewright-text  the same commands, costed on their text output
  talon       talon (github.com/seanmozeik/talon), an outside vault CLI built for agents, used
              the way its own agent guide says: --agent output, read/related/meta/inspect/search.
              Lexical mode only (--fast): no embedding server. Its graph holds body links only,
              so typed links in frontmatter reach it only through `meta`. What it calls missing
              links is the nearest it has to unlinked mentions.
  obsidiantools  obsidiantools (github.com/mfarragher/obsidiantools), an outside Python library for
              vaults: one short script a question, calling the library for its graph and fields.
  lorewright-script  a short shell script that calls Lorewright and prints only the final answer,
              where a question takes several calls; else as lorewright-names.

An arm answers from the outputs alone, with perfect reasoning: the benchmark measures what the
tools let an agent find and what it costs to read, not how well a model reasons. (A live-agent
arm, where a model drives the tools itself, is the next layer; see bench/README.md.)
"""
from __future__ import annotations

import json
import os
import re
import shlex
import subprocess
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

LINK = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]")


TROUBLE = re.compile(r"(^|\n)(\S*(grep|find|awk|sed|xargs|bash|comm|python3?|lorewright)\S*: |error|Traceback)", re.I)


@dataclass
class Call:
    cmd: str
    out: str
    secs: float


@dataclass
class Run:
    answer: object = None  # None: the method gave no answer (an empty set is an answer)
    calls: list = field(default_factory=list)
    failed: str | None = None
    warned: bool = False  # a command printed an error, or the budget ran out: the asker could tell


class Shell:
    """Runs commands in the vault and keeps each command and its output. `shown` maps a long
    executable path to the short name an agent would type, so the transcript (and its cost)
    reads `lorewright refs ...`, not a build folder's path."""

    def __init__(self, root: Path, run: Run, shown: dict | None = None):
        self.root, self.run, self.shown = root, run, shown or {}

    def __call__(self, cmd: str) -> str:
        t = time.perf_counter()
        p = subprocess.run(["bash", "-c", cmd], cwd=self.root, capture_output=True, text=True,
                           encoding="utf-8", errors="replace")
        out = p.stdout + p.stderr
        if TROUBLE.search(p.stderr):
            self.run.warned = True
        for long, short in self.shown.items():
            cmd = cmd.replace(long, short)
        self.run.calls.append(Call(cmd, out, time.perf_counter() - t))
        return out


def q(s: str) -> str:
    return shlex.quote(s)


def stem(path: str) -> str:
    return Path(path.strip()).stem


def name_in(m: re.Match) -> str:
    """The note a link names. A reader of [[Folder/Name]] knows that the note is called Name."""
    return m.group(1).rsplit("/", 1)[-1]


def frontmatter(text: str) -> dict[str, list[str]]:
    """Field -> link targets, read from a note's text as an agent would."""
    out: dict[str, list[str]] = {}
    lines = text.split("\n")
    if not lines or lines[0].strip() != "---":
        return out
    key = None
    for line in lines[1:]:
        if line.strip() == "---":
            break
        if not line.startswith((" ", "-")) and ":" in line:
            key, val = line.split(":", 1)
            out[key] = [name_in(m) for m in LINK.finditer(val)]
        elif key:
            out[key] += [name_in(m) for m in LINK.finditer(line)]
    return out


def others(names, note) -> frozenset:
    """The question asks for other notes, so a walk that comes back to its start leaves it out."""
    return frozenset(n for n in (x.rsplit("/", 1)[-1] for x in names) if n.lower() != note.lower())


def body_links(text: str) -> list[str]:
    parts = text.split("\n---\n", 1)
    return [name_in(m) for m in LINK.finditer(parts[1] if len(parts) > 1 else text)]


# --- grep ------------------------------------------------------------------------------------

class Grep:
    name = "grep"
    MAX_CALLS = 400

    def __init__(self, root: Path):
        self.root = root
        self._paths = None

    def find(self, sh: Shell, name: str) -> str | None:
        # -iname: a link may spell the name in another case ([[ledger core]]).
        out = sh(f"find docs -iname {q(name + '.md')}").strip().split("\n")
        return out[0] if out and out[0] else None

    def run(self, task) -> Run:
        r = Run()
        sh = Shell(self.root, r)
        try:
            r.answer = getattr(self, task.family)(sh, **task.args)
        except Exception as e:  # an arm that breaks scores zero on that task
            r.failed = f"{type(e).__name__}: {e}"
        return r

    def lookup(self, sh, note, field):
        p = self.find(sh, note)
        if not p:
            return frozenset()  # no such note
        out = sh(f"grep -A20 -E {q('^' + field + ':')} {q(p)}")
        vals = frontmatter("---\n" + out.split("\n---")[0] + "\n---").get(field, [])
        return frozenset(vals)

    def refs(self, sh, note):
        pat = r"\[\[" + re.escape(note) + r"(\||#|\]\])"
        out = sh(f"grep -rliE --include='*.md' {q(pat)} docs")
        return frozenset(stem(x) for x in out.split("\n") if x.strip() and stem(x) != note)

    def _links(self, sh, name, fields_only):
        """Neighbours of a note, both ways: read it, and grep for notes that link to it."""
        p = self.find(sh, name)
        out = set()
        if p:
            text = sh(f"cat {q(p)}")
            fm = frontmatter(text)
            out |= {t for vs in fm.values() for t in vs}
            if not fields_only:
                out |= set(body_links(text))
        if fields_only:
            pat = r'^(\s+- |[a-z_]+: )"\[\[' + re.escape(name) + r'(\||\]\])'
        else:
            pat = r"\[\[" + re.escape(name) + r"(\||#|\]\])"
        back = sh(f"grep -rliE --include='*.md' {q(pat)} docs")
        out |= {stem(x) for x in back.split("\n") if x.strip()}
        return {x for x in out if x.lower() != name.lower()}

    def path(self, sh, a, b):
        seen, frontier, d = {a.lower()}, [a], 0
        while frontier and len(sh.run.calls) < self.MAX_CALLS:
            d += 1
            nxt = []
            for x in frontier:
                for y in sorted(self._links(sh, x, fields_only=False)):  # in order, so a run can be repeated
                    if y.lower() == b.lower():
                        return d
                    if y.lower() not in seen:
                        seen.add(y.lower())
                        nxt.append(y)
                if len(sh.run.calls) >= self.MAX_CALLS:
                    break
            frontier = nxt
        if frontier:  # out of commands with notes still to read: no answer, and it knows
            sh.run.warned = True
            return None
        return "none"

    def neighbourhood(self, sh, note, kind, depth):
        seen, frontier = {note}, {note}
        for _ in range(depth):
            frontier = {y for x in frontier for y in self._links(sh, x, fields_only=True)} - seen
            seen |= frontier
        cand = sorted(seen - {note})
        if not cand:
            return frozenset()
        files = [p for p in (self._paths_of(sh, cand)) if p]
        out = sh("grep -l -F " + q(f"components: [{kind}]") + " " + " ".join(q(f) for f in files)) if files else ""
        return frozenset(stem(x) for x in out.split("\n") if x.strip())

    def _paths_of(self, sh, names):
        # One listing of every note, read once, then matched by name (as an agent would keep it).
        if self._paths is None:
            listing = sh("find docs -name '*.md'")
            self._paths = {stem(x).lower(): x for x in listing.split("\n") if x.strip()}
        return [self._paths.get(n.lower()) for n in names]

    def filter(self, sh, kind, f1, x, f2, y):
        p1 = "^" + f1 + r': "\[\[' + re.escape(x) + r'(\||\]\])'
        files = [f for f in sh(f"grep -rlE --include='*.md' {q(p1)} docs").split("\n") if f.strip()]
        if not files:
            return frozenset()
        out = sh(f"grep -H -A12 -E {q('^(components|' + f2 + '):')} " + " ".join(q(f) for f in files))
        hits = set()
        cur, in_f2, kind_ok = None, False, {}
        for line in out.split("\n"):
            m = re.match(r"^(.*\.md)[:-](.*)$", line)
            if not m:
                continue
            f, rest = m.group(1), m.group(2)
            if rest.startswith("components:"):
                kind_ok[f] = f"[{kind}]" in rest
                in_f2 = False
            elif rest.startswith(f2 + ":"):
                in_f2 = True
                if f"[[{y}]]" in rest:
                    hits.add(f)
            elif in_f2 and rest.startswith("  - "):
                if f"[[{y}]]" in rest:
                    hits.add(f)
            else:
                in_f2 = False
        return frozenset(stem(f) for f in hits if kind_ok.get(f))

    def ancestors(self, sh, note, field, depth):
        up, frontier = set(), [note]
        for _ in range(depth):
            nxt = []
            for x in frontier:
                p = self.find(sh, x)
                if not p:
                    continue
                vals = frontmatter(sh(f"cat {q(p)}")).get(field, [])
                nxt += [v for v in vals if v not in up]
                up |= set(vals)
            frontier = nxt
        return others(up, note)

    def missing(self, sh):
        # Link targets and file names, both lower-cased: links resolve in any case.
        out = sh("comm -23 <(grep -rhoE --include='*.md' '\\[\\[[^]|#]+' docs | sed 's/\\[\\[//' "
                 "| tr '[:upper:]' '[:lower:]' | sort -u) <(find docs -name '*.md' -printf '%f\\n' "
                 "| sed 's/\\.md$//' | tr '[:upper:]' '[:lower:]' | sort -u)")
        return frozenset(x for x in out.split("\n") if x.strip())

    def unlinked(self, sh, note):
        # Lines naming it, with every [[link]] cut out first, so a line that links it and also
        # names it in plain words still counts.
        out = sh(f"grep -rnwF --include='*.md' {q(note)} docs | sed -E 's/\\[\\[[^]]*\\]\\]//g' "
                 f"| grep -wF {q(note)}")
        return frozenset(stem(l.split(":", 1)[0]) for l in out.split("\n")
                         if l.strip() and stem(l.split(":", 1)[0]) != note
                         and not l.split(":", 2)[-1].startswith("# "))

    def phrase(self, sh, phrase):
        out = sh(f"grep -rliF --include='*.md' {q(phrase)} docs")
        return frozenset(stem(x) for x in out.split("\n") if x.strip())

    # The five families below are asked only in the hard set.

    def chain(self, sh, note, fields):
        now = {note}
        for f in fields:
            files = [p for p in (self.find(sh, x) for x in sorted(now)) if p]
            now = {v for p in files for v in frontmatter(sh(f"cat {q(p)}")).get(f, [])}
        return frozenset(now)

    def common(self, sh, a, b):
        return self.refs(sh, a) & self.refs(sh, b)

    LOWER = "| tr '[:upper:]' '[:lower:]' "

    def orphans(self, sh):
        out = sh(f"comm -13 <(grep -rhoE --include='*.md' '\\[\\[[^]|#]+' docs | sed 's/\\[\\[//' {self.LOWER}| sort -u) "
                 f"<(find docs -name '*.md' -printf '%f\\n' | sed 's/\\.md$//' {self.LOWER}| sort -u)")
        return frozenset(x for x in out.split("\n") if x.strip())

    def unset(self, sh, kind, field):
        files = [f for f in sh(f"grep -rlF --include='*.md' {q(f'components: [{kind}]')} docs").split("\n") if f.strip()]
        if not files:
            return frozenset()
        out = sh(f"grep -H -A1 -E {q('^' + field + ':')} " + " ".join(q(f) for f in files))
        held = {m.group(1) for m in re.finditer(r"(?m)^(.*?\.md)[:-].*\[\[", out)}
        return frozenset(stem(f) for f in files if f not in held)

    def tagged(self, sh, tag):
        out = sh(f"grep -rliE --include='*.md' {q(f'(^tags:.*[ ,[]|#){tag}([],/ ]|$)')} docs")
        return frozenset(stem(x) for x in out.split("\n") if x.strip())


class Naive(Grep):
    """Literal grep: matches a note's name exactly as typed, and drops any line that links the note
    when looking for plain mentions. Everything else is as link-aware grep."""
    name = "naive-grep"
    LOWER = ""

    def refs(self, sh, note):
        out = sh(f"grep -rlF --include='*.md' {q('[[' + note + ']]')} docs")
        out += sh(f"grep -rlF --include='*.md' {q('[[' + note + '|')} docs")
        return frozenset(stem(x) for x in out.split("\n") if x.strip() and stem(x) != note)

    def missing(self, sh):
        out = sh("comm -23 <(grep -rhoE --include='*.md' '\\[\\[[^]|#]+' docs | sed 's/\\[\\[//' "
                 "| sort -u) <(find docs -name '*.md' -printf '%f\\n' | sed 's/\\.md$//' | sort -u)")
        return frozenset(x for x in out.split("\n") if x.strip())

    def unlinked(self, sh, note):
        out = sh(f"grep -rnwF --include='*.md' {q(note)} docs | grep -vF {q('[[' + note)}")
        return frozenset(stem(l.split(":", 1)[0]) for l in out.split("\n")
                         if l.strip() and stem(l.split(":", 1)[0]) != note)


# --- scripts ---------------------------------------------------------------------------------

def rx(s: str) -> str:
    """`s` for a grep -E or -P pattern: only what is special there is escaped, as a person would."""
    return re.sub(r"([.^$*+?()\[\]{}|\\])", r"\\\1", s)


class OneOff(Grep):
    """One command per question, with no walking from note to note. Where one pipeline answers the
    question it is a pipeline; where the links have to be followed it is a Python program that
    reads every link in the vault once. Written to be short, because its text is part of the cost,
    and knowing the notes' format, as every method here does. Prints names or paths, nothing else."""
    name = "one-off"

    KEEP = "/^[^ ]/{p=0} "  # awk: a field ends at the next line that is not indented
    ITEM = " +-"            # how a list's line starts

    # Every link, both ways, then a breadth-first search from one note: d holds the distances.
    WALK = """python3 - <<'E'
import re,glob,os
from collections import defaultdict
G=defaultdict(set);K={}
for p in glob.glob('docs/**/*.md',recursive=True):
  a=os.path.basename(p)[:-3];t=open(p).read()%s;K[a.lower()]=a,t
  for b in re.findall(r'\\[\\[([^]|#]+)',t):b=b.lower();G[a.lower()].add(b);G[b].add(a.lower())
d={%r:0};q=list(d)
for x in q:
  for y in G[x]:
    if y not in d:d[y]=d[x]+1;q.append(y)
%s
E"""

    @staticmethod
    def stems(out):
        return frozenset(stem(x) for x in out.split("\n") if x.strip())

    @staticmethod
    def lines(out):
        return frozenset(x for x in out.split("\n") if x.strip())

    def lookup(self, sh, note, field):
        out = sh(f"find docs -iname {q(note + '.md')} -exec awk '{self.KEEP}/^{field}:/{{p=1}} p' {{}} +")
        return frozenset(m.group(1) for m in LINK.finditer(out))

    def refs(self, sh, note):
        return self.stems(sh(f"grep -rliE {q(r'\[\[' + rx(note) + r'(\||#|\])')} docs")) - {note}

    def path(self, sh, a, b):
        out = sh(self.WALK % ("", a.lower(), f"print(d.get({b.lower()!r}))")).strip()
        return int(out) if out.isdigit() else "none" if out == "None" else None

    def neighbourhood(self, sh, note, kind, depth):
        # Fields only: the text before the frontmatter's closing line.
        show = f"print(*[K[x][0] for x in q[1:] if d[x]<={depth} and x in K and '[{kind}]' in K[x][1]],sep='\\n')"
        return self.lines(sh(self.WALK % (".split('\\n---')[0]", note.lower(), show)))

    def filter(self, sh, kind, f1, x, f2, y):
        # f2 is a list: its lines run on from the key, so the last grep reads the file whole (-z).
        many = f"\\n{f2}:.*(\\n{self.ITEM} .*)*\\[\\[" + rx(y) + r"[]|]"
        return self.stems(sh(f"grep -rlZE {q(f'^{f1}: \"\\[\\[' + rx(x) + r'[]|]')} docs | xargs -0r grep -lZ "
                             f"'^components: .{kind}' | xargs -0r grep -lzP {q(many)}"))

    def chain(self, sh, note, fields):
        hop = "f(){ find docs -iname \"$1.md\" -exec awk \"" + self.KEEP + "/^$2:/{p=1} p\" {} + | grep -oP '\\[\\[\\K[^]|]+'; }\n"
        return self.lines(sh(hop + f"f {q(note)} {fields[0]}" + "".join(
            f" | while read -r n; do f \"$n\" {f}; done" for f in fields[1:]) + " | sort -u"))

    def common(self, sh, a, b):
        to = lambda n: q(r"\[\[" + rx(n) + r"(\||#|\])")
        return self.stems(sh(f"grep -rliZE {to(a)} docs | xargs -0r grep -liE {to(b)}")) - {a, b}

    def orphans(self, sh):
        low = "tr A-Z a-z | sort -u"
        return self.lines(sh(f"comm -13 <(grep -rhoP '\\[\\[\\K[^]|#]+' docs | {low}) "
                             f"<(find docs -name '*.md' -printf '%f\\n' | sed 's/\\.md$//' | {low})"))

    def unset(self, sh, kind, field):
        some = f"\\n{field}:.*(\\n{self.ITEM} .*)*\\[\\["
        return self.stems(sh(f"grep -rlZ '^components: .{kind}' docs | xargs -0r grep -LzP {q(some)}"))

    def tagged(self, sh, tag):
        return self.stems(sh(f"grep -rliE {q(f'(^tags:.*[ ,[]|#){tag}([],/ ]|$)')} docs"))

    def ancestors(self, sh, note, field, depth):
        up = f"f(){{ find docs -iname \"$1.md\" -exec awk '{self.KEEP}/^{field}:/{{p=1}} p' {{}} + | grep -oP '\\[\\[\\K[^]|]+'; }}\n"
        step = " | tee /dev/stderr | while read -r n; do f \"$n\"; done"
        return others(self.lines(sh(up + f"f {q(note)}" + step * (depth - 1))), note)

    def missing(self, sh):
        low = "tr A-Z a-z | sort -u"
        return self.lines(sh(f"comm -23 <(grep -rhoP '\\[\\[\\K[^]|#]+' docs | {low}) "
                             f"<(find docs -name '*.md' -printf '%f\\n' | sed 's/\\.md$//' | {low})"))

    def unlinked(self, sh, note):
        # Links are skipped whole, and so is every longer name that holds this one.
        longer = f"find docs -name {q('*' + note + '*.md')} ! -name {q(note + '.md')} -printf '\\\\Q%f|' | sed 's/\\.md|/\\\\E|/g'"
        word = r"(?<!\w)" + rx(note) + r"(?!\w)"
        out = sh(f"L=$({longer})\ngrep -rlP '(\\[\\[.*?\\]\\]|'\"$L\"'\\n)(*SKIP)(*F)|'{q(word)} docs")
        return self.stems(out) - {note}

    def phrase(self, sh, phrase):
        return self.stems(sh(f"grep -rliF {q(phrase)} docs"))


class OneOffRevised(OneOff):
    """Written after the hard set was run: the same scripts, but a field is looked for in the
    frontmatter only, and a list's lines need not be indented."""
    name = "one-off-revised"
    KEEP = "FNR>1&&/^---/{p=0;nextfile} /^[^ -]/{p=0} "
    ITEM = " *-"


class SavedScript(Grep):
    """A helper file an agent wrote once and keeps: every family is one short command."""
    name = "saved-script"
    HELPER = Path(__file__).resolve().parent / "vault_helper.py"

    def __init__(self, root: Path):
        super().__init__(root)
        (root / "v.py").write_text(self.HELPER.read_text())

    @classmethod
    def setup_text(cls) -> str:
        return cls.HELPER.read_text()

    def ask(self, sh, *args):
        out = sh("python3 v.py " + " ".join(q(str(a)) for a in args))
        if "Traceback" in out:
            raise RuntimeError(out.strip().split("\n")[-1])
        return frozenset(x for x in out.split("\n") if x.strip())

    def lookup(self, sh, note, field):
        return self.ask(sh, "get", note, field)

    def refs(self, sh, note):
        return self.ask(sh, "refs", note)

    def path(self, sh, a, b):
        n = next(iter(self.ask(sh, "path", a, b)), "")
        return int(n) if n.isdigit() else n or None

    def neighbourhood(self, sh, note, kind, depth):
        return self.ask(sh, "near", note, kind, depth)

    def filter(self, sh, kind, f1, x, f2, y):
        return self.ask(sh, "query", kind, f"{f1}={x}", f"{f2}={y}")

    def ancestors(self, sh, note, field, depth):
        return others(self.ask(sh, "up", note, field, depth), note)

    def missing(self, sh):
        return self.ask(sh, "missing")

    def unlinked(self, sh, note):
        return self.ask(sh, "unlinked", note)

    def phrase(self, sh, phrase):
        return self.ask(sh, "phrase", phrase)

    def chain(self, sh, note, fields):
        return self.ask(sh, "chain", note, *fields)

    def common(self, sh, a, b):
        return self.ask(sh, "refs", a, b)

    def orphans(self, sh):
        return self.ask(sh, "orphans")

    def unset(self, sh, kind, field):
        return self.ask(sh, "unset", kind, field)

    def tagged(self, sh, tag):
        return self.ask(sh, "tag", tag)


class SavedLinks(SavedScript):
    """Written after the hard set was run, by an adversarial review of the paper: only the reading of links is changed."""
    name = "saved-script-links"
    HELPER = Path(__file__).resolve().parent / "vault_helper_links.py"


class SavedFull(SavedScript):
    """Written after the hard set was run, by an adversarial review of the paper: links, and fields read with PyYAML,
    phrases, aliases and tags."""
    name = "saved-script-full"
    HELPER = Path(__file__).resolve().parent / "vault_helper_full.py"


# --- lorewright ------------------------------------------------------------------------------

class NoSuchNote(Exception):
    """The CLI said the vault has no note of that name: an answer, not a failure."""


class Lorewright:
    name = "lorewright"

    def __init__(self, root: Path, exe: str):
        self.root, self.exe = root, exe

    def run(self, task) -> Run:
        r = Run()
        sh = Shell(self.root, r, {q(self.exe): "lorewright"})
        self.sh = sh
        try:
            r.answer = getattr(self, task.family)(**task.args)
        except NoSuchNote:
            r.answer = frozenset()
        except Exception as e:
            r.failed = f"{type(e).__name__}: {e}"
        return r

    def lw(self, *args) -> dict | list:
        return self.read(self.sh(" ".join([q(self.exe)] + [q(a) for a in args] + ["--json"])))

    @staticmethod
    def read(out):
        res = json.loads(out)
        if isinstance(res, dict) and str(res.get("error", "")).startswith("no note called"):
            raise NoSuchNote(res["error"])
        return res

    @staticmethod
    def names(vals):
        return [name_in(m) for v in (vals if isinstance(vals, list) else [vals or ""]) for m in LINK.finditer(v)]

    def lookup(self, note, field):
        return frozenset(self.names(self.lw("get", note, "--fields", field)["fields"].get(field) or []))

    def refs(self, note):
        return frozenset(r["name"] for r in self.lw("refs", note, "--limit", "1000000")["refs"])

    def path(self, a, b):
        c = self.lw("chains", a, b, "--max", "1", "--len", "12", "--short", "--through-hubs")["chains"]
        return len(c[0]) if c else "none"

    def neighbourhood(self, note, kind, depth):
        d = self.lw("around", note, "--depth", str(depth), "--no-text", "--through-hubs",
                    "--where", kind, "--limit", "1000000")
        return frozenset(n["name"] for n in d["notes"])

    def filter(self, kind, f1, x, f2, y):
        rows = self.lw("query", f"{kind} && {f1} == [[{x}]] && {f2} contains [[{y}]]", "--limit", "1000000")
        return frozenset(r["name"] for r in rows)

    def field_of(self, note, field):
        try:
            return self.names(self.lw("get", note, "--fields", field)["fields"].get(field) or [])
        except NoSuchNote:
            return []

    def ancestors(self, note, field, depth):
        up, frontier = set(), [note]
        for _ in range(depth):
            nxt = []
            for x in frontier:
                vals = self.field_of(x, field)
                nxt += [v for v in vals if v not in up]
                up |= set(vals)
            frontier = nxt
        return others(up, note)

    def missing(self):
        return frozenset(m["name"] for m in self.lw("missing", "--limit", "1000000")["missing"])

    def unlinked(self, note):
        return frozenset(m["name"] for m in self.lw("mentions", note, "--limit", "1000000"))

    def phrase(self, phrase):
        return frozenset(h["name"] for h in self.lw("find", phrase, "--body", "--limit", "1000000")["hits"])

    def chain(self, note, fields):
        now = {note}
        for f in fields:
            now = {v for x in sorted(now) for v in self.field_of(x, f)}
        return frozenset(now)

    def found(self, expr):
        return frozenset(r["name"] for r in self.lw("query", expr, "--limit", "1000000"))

    def common(self, a, b):
        # (`query 'links contains ...'` sees only links in the body.)
        return self.refs(a) & self.refs(b)

    def orphans(self):
        return frozenset(r["name"] for r in self.lw("orphans"))

    def unset(self, kind, field):
        return self.found(f"{kind} && {field} == ''")

    def tagged(self, tag):
        return self.found(f"tags contains {tag}")


class LorewrightText(Lorewright):
    """The same commands, costed on the CLI's text output (what an agent usually reads). The
    answer is still taken from the --json twin of each command, run off the record: the two
    outputs carry the same facts, the text one in fewer words."""
    name = "lorewright-text"

    def lw(self, *args) -> dict | list:
        self.sh(" ".join([q(self.exe)] + [q(a) for a in args]))
        p = subprocess.run([self.exe, *args, "--json"], cwd=self.root, capture_output=True, text=True,
                           encoding="utf-8", errors="replace")
        return self.read(p.stdout + p.stderr)


class LorewrightNames(Lorewright):
    """What the agent skill says to run when names are the answer (builds from 2.0.17-pre.163 on):
    the same questions with --names. The answer is read from exactly what was printed."""
    name = "lorewright-names"

    def ask(self, *args):
        out = self.sh(" ".join([q(self.exe)] + [q(a) for a in args] + ["--names"]))
        if re.match(r"error: no note called", out):
            raise NoSuchNote(out)
        if out.startswith("error:"):
            raise RuntimeError(out.strip())
        # `find` says so when no line holds the phrase, and names the nearest notes: that is no answer.
        return frozenset(x.strip() for x in out.split("\n") if x.strip() and not x.startswith("no line has all of that"))

    def lookup(self, note, field):
        return self.ask("get", note, "--fields", field)

    def refs(self, note):
        return self.ask("refs", note)

    def path(self, a, b):
        # A chain is not a list of names: the text command, answered from its JSON twin.
        args = ["chains", a, b, "--max", "1", "--len", "12", "--short", "--through-hubs"]
        self.sh(" ".join([q(self.exe)] + [q(x) for x in args]))
        p = subprocess.run([self.exe, *args, "--json"], cwd=self.root, capture_output=True, text=True,
                           encoding="utf-8", errors="replace")
        c = self.read(p.stdout + p.stderr)["chains"]
        return len(c[0]) if c else "none"

    def neighbourhood(self, note, kind, depth):
        return self.ask("around", note, "--depth", str(depth), "--no-text", "--through-hubs", "--where", kind)

    def filter(self, kind, f1, x, f2, y):
        return self.found(f"{kind} && {f1} == [[{x}]] && {f2} contains [[{y}]]")

    def field_of(self, note, field):
        try:
            return sorted(self.lookup(note, field))
        except NoSuchNote:
            return []

    def missing(self):
        return self.ask("missing")

    def unlinked(self, note):
        return self.ask("mentions", note)

    def phrase(self, phrase):
        return self.ask("find", phrase, "--body")

    def found(self, expr):
        return self.ask("query", expr)

    def common(self, a, b):
        return self.ask("refs", a, b)

    def orphans(self):
        return self.ask("orphans")


class LorewrightScript(LorewrightNames):
    """How the agent skill says to put a question of several steps: one short script that makes the calls
    and prints only the last answer. The script is paid for on every question. Where one call answers, it
    is that call."""
    name = "lorewright-script"

    def script(self, text, note):
        out = self.sh(text.replace("LW", q(self.exe)))
        if re.match(r"error: no note called " + re.escape(repr(note)), out):
            raise NoSuchNote(out)
        return frozenset(x.strip() for x in out.split("\n") if x.strip() and not x.startswith("error: no note called"))

    def path(self, a, b):
        out = self.sh(f"{q(self.exe)} chains {q(a)} {q(b)} --max 1 --len 12 --short --through-hubs --json | jq '.chains[0]|length'").strip()
        return int(out) or "none"

    def ancestors(self, note, field, depth):
        # A link to a note nobody has written has no field to follow: that error is not part of the answer.
        up = f'f(){{ LW get "$1" --fields {field} --names; }}\n'
        step = ' | tee /dev/stderr | while read -r n; do f "$n" 2>/dev/null; done'
        return others(self.script(up + f"f {q(note)}" + step * (depth - 1), note), note)

    def chain(self, note, fields):
        hop = 'f(){ while read -r n; do LW get "$n" --fields $1 --names 2>/dev/null; done | sort -u; }\n'
        return self.script(hop + f"echo {q(note)}" + "".join(f" | f {f}" for f in fields), note)


class LorewrightShort(LorewrightNames):
    """lorewright-names with the short forms added after the saved script's output was still the
    shorter (builds from 23 Dec 2026 on): `chains --count` and `get --follow`."""
    name = "lorewright-short"

    def path(self, a, b):
        n = self.sh(" ".join(q(x) for x in [self.exe, "chains", a, b, "--count"])).strip()
        return int(n) if n.isdigit() else n

    def ancestors(self, note, field, depth):
        return others(self.ask("get", note, "--fields", field, "--follow", str(depth)), note)


def lorewright_exe() -> str | None:
    """$LOREWRIGHT, else the workspace's own build, else lorewright on PATH."""
    env = os.environ.get("LOREWRIGHT")
    if env:
        return env
    here = Path(__file__).resolve().parents[2] / "target"
    for p in (here / "release" / "lorewright", here / "debug" / "lorewright"):
        if p.exists():
            return str(p)
    from shutil import which
    return which("lorewright")


# --- talon (an outside tool) ----------------------------------------------------------------

class Talon:
    """Talon, used as its agent guide (`talon --skill`) says. Each vault is indexed once
    (`talon --fast sync`) before the tasks, off the record, as Lorewright needs no index. Without --fast
    a command first refreshes that index, which takes seconds on a large vault and changes nothing here."""
    name = "talon"
    MAX_CALLS = 400

    def __init__(self, root: Path, exe: str):
        self.root, self.exe, self.seen = root, exe, {}
        self.cfg = Path(root).parent / f".talon-{Path(root).name}.toml"
        # Talon's own starter config (`talon init`), pointed at this vault.
        base = Path.home() / ".config" / "talon" / "config.toml"
        if not base.exists():
            subprocess.run([exe, "init"], capture_output=True, check=True)
        db = Path(root).resolve().parent / f".talon-{Path(root).name}.db"
        text = re.sub(r'(?m)^vault_path = .*$', f'vault_path = "{Path(root).resolve()}"', base.read_text())
        self.cfg.write_text(re.sub(r'(?m)^db_path = .*$', f'db_path = "{db}"', text))
        p = subprocess.run([exe, "-c", str(self.cfg), "--fast", "sync", "--rebuild"], cwd=root,
                           capture_output=True, text=True)
        # It stops with an error on some vaults (0.4.6 cuts a Cyrillic letter in half). Then it answers nothing there.
        self.broken = p.stderr.strip().split("\n")[-1] if p.returncode else None

    def run(self, task) -> Run:
        r = Run(failed=self.broken, warned=bool(self.broken))
        if self.broken:
            return r
        self.sh = Shell(self.root, r, {f"{q(self.exe)} -c {q(str(self.cfg))}": "talon"})
        try:
            r.answer = getattr(self, task.family)(**task.args)
        except Exception as e:
            r.failed = f"{type(e).__name__}: {e}"
        return r

    def t(self, *args) -> dict:
        out = self.sh(" ".join([q(self.exe), "-c", q(str(self.cfg)), "--agent", "--fast"] + [q(a) for a in args]))
        return json.loads(out)

    def inspect(self, check) -> dict:
        """`inspect` can take many seconds on a large vault and says the same each time, as nothing changes the
        vault: it is run once, and each question that needs it is charged its output and its time in full."""
        if check not in self.seen:
            self.t("inspect", check, "-n", "65535")
            self.seen[check] = self.sh.run.calls.pop()
        self.sh.run.calls.append(self.seen[check])
        return json.loads(self.seen[check].out)["checks"]

    def meta(self, wheres, fields) -> list[dict]:
        args = ["meta"]
        for w in wheres:
            args += ["--where", w]
        for f in fields:
            args += ["--select", f]
        return self.t(*args, "-n", "65535")["entries"]

    def fields_of(self, note, field) -> list[str]:
        e = self.meta([f"path ~= **/{self.glob(note)}.md"], [field])
        return self.plain(e[0]["frontmatter"].get(field, [])) if e else []

    @staticmethod
    def glob(note) -> str:
        return re.sub(r"([\\*?\[\]{}])", r"\\\1", note)

    @staticmethod
    def plain(v) -> list[str]:
        # meta gives a list's links as they stand between the brackets ("Name", "Folder/Name|words")
        # but a single link as "[[Name]]".
        vals = [str(x).strip() for x in (v if isinstance(v, list) else [v] if v else []) if x]
        return [name_in(m) if (m := LINK.fullmatch(x)) else re.split(r"[|#]", x)[0].rsplit("/", 1)[-1] for x in vals]

    def graph(self, note) -> tuple[list, list]:
        # --agent read gives no link lists; --json does (the guide's advice for metadata).
        out = self.sh(" ".join([q(self.exe), "-c", q(str(self.cfg)), "--json", "read", q(f"[[{note}]]")]))
        res = json.loads(out)["data"]["results"]
        if not res or not res[0].get("found"):
            return [], []
        return res[0].get("links", []), res[0].get("backlinks", [])

    def lookup(self, note, field):
        return frozenset(self.fields_of(note, field))

    def refs(self, note):
        return frozenset(stem(p) for p in self.graph(note)[1] if stem(p) != note)

    def path(self, a, b):
        seen, frontier, d = {a.lower()}, [a], 0
        while frontier and len(self.sh.run.calls) < self.MAX_CALLS:
            d += 1
            nxt = []
            for x in frontier:
                out, back = self.graph(x)
                for y in (stem(p) for p in out + back):
                    if y.lower() == b.lower():
                        return d
                    if y.lower() not in seen:
                        seen.add(y.lower())
                        nxt.append(y)
                if len(self.sh.run.calls) >= self.MAX_CALLS:
                    break
            frontier = nxt
        if frontier:
            self.sh.run.warned = True
            return None
        return "none"

    def neighbourhood(self, note, kind, depth):
        p = self.meta([f"path ~= **/{self.glob(note)}.md"], [])
        if not p:
            return frozenset()
        near = self.t("related", p[0]["path"], "--direction", "both", "--depth", str(depth))["results"]
        of_kind = set(self.kind(kind))
        return frozenset(stem(r["path"]) for r in near if stem(r["path"]) in of_kind)

    def kind(self, kind, *fields) -> dict[str, dict]:
        """The notes of a kind, with the fields asked for. `contains` matches part of a value, so each is checked."""
        rows = self.meta([f"components contains {kind}"], ["components", *fields])
        return {stem(r["path"]): r["frontmatter"] for r in rows if kind in self.plain(r["frontmatter"].get("components"))}

    def filter(self, kind, f1, x, f2, y):
        rows = self.meta([f"components contains {kind}", f"{f1} contains {x}", f"{f2} contains {y}"],
                         ["components", f1, f2])
        def has(v, n):
            return n.lower() in (p.lower() for p in self.plain(v))
        return frozenset(stem(r["path"]) for r in rows
                         if has(r["frontmatter"].get("components", []), kind)
                         and has(r["frontmatter"].get(f1, []), x) and has(r["frontmatter"].get(f2, []), y))

    def ancestors(self, note, field, depth):
        up, frontier = set(), [note]
        for _ in range(depth):
            nxt = []
            for x in frontier:
                vals = self.fields_of(x, field)
                nxt += [v for v in vals if v not in up]
                up |= set(vals)
            frontier = nxt
        return others(up, note)

    def missing(self):
        broken = self.inspect("broken-links").get("brokenLinks", [])
        out = set()
        for b in broken:
            m = LINK.search(b.get("message", ""))
            if m:
                out.add(m.group(1).strip().lower())
        return frozenset(out)

    def unlinked(self, note):
        # talon lists every link it thinks is missing in the vault at once: a name or alias said in a note
        # that does not link to it. It has no way to ask about one note.
        found = self.inspect("graph").get("graph", [])
        return frozenset(stem(g["path"]) for g in found if g.get("message", "").startswith("graph-missing-link:")
                         and stem(g["message"].rsplit(" -> ", 1)[-1]).lower() == note.lower())

    def phrase(self, phrase):
        hits = self.t("search", "--mode", "fulltext", f'"{phrase}"', "-n", "65535")["results"]
        return frozenset(stem(h["path"]) for h in hits)

    def chain(self, note, fields):
        now = {note}
        for f in fields:
            now = {v for x in sorted(now) for v in self.fields_of(x, f)}
        return frozenset(now)

    def common(self, a, b):
        return self.refs(a) & self.refs(b)

    def orphans(self):
        return frozenset(stem(o["path"]) for o in self.inspect("orphans").get("orphans", []))

    def unset(self, kind, field):
        return frozenset(n for n, f in self.kind(kind, field).items() if not self.plain(f.get(field)))

    def tagged(self, tag):
        # `#tag` only narrows a search for other words, so tags in fields come from `meta` (all of them, as
        # `contains` minds case) and tags in the text from a search for the word, whose hits show the line.
        rows = self.meta(["tags exists"], ["tags"])
        def has(v):
            return any(str(t).lstrip("#").lower().split("/")[0] == tag.lower() for t in (v if isinstance(v, list) else [v]))
        hits = self.t("search", "--mode", "fulltext", tag, "-n", "65535")["results"]
        said = re.compile(r"(^|\s)#" + re.escape(tag) + r"(?![\w-])", re.I)
        return frozenset({stem(r["path"]) for r in rows if has(r["frontmatter"].get("tags", []))}
                         | {stem(h["path"]) for h in hits if said.search(h.get("snippet", ""))})


def talon_exe() -> str | None:
    env = os.environ.get("TALON")
    if env:
        return env
    from shutil import which
    return which("talon")


# --- obsidiantools (an outside library) -----------------------------------------------------

def obsidiantools_python() -> str | None:
    """A Python that has obsidiantools: $OBSIDIANTOOLS, else this one if it has."""
    from importlib.util import find_spec
    return os.environ.get("OBSIDIANTOOLS") or (sys.executable if find_spec("obsidiantools") else None)


class ObsidianTools(OneOff):
    """obsidiantools 0.11, called from one short script a question, as its readme shows. The graph and the
    front matter are the library's own; the script only picks from them. $OBSIDIANTOOLS names a Python that has it."""
    name = "obsidiantools"
    HEAD = "python3 - <<'E'\nimport obsidiantools.api as o\nfrom pathlib import Path\nv=o.Vault(Path('docs')).connect()\n"
    # The links one field holds, from the front matter the library read.
    FIELD = ("import re\ndef L(n,f):\n  x=(v.front_matter_index.get(n)or{}).get(f)\n"
             "  return re.findall(r'\\[\\[([^]|#]+)',' '.join(map(str,x if isinstance(x,list)else[x])))\n")
    KIND = "K=lambda n:(v.front_matter_index.get(n)or{}).get('components')or[]\n"

    # Reading the vault takes the library seconds, and gives the same each time, as nothing changes the vault.
    # So one process reads it once and runs each question's script as if it had read it afresh. The times it
    # reports are therefore not those of a script run alone: speed.py measures those.
    KEEPER = """
import contextlib, io, json, sys, traceback
import obsidiantools.api as o
Vault, kept = o.Vault, {}
def once(path):
    if path not in kept:
        v = kept[path] = Vault(path).connect()
        gather = v.gather
        v.connect = lambda: v
        v.gather = lambda: v if v.is_gathered else gather()
    return kept[path]
o.Vault = once
for line in sys.stdin:
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        try:
            exec(json.loads(line), {})
        except Exception:
            traceback.print_exc()
    print(json.dumps(out.getvalue()), flush=True)
"""

    def __init__(self, root: Path, python: str | None, alone=False):
        super().__init__(root)
        self.python, self.alone, self.keeper = python, alone, None

    def ask(self, sh, text, needs=""):
        cmd = self.HEAD + needs + text + "\nE"
        if self.alone:
            out = Shell(self.root, sh.run, {q(self.python): "python3"})(cmd.replace("python3", q(self.python), 1))
        else:
            if not self.keeper:
                self.keeper = subprocess.Popen([self.python, "-c", self.KEEPER], cwd=self.root, text=True, encoding="utf-8",
                                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
            t = time.perf_counter()
            print(json.dumps(cmd.split("\n", 1)[1][:-2]), file=self.keeper.stdin, flush=True)
            out = json.loads(self.keeper.stdout.readline())
            sh.run.calls.append(Call(cmd, out, time.perf_counter() - t))
        if "Traceback" in out:
            raise RuntimeError(out.strip().split("\n")[-1])
        return frozenset(x.rsplit("/", 1)[-1] for x in out.split("\n") if x.strip())

    def __del__(self):
        if self.keeper:
            self.keeper.kill()
            self.keeper.communicate()


    def lookup(self, sh, note, field):
        return self.ask(sh, f"print(*L({note!r},{field!r}),sep='\\n')", self.FIELD)

    def refs(self, sh, note):
        return self.ask(sh, f"print(*{{*v.backlinks_index.get({note!r},[])}},sep='\\n')") - {note}

    def path(self, sh, a, b):
        got = self.ask(sh, f"G=v.graph.to_undirected()\nprint(nx.shortest_path_length(G,{a!r},{b!r}) if nx.has_path(G,{a!r},{b!r}) else 'none')",
                       "import networkx as nx\n")
        n = next(iter(got), "")
        return int(n) if n.isdigit() else n or None

    def neighbourhood(self, sh, note, kind, depth):
        return self.ask(sh, f"print(*[n for n in nx.ego_graph(v.graph.to_undirected(),{note!r},{depth}) if {kind!r} in K(n)],sep='\\n')",
                        "import networkx as nx\n" + self.KIND) - {note}

    def filter(self, sh, kind, f1, x, f2, y):
        return self.ask(sh, f"print(*[n for n in v.md_file_index if {kind!r} in K(n) and {x!r} in L(n,{f1!r}) and {y!r} in L(n,{f2!r})],sep='\\n')",
                        self.FIELD + self.KIND)

    def ancestors(self, sh, note, field, depth):
        return others(self.ask(sh, f"up=set();now={{{note!r}}}\nfor _ in range({depth}):now={{x for n in now for x in L(n,{field!r})}}-up;up|=now\n"
                                   "print(*up,sep='\\n')", self.FIELD), note)

    def missing(self, sh):
        return frozenset(x.lower() for x in self.ask(sh, "print(*v.nonexistent_notes,sep='\\n')"))

    def unlinked(self, sh, note):
        raise NotImplementedError("obsidiantools has no function for unlinked mentions")

    def phrase(self, sh, phrase):
        return self.ask(sh, f"v.gather()\nprint(*[n for n,t in v.readable_text_index.items() if {phrase.lower()!r} in t.lower()],sep='\\n')")

    def chain(self, sh, note, fields):
        return self.ask(sh, f"now={{{note!r}}}\nfor f in {list(fields)!r}:now={{x for n in now for x in L(n,f)}}\nprint(*now,sep='\\n')", self.FIELD)

    def common(self, sh, a, b):
        return self.ask(sh, f"B=v.backlinks_index\nprint(*{{*B.get({a!r},[])}}&{{*B.get({b!r},[])}},sep='\\n')") - {a, b}

    def orphans(self, sh):
        return self.ask(sh, "print(*[n for n in v.md_file_index if not {*v.backlinks_index.get(n,[])}-{n}],sep='\\n')")

    def unset(self, sh, kind, field):
        return self.ask(sh, f"print(*[n for n in v.md_file_index if {kind!r} in K(n) and not L(n,{field!r})],sep='\\n')", self.FIELD + self.KIND)

    def tagged(self, sh, tag):
        return self.ask(sh, f"print(*[n for n,t in v.tags_index.items() if {tag.lower()!r} in [x.lower().split('/')[0] for x in t]],sep='\\n')")


METHODS = ["naive-grep", "grep", "one-off", "saved-script", "lorewright", "lorewright-text"]
SCRIPTS = {c.name: c for c in (Naive, Grep, OneOff, SavedScript, OneOffRevised, SavedLinks, SavedFull)}
REVISED = ["one-off-revised", "saved-script-links", "saved-script-full"]  # written with the hard set's results in hand


def make(name: str, root: Path, exe: str | None):
    """The method of that name, on the vault at `root`. The outside tools have to be installed."""
    if name.startswith("lorewright") and not exe:
        raise SystemExit("no lorewright CLI: build it (cargo build --release -p lorewright) or set $LOREWRIGHT")
    if name == "talon":
        if not talon_exe():
            raise SystemExit("no talon: cargo install talon-cli --version 0.4.6 --locked, or name it in $TALON")
        return Talon(root, talon_exe())
    if name == "obsidiantools":
        if not obsidiantools_python():
            raise SystemExit("no obsidiantools: pip install obsidiantools, or name a Python that has it in $OBSIDIANTOOLS")
        return ObsidianTools(root, obsidiantools_python())
    if name.startswith("lorewright"):
        return {c.name: c for c in (Lorewright, LorewrightText, LorewrightNames, LorewrightScript, LorewrightShort)}[name](root, exe)
    return SCRIPTS[name](root)
