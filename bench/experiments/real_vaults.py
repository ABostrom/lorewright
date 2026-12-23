"""How often the hard set's traps occur in public vaults of real notes, and who says rightly what links to a note.

    python3 experiments/real_vaults.py OUT.json NAME=FOLDER ... [--ask 400] [--methods a,b,c]

FOLDER is a vault's folder of notes (a clone at the commit named in results/<date>-gaps/README.md). Only counts
are written: no text of the notes. Folders whose names begin with a dot are never read. The judge is
reference.py's reader with two changes for what the hard set never holds: code is found with a CommonMark
parser (markdown-it-py), because real notes indent nested lists, and a Markdown link is followed from the
folder of its note first (`../features/tags.md`). Notes that share a name with another are not
asked about, since a bare [[Name]] then has no settled meaning. Needs PyYAML and markdown-it-py.
"""
import argparse
import json
import posixpath
import random
import re
import shutil
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import yaml  # noqa: E402
from markdown_it import MarkdownIt  # noqa: E402

from lwbench import arms, reference  # noqa: E402
from lwbench.tasks import Task  # noqa: E402

MD = MarkdownIt("commonmark").enable("table")
SPAN = re.compile(r"(?<![`\\])(`+)(?!`)(.+?)(?<!`)\1(?!`)", re.S)


def blocks(text):
    """(kind, first line, last line) of every code block."""
    return [(t.type, *t.map) for t in MD.parse(text) if t.type in ("fence", "code_block")]


def no_code(text):
    lines = text.split("\n")
    for _, a, b in blocks(text):
        lines[a:b] = [""] * (b - a)
    return SPAN.sub(" ", "\n".join(lines))


class Vault(reference.Vault):
    def __init__(self, root):
        Note.paths = {p.relative_to(root / "docs").as_posix()[:-3].lower() for p in (root / "docs").rglob("*.md")}
        super().__init__(root)

    def find(self, target):
        t = re.sub(r"\.md$", "", target.lower())
        return next((n for n in self.by.get(t.split("/")[-1], []) if n.path.lower() == t), None) or super().find(target)


class Note(reference.Note):
    paths = set()

    def targets(self, s):
        """As reference.py's, and a Markdown link is first followed from the folder its note is in."""
        out = [m[1].strip().rstrip("\\").strip() for m in reference.WIKI.finditer(s)]
        for m in reference.MARKDOWN.finditer(reference.WIKI.sub(" ", s)):
            t = reference.unquote(m[2] or m[3] or "").split("#")[0]
            if t and "://" not in t and not t.startswith("mailto:"):
                near = posixpath.normpath(posixpath.join(posixpath.dirname(self.path), re.sub(r"\.md$", "", t)))
                out.append(near if near.lower() in self.paths else re.sub(r"^(\.\.?/)+", "", t))
        return out

    def __init__(self, root, p):
        rel = p.relative_to(root).as_posix()[:-3]
        self.path, self.name = rel, rel.split("/")[-1]
        raw = p.read_bytes()
        self.bom, self.crlf = raw.startswith(b"\xef\xbb\xbf"), b"\r\n" in raw
        text = raw.decode("utf-8-sig", errors="replace").replace("\r\n", "\n")
        self.head, whole, self.fields, self.bad = "", text, {}, False
        m = re.match(r"---[ \t]*\n(.*?)(?:^|\n)---[ \t]*(?:\n|\Z)", text, re.S)
        if m:
            self.head, whole = m[1], text[m.end():]
            try:
                got = yaml.load(self.head, yaml.BaseLoader)
                self.fields = got if isinstance(got, dict) else {}
            except yaml.YAMLError:
                self.bad = True
        self.whole, self.body = whole, no_code(whole)
        self.links = {k: [x for s in self.strings(k) for x in self.targets(s)] for k in self.fields}
        self.text_links = self.targets(self.body)


def wiki(text):
    return reference.WIKI.findall(text)


def survey(v):
    """Counts of each trap that can be seen in the notes themselves. `links` are those in the text that lead to a note."""
    c, seen = Counter(), Counter()
    squash = lambda s: re.sub(r"[\W_]+", "", s.lower())
    names, close = Counter(n.name.lower() for n in v.notes), Counter(squash(n.name) for n in {x.name.lower(): x for x in v.notes}.values())
    c["notes"] = len(v.notes)
    for n in v.notes:
        found = set()

        def hit(trap, times=1):
            if times:
                c[trap] += times
                found.add(trap)
        hit("two notes, one name", names[n.name.lower()] > 1)
        hit("near-identical names", bool(squash(n.name)) and close[squash(n.name)] > 1)
        hit("awkward name", bool(re.search(r"[^\w\s.'’,-]", n.name)))
        hit("field: byte order mark", n.bom)
        hit("field: Windows line ends", n.crlf)
        hit("fields that are not valid YAML", n.bad)
        for k, x in n.fields.items():
            hit("field: empty", x in ("", "null", "~") or x == [])
            c["fields"] += 1
        hit("not a link: YAML comment", sum(len(wiki(x)) for x in re.findall(r"(?:^|\s)#(.*)", n.head)) if not n.bad and not any(n.links.values()) else 0)
        c["links in fields"] += sum(map(len, n.links.values()))
        # Links by how they are written.
        for m in reference.WIKI.finditer(n.body):
            target = m[1].strip().rstrip("\\").strip()
            to = v.find(target)
            if to is None:
                c["links to nothing"] += 1
                continue
            c["links"] += 1
            hit("links to itself", to is n)
            line = n.body[n.body.rfind("\n", 0, m.start()) + 1:(n.body.find("\n", m.end()) + 1 or len(n.body))]
            last = re.sub(r"\.md$", "", target.split("/")[-1])
            hit("link: other case", last.lower() == to.name.lower() and last != to.name)
            hit("link: other words shown", m[2] is not None)
            hit("link: to a heading or block", bool(re.match(r"!?\[\[[^\]|]*[#^]", m[0])))
            hit("link: with its folder", "/" in target)
            hit("link: with .md", target.lower().endswith(".md"))
            hit("link: embedded note", m[0].startswith("!"))
            hit("link: in a table", "\\|" in m[0])
            hit("link: in a callout or quote", line.lstrip().startswith(">"))
            hit("link: in a heading", bool(re.match(r"#{1,6} ", line)))
        for m in reference.MARKDOWN.finditer(reference.WIKI.sub(" ", n.body)):
            if any(v.find(t) for t in n.targets(m[0])):
                c["links"] += 1
                hit("link: Markdown")
        hit("link: in a %% comment", sum(len(wiki(x)) for x in re.findall(r"%%(.*?)%%", n.body, re.S)))
        # What only looks like a link.
        lines = n.whole.split("\n")
        for kind, a, b in blocks(n.whole):
            hit("not a link: fenced code" if kind == "fence" else "not a link: indented code", len(wiki("\n".join(lines[a:b]))))
        out = n.whole.split("\n")
        for _, a, b in blocks(n.whole):
            out[a:b] = [""] * (b - a)
        hit("not a link: inline code", sum(len(wiki(m[2])) for m in SPAN.finditer("\n".join(out))))
        hit("not a link: escaped", len(re.findall(r"\\\[\[?", n.body)) and len(re.findall(r"\\\[\\?\[[^\]]+\]", n.body)))
        hit("tag: nested", sum("/" in t for t in [*n.strings("tags"), *reference.TAG.findall(reference.MARKDOWN.sub(" ", reference.WIKI.sub(" ", n.body)))]))
        for t in found:
            seen[t] += 1
        c["notes with any of these"] += bool(found - {"link: other words shown", "field: empty", "links to itself"})
    return {"counts": dict(c), "notes": dict(seen)}


def ask(folder, v, n, methods, seed=1):
    """Which notes link to each of up to n notes: the share each method gets exactly right."""
    names = Counter(x.name.lower() for x in v.notes)
    able = [x.name for x in v.notes if names[x.name.lower()] == 1]
    asked = sorted(random.Random(seed).sample(able, min(n, len(able))))
    truth = {a: frozenset(x.name for x in v.refs(a)) for a in asked}
    low = lambda s: {x.lower() for x in s}

    def one(m):
        if m.startswith("saved-script"):  # each puts its own v.py in the vault
            mine = folder.parent / m
            shutil.copytree(folder, mine)
        else:
            mine = folder
        arm = arms.make(m, mine, arms.lorewright_exe())
        right = extra = lost = failed = 0
        wrong = []
        for a in asked:
            r = arm.run(Task("refs", "", {"note": a}, truth[a]))
            got, want = low(r.answer or ()), low(truth[a])
            right += got == want and r.answer is not None
            failed += r.answer is None
            extra, lost = extra + len(got - want), lost + len(want - got)
            if got != want:
                wrong.append((a, sorted(got - want)[:4], sorted(want - got)[:4], r.failed))
        return m, {"right": right, "extra": extra, "missed": lost, "failed": failed}, wrong
    with ThreadPoolExecutor(4) as ex:
        res = list(ex.map(one, methods))
    return {"asked": len(asked), "pairs": sum(map(len, truth.values())), "with a link": sum(bool(t) for t in truth.values()),
            "methods": {m: r for m, r, _ in res}}, {m: w for m, _, w in res}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out")
    ap.add_argument("vaults", nargs="+")
    ap.add_argument("--ask", type=int, default=400)
    ap.add_argument("--methods", default="lorewright-names,saved-script,saved-script-links,saved-script-full,one-off,grep,naive-grep,talon,obsidiantools")
    ap.add_argument("--show", action="store_true", help="print wrong answers (they name notes, so they are not written)")
    a = ap.parse_args()
    out = {}
    for spec in a.vaults:
        name, src = spec.split("=", 1)
        with tempfile.TemporaryDirectory(prefix="real-") as tmp:
            root = Path(tmp) / "vault"
            for p in Path(src).rglob("*.md"):
                rel = p.relative_to(src)
                if not any(x.startswith(".") for x in rel.parts):
                    (root / "docs" / rel).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(p, root / "docs" / rel)
            reference.Note = Note
            v = Vault(root)
            out[name] = survey(v)
            print(name, json.dumps(out[name]["counts"]), flush=True)
            if a.ask:
                out[name]["what links here"], wrong = ask(root, v, a.ask, a.methods.split(","))
                print(json.dumps(out[name]["what links here"], indent=1), flush=True)
                if a.show:
                    for m, w in wrong.items():
                        for x in w[:12]:
                            print("  ", m, x)
        Path(a.out).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
