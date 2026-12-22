"""A seeded, invented knowledge base written as a vault, with the true answers kept beside it.

The generator builds the knowledge base as a graph first (who links to whom, through which
field), then writes notes from that graph. The truth file comes from the graph, never from
reading the vault back, so no tool under test marks its own homework. What the notes are about
comes from a profile (profiles.py): a game world, code docs, a team wiki.

Planted on purpose, because real vaults have them and naive tools trip on them:
  - aliases, and links that show an alias or other words (`[[Name|alias]]`)
  - links in another case (`[[ledger core]]`), which Obsidian and Lorewright resolve
  - names that contain other names (`Vel` beside `Vel Harrow`)
  - names said in prose without a link, sometimes on a line that also links them
  - links to notes nobody has written yet
  - hubs that a large share of the vault links to
"""
from __future__ import annotations

import json
import random
import shutil
from collections import defaultdict, deque
from dataclasses import dataclass, field
from pathlib import Path

from .profiles import PROFILES

ONSETS = ["b", "br", "c", "d", "dr", "f", "g", "gr", "h", "k", "kh", "l", "m", "n", "p", "r", "s",
          "sh", "t", "th", "v", "w", "z", "ald", "ost", "ver", "mor", "tal", "quen", "yr"]
VOWELS = ["a", "e", "i", "o", "u", "ae", "ia", "ou", "y"]
CODAS = ["", "", "n", "r", "l", "s", "th", "nd", "rk", "m", "x", "sh", "rn", "ld"]


@dataclass
class Note:
    name: str
    kind: str
    folder: str
    fields: dict = field(default_factory=dict)  # field -> name, or list of names
    aliases: list = field(default_factory=list)
    prose: list = field(default_factory=list)


@dataclass
class World:
    profile: dict
    seed: int
    size: int
    notes: dict  # name -> Note
    edges: list  # (from, to as written, field); field "text" for the body
    missing: set
    unlinked: dict  # target -> notes naming it in prose without linking it
    phrases: dict  # phrase -> notes holding it
    link_fields: dict  # (kind, field) -> (target kind, single?)


class Names:
    def __init__(self, rng):
        self.rng, self.used = rng, set()

    def word(self, syll=2):
        return "".join(self.rng.choice(ONSETS) + self.rng.choice(VOWELS) + self.rng.choice(CODAS)
                       for _ in range(syll)).capitalize()

    def fresh(self, make):
        for _ in range(2000):
            n = make()
            if n.lower() not in self.used:
                self.used.add(n.lower())
                return n
        raise RuntimeError("ran out of names")

    def make(self, style):
        r, w = self.rng, self.word
        return self.fresh({
            "word2": lambda: w(2),
            "word3": lambda: w(3),
            "place": lambda: w(1) + r.choice(["ford", "vale", "mere", "holt", "wick", "gate", "moor"]),
            "faction": lambda: w(2) + r.choice([" Order", " Compact", " Throne", " League", ""]),
            "event": lambda: w(2) + r.choice([" Massacre", " Accord", " Flood", " Crowning"]),
            "person": lambda: f"{w(r.choice([1, 2]))} {self.family()}",
            "area": lambda: w(1) + r.choice([" Platform", " Payments", " Search", " Identity"]),
            "team": lambda: "Team " + w(2),
            "service": lambda: w(1).lower() + r.choice(["-svc", "-api", "-worker", "-gateway"]),
            "module": lambda: w(1).lower() + "_" + r.choice(["core", "io", "store", "client", "util", "model"]),
            "api": lambda: r.choice(["GET", "POST", "PUT"]) + " " + w(1).lower() + "s",
            "decision": lambda: f"ADR {r.randrange(1, 999):03d} " + w(2),
            "project": lambda: "Project " + w(2),
            "meeting": lambda: f"2026-{r.randrange(1, 13):02d}-{r.randrange(1, 29):02d} " + w(1) + " sync",
            "document": lambda: w(2) + r.choice([" Plan", " Guide", " Notes", " Review"]),
            "lab": lambda: w(2) + " Lab",
            "venue": lambda: w(1).upper()[:5] + r.choice([" Conference", " Workshop", " Journal"]),
            "paper": lambda: w(2) + r.choice([" Revisited", " Networks", " Bounds", " at Scale", " Sampling"]),
            "concept": lambda: w(1).lower() + r.choice([" learning", " search", " embedding", " pruning"]),
            "dataset": lambda: w(1) + r.choice(["Bench", "Corpus", "-10", " Set"]),
            "feature": lambda: w(1) + r.choice([" Export", " Sync", " Search", " Login", " Billing"]),
            "release": lambda: f"v{r.randrange(1, 9)}.{r.randrange(0, 30)}.{r.randrange(0, 10)}",
            "issue": lambda: f"BUG-{r.randrange(1, 9999):04d} " + w(1) + r.choice([" timeout", " crash", " mismatch", " lost"]),
            "customer": lambda: w(2) + r.choice([" Ltd", " Inc", " GmbH", " Co"]),
        }[style])

    def family(self):
        if not hasattr(self, "families"):
            self.families = [self.word(2) for _ in range(40)]
        return self.rng.choice(self.families)


def build(profile: str | dict, seed: int, size: int) -> World:
    """About `size` notes. Same profile, seed and size: the same world, byte for byte."""
    prof = PROFILES[profile] if isinstance(profile, str) else profile
    rng = random.Random(f"{prof['name']}/{seed}/{size}")
    names = Names(rng)
    notes: dict[str, Note] = {}
    edges: list = []
    link_fields: dict = {}
    by_kind: dict[str, list[Note]] = defaultdict(list)

    for kind, k in prof["kinds"].items():
        for _ in range(max(k["min"], round(k["share"] * size))):
            n = Note(names.make(k["names"]), kind, k["folder"])
            notes[n.name] = n
            by_kind[kind].append(n)

    def put(a: Note, f, b: Note, single):
        if single:
            a.fields[f] = b.name
        else:
            a.fields.setdefault(f, []).append(b.name)
        edges.append((a.name, b.name, f))

    for src, f, dst, (lo, hi), p, inv in prof["links"]:
        single = hi == 1
        link_fields[(src, f)] = (dst, single)
        if inv:
            link_fields[(dst, inv)] = (src, False)
            for t in by_kind[dst]:
                t.fields.setdefault(inv, [])
        for i, a in enumerate(by_kind[src]):
            if not single:
                a.fields.setdefault(f, [])
            if rng.random() >= p:
                continue
            pool = by_kind[dst][:i] if src == dst else by_kind[dst]  # same kind: earlier only, no loops
            pool = [x for x in pool if x is not a]
            if not pool:
                continue
            for b in rng.sample(pool, min(len(pool), rng.randint(lo, hi))):
                put(a, f, b, single)
                if inv:
                    put(b, inv, a, False)

    lk, lf, lt, member_field = prof["leaders"]
    link_fields[(lk, lf)] = (lt, False)
    members = defaultdict(list)
    for x in by_kind[lt]:
        v = x.fields.get(member_field)
        for t in (v if isinstance(v, list) else [v] if v else []):
            members[t].append(x)
    for g in by_kind[lk]:
        g.fields[lf] = []
        pool = members[g.name] or by_kind[lt]
        for x in rng.sample(pool, min(len(pool), rng.choice([1, 1, 2]))):
            put(g, lf, x, False)

    # Names inside names: a short note beside a longer one it is part of.
    fk = prof["filter"][0]
    for n in rng.sample(by_kind[fk], max(1, len(by_kind[fk]) // 20)):
        short = n.name[: max(3, len(n.name) // 2)].rstrip(" _-")
        if short.lower() in names.used or len(short) < 3:
            continue
        names.used.add(short.lower())
        t = Note(short, fk, n.folder)
        notes[t.name] = t
        by_kind[fk].append(t)
        rule = next(r for r in prof["links"] if r[0] == fk)
        target = n.fields.get(rule[1])
        target = target[0] if isinstance(target, list) and target else target
        if target:
            put(t, rule[1], notes[target], rule[3][1] == 1)
            if rule[5]:
                put(notes[target], rule[5], t, False)

    for n in rng.sample(list(notes.values()), len(notes) // 10):
        n.aliases.append(names.make("word2"))

    unlinked, phrases, missing = defaultdict(set), defaultdict(set), set()
    everyone = list(notes)
    for n in notes.values():
        n.prose.append(f"{n.name} is one of the {n.kind} notes.")
        for _ in range(rng.choice([1, 2, 3, 4])):
            t = rng.choice(everyone)
            if t == n.name:
                continue
            tn, style = notes[t], rng.random()
            if style < 0.45:
                said = f"[[{t}]]"
            elif style < 0.6:
                said = f"[[{t}|{t.split(' ')[0].lower()}]]"
            elif style < 0.7 and tn.aliases:
                said = f"[[{t}|{tn.aliases[0]}]]"  # Obsidian writes an alias link this way
            elif style < 0.78:
                said = f"[[{t.lower()}]]"
            else:
                said = None
            if said:
                edges.append((n.name, said[2:-2].split("|")[0], "text"))
                s = rng.choice(prof["sentences"]).format(x=said)
                if rng.random() < 0.15:
                    s += f" Even now {t} comes up."
                    unlinked[t].add(n.name)
                n.prose.append(s)
            else:
                n.prose.append(rng.choice(prof["loose"]).format(x=t))
                unlinked[t].add(n.name)
        if rng.random() < 0.06:
            ghost = names.word(2) + " " + rng.choice(prof["ghosts"])
            if ghost.lower() not in names.used:
                names.used.add(ghost.lower())
                n.prose.append(f"The details are in [[{ghost}]], which nobody has written.")
                edges.append((n.name, ghost, "text"))
                missing.add(ghost)
        if rng.random() < 0.08:
            p = rng.choice(prof["phrases"])
            n.prose.append(f"This touches the {p} as well.")
            phrases[p].add(n.name)
    return World(prof, seed, size, notes, edges, missing, dict(unlinked), dict(phrases), link_fields)


def write(world: World, out: Path) -> dict:
    """The vault at `out` (docs/, .types/) and its truth at `out/truth.json`; returns the truth."""
    if out.exists():
        shutil.rmtree(out)
    types = out / ".types"
    types.mkdir(parents=True)
    (types / "_common.toml").write_text(
        '[fields]\nstatus = { type = "enum", values = ["stub", "draft", "canon"] }\n'
        'tags = { type = "list<text>" }\naliases = { type = "list<text>" }\n'
        'created = { type = "date" }\nupdated = { type = "date" }\n')
    inverses = {(r[2], r[5]): (r[0], r[1]) for r in world.profile["links"] if r[5]}
    for kind in world.profile["kinds"]:
        lines = [f'name = "{kind}"', "body = []", "", "[fields]"]
        rel = []
        for (k, f), (to, single) in sorted(world.link_fields.items()):
            if k != kind:
                continue
            lines.append(f'{f} = {{ type = "{"link" if single else "list<link>"}", to = ["{to}"] }}')
        for r in world.profile["links"]:
            if r[0] == kind and r[5]:
                rel.append(f'{r[1]} = {{ inverse = "{r[2]}.{r[5]}" }}')
        if rel:
            lines += ["", "[relations]"] + rel
        (types / f"{kind}.toml").write_text("\n".join(lines) + "\n")
    for n in world.notes.values():
        p = out / "docs" / n.folder / f"{n.name}.md"
        p.parent.mkdir(parents=True, exist_ok=True)
        lines = ["---", f"components: [{n.kind}]", "status: draft"]
        if n.aliases:
            lines += ["aliases:"] + [f"  - {a}" for a in n.aliases]
        for k, v in n.fields.items():
            if isinstance(v, list):
                lines += [f"{k}: []"] if not v else [f"{k}:"] + [f'  - "[[{x}]]"' for x in v]
            else:
                lines.append(f'{k}: "[[{v}]]"')
        lines += ["created: 2026-01-01", "updated: 2026-01-01", "---", f"# {n.name}", "",
                  "\n\n".join(n.prose)]
        p.write_text("\n".join(lines) + "\n", encoding="utf-8")
    t = truth(world)
    (out / "truth.json").write_text(json.dumps(t, indent=1, sort_keys=True))
    return t


def truth(world: World) -> dict:
    notes = world.notes
    lower = {k.lower(): k for k in notes}

    # As Obsidian does: by name, any case. `[[Alias]]` alone is an unwritten note, not the note
    # that has that alias (Obsidian writes `[[Name|Alias]]`).
    def resolve(t):
        return t if t in notes else lower.get(t.lower())

    out = defaultdict(lambda: defaultdict(set))
    for a, b, f in world.edges:
        r = resolve(b)
        if r and r != a:
            out[a][r].add(f)
    refs = defaultdict(set)
    for a, bs in out.items():
        for b in bs:
            refs[b].add(a)
    return {
        "profile": world.profile["name"], "seed": world.seed, "size": world.size,
        "spec": {k: world.profile[k] for k in ("leaders", "tree", "filter")},
        "notes": {n.name: {"kind": n.kind, "aliases": n.aliases, "path": f"{n.folder}/{n.name}.md",
                           "fields": n.fields} for n in notes.values()},
        "edges": sorted([a, b, sorted(fs)] for a, bs in out.items() for b, fs in bs.items()),
        "refs": {k: sorted(v) for k, v in refs.items()},
        "missing": sorted(world.missing),
        "unlinked": {k: sorted(v) for k, v in world.unlinked.items()},
        "phrases": {k: sorted(v) for k, v in world.phrases.items()},
    }


def graph(t: dict, fields_only=False):
    """Undirected adjacency over the truth's edges."""
    adj = defaultdict(set)
    for a, b, fs in t["edges"]:
        if fields_only and fs == ["text"]:
            continue
        adj[a].add(b)
        adj[b].add(a)
    return adj


def shortest(adj, a, b):
    if a == b:
        return 0
    seen, q = {a}, deque([(a, 0)])
    while q:
        x, d = q.popleft()
        for y in adj[x]:
            if y == b:
                return d + 1
            if y not in seen:
                seen.add(y)
                q.append((y, d + 1))
    return None
