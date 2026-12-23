"""A reader that follows the hard set's rules to the letter, to check its answers.

It shares no code with the generator: it parses the written files (YAML with PyYAML, Markdown by
the rules in hard.RULES) and answers every question from what it reads. It is not one of the
methods compared. It was written with the rules in hand, which no tool or script had.
"""
from __future__ import annotations

import json
import re
from collections import defaultdict
from pathlib import Path
from urllib.parse import unquote

import yaml

WIKI = re.compile(r"!?\[\[([^\[\]|#^]+)(?:[#^][^\[\]|]*)?(?:\|([^\[\]]*))?\]\]")
MARKDOWN = re.compile(r"!?\[([^\[\]]*)\]\((?:<([^<>]+)>|([^()\s]*(?:\([^()\s]*\)[^()\s]*)*))\)")
FENCE = re.compile(r"^(```|~~~).*?^\1[ \t]*$", re.M | re.S)
INDENTED = re.compile(r"(?:(?<=\n\n)|\A)(?:(?: {4}|\t).*(?:\n|\Z))+")
TAG = re.compile(r"(?<![\w#/&])#([^\W\d_][\w/-]*)")


def plain_code(text):
    text = INDENTED.sub("\n", FENCE.sub("", text))
    return re.sub(r"(`+)(?!`).+?(?<!`)\1(?!`)", " ", text)


class Note:
    def __init__(self, root: Path, p: Path):
        rel = p.relative_to(root).as_posix()[:-3]
        self.path, self.name = rel, rel.split("/")[-1]
        text = p.read_bytes().decode("utf-8-sig").replace("\r\n", "\n")
        self.fields, self.body = {}, text
        if text.startswith("---\n"):
            head, self.body = text[4:].split("\n---\n", 1)
            self.fields = yaml.load(head, yaml.BaseLoader) or {}
        self.body = plain_code(self.body)
        self.links = {k: [m for s in self.strings(k) for m in self.targets(s)] for k in self.fields}
        self.text_links = self.targets(self.body)

    def strings(self, k):
        v = self.fields.get(k) or []
        return [str(x) for x in (v if isinstance(v, list) else [v])]

    @staticmethod
    def targets(s):
        out = [m[1].strip().rstrip("\\").strip() for m in WIKI.finditer(s)]
        for m in MARKDOWN.finditer(WIKI.sub(" ", s)):
            t = unquote(m[2] or m[3] or "")
            if t and "://" not in t:
                out.append(t)
        return out

    @property
    def prose(self):
        """The body with every link taken out whole."""
        return MARKDOWN.sub("\0", WIKI.sub("\0", self.body))

    @property
    def read(self):
        """The body as a reader sees it."""
        t = WIKI.sub(lambda m: (m[2] or m[1]).strip(), self.body)
        t = MARKDOWN.sub(lambda m: m[1], t).replace("*", "")
        return re.sub(r"(?<!\n)\n(?!\n)", " ", t)


class Vault:
    def __init__(self, root: Path):
        docs = root / "docs"
        self.notes = [Note(docs, p) for p in sorted(docs.rglob("*.md"))]
        self.files = {p.name.lower() for p in docs.rglob("*") if p.is_file() and p.suffix != ".md"}
        self.by = defaultdict(list)
        for n in self.notes:
            self.by[n.name.lower()].append(n)

    def find(self, target):
        t = re.sub(r"\.md$", "", target.lower())
        hits = [n for n in self.by.get(t.split("/")[-1], []) if ("/" + n.path.lower()).endswith("/" + t)]
        return hits[0] if hits else None

    def out(self, n, text=True):
        ts = [t for v in n.links.values() for t in v] + (n.text_links if text else [])
        return {self.find(t) for t in ts} - {None}

    def graph(self, text=True):
        g = defaultdict(set)
        for n in self.notes:
            for x in self.out(n, text) - {n}:
                g[n].add(x)
                g[x].add(n)
        return g

    def distances(self, start, g):
        d, q = {start: 0}, [start]
        for x in q:
            for y in g[x]:
                if y not in d:
                    d[y] = d[x] + 1
                    q.append(y)
        return d

    def field(self, n, f):
        return {self.find(t) for t in n.links.get(f, [])} - {None}

    def is_a(self, n, kind):
        return kind in n.strings("components")

    # --- the families ---

    def lookup(self, note, field):
        n = self.find(note)
        return self.field(n, field) if n else set()

    def refs(self, note):
        t = self.find(note)
        return {n for n in self.notes if n is not t and t in self.out(n)}

    def path(self, a, b):
        return self.distances(self.find(a), self.graph()).get(self.find(b), "none")

    def neighbourhood(self, note, kind, depth):
        return {n for n, d in self.distances(self.find(note), self.graph(False)).items() if 0 < d <= depth and self.is_a(n, kind)}

    def filter(self, kind, f1, x, f2, y):
        return {n for n in self.notes if self.is_a(n, kind) and self.find(x) in self.field(n, f1) and self.find(y) in self.field(n, f2)}

    def ancestors(self, note, field, depth):
        start = self.find(note)
        seen, now = set(), {start}
        for _ in range(depth):
            now = {x for n in now for x in self.field(n, field)} - seen
            seen |= now
        return seen - {start}

    def chain(self, note, fields):
        now = {self.find(note)}
        for f in fields:
            now = {x for n in now for x in self.field(n, f)}
        return now

    def common(self, a, b):
        return self.refs(a) & self.refs(b)

    def missing(self):
        out = {}
        for n in self.notes:
            for t in [t for v in n.links.values() for t in v] + n.text_links:
                if not self.find(t) and t.split("/")[-1].lower() not in self.files:
                    t = re.sub(r"\.md$", "", t.split("/")[-1])
                    out[t.lower()] = t
        return set(out.values())

    def orphans(self):
        linked = {x for n in self.notes for x in self.out(n) - {n}}
        return set(self.notes) - linked

    def unset(self, kind, field):
        return {n for n in self.notes if self.is_a(n, kind) and not [s for s in n.strings(field) if s not in ("", "null")]}

    def unlinked(self, note):
        t = self.find(note)
        names = [t.name] + t.strings("aliases")
        longer = [x for n in self.notes for x in [n.name] + n.strings("aliases")
                  if x not in names and any(m in x for m in names)]
        flat = lambda s: re.escape(s).replace(r"\ ", r"[ \n]")
        skip = re.compile("|".join(flat(x) for x in sorted(longer, key=len, reverse=True)) or r"(?!)")
        say = re.compile(r"(?<!\w)(?:" + "|".join(flat(x) for x in names) + r")(?!\w)")
        return {n for n in self.notes if n is not t and say.search(skip.sub("\0", n.prose))}

    def phrase(self, phrase):
        return {n for n in self.notes if phrase.lower() in n.read.lower()}

    def tagged(self, tag):
        def has(n):
            tags = [x.lstrip("#") for x in n.strings("tags")] + TAG.findall(MARKDOWN.sub(" ", WIKI.sub(" ", n.body)))
            return any(x.lower() == tag or x.lower().startswith(tag + "/") for x in tags)
        return {n for n in self.notes if has(n)}

    def answer(self, q):
        a = getattr(self, q["family"])(**q["args"])
        return sorted(getattr(x, "name", x) for x in a) if isinstance(a, set) else a


def check(d: Path) -> list[str]:
    """What the files say against questions.jsonl, for one dataset folder."""
    v, bad = Vault(d / "vault"), []
    for line in (d / "questions.jsonl").read_text(encoding="utf-8").splitlines():
        q = json.loads(line)
        got = v.answer(q)
        same = lambda a: sorted(x.lower() for x in a) if isinstance(a, list) else a
        if same(got) != same(q["answer"]):
            bad.append(f"{q['id']} {q['family']} [{q['trap']}] {q['args']}: files say {got}, the answer given is {q['answer']}")
    return bad
