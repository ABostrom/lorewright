"""Task families, defined on the graph alone so they run on any profile. Each instance carries
its true answer from the truth file: a set of note names, or a number."""
from __future__ import annotations

import random
from dataclasses import dataclass

from .worldgen import graph, shortest


@dataclass
class Task:
    family: str
    level: str  # "simple" | "multi-hop" | "vault-wide"
    args: dict
    answer: object  # frozenset of names, or an int


FAMILIES = ["lookup", "refs", "path", "neighbourhood", "filter", "ancestors", "missing",
            "unlinked", "phrase"]
LEVEL = {"lookup": "simple", "refs": "simple", "phrase": "simple", "filter": "simple",
         "path": "multi-hop", "neighbourhood": "multi-hop", "ancestors": "multi-hop",
         "missing": "vault-wide", "unlinked": "vault-wide"}


def _names(v):
    if not v:
        return []
    return [x for x in (v if isinstance(v, list) else [v])]


def make(t: dict, per_family: int, seed: int) -> list[Task]:
    """`per_family` instances of each family (vault-wide ones once: they have one answer)."""
    rng = random.Random(f"tasks/{t['profile']}/{t['seed']}/{t['size']}/{seed}")
    notes = t["notes"]
    kinds: dict[str, list[str]] = {}
    for n, d in sorted(notes.items()):
        kinds.setdefault(d["kind"], []).append(n)
    lk, lf, lt, _ = t["spec"]["leaders"]
    tk, tf = t["spec"]["tree"]
    fk, f1, f2 = t["spec"]["filter"]
    adj_all, adj_fields = graph(t), graph(t, fields_only=True)
    out: list[Task] = []

    def pick(pool, ok, n):
        pool = [x for x in pool if ok(x)]
        return rng.sample(pool, min(n, len(pool)))

    for g in pick(kinds[lk], lambda x: _names(notes[x]["fields"].get(lf)), per_family):
        out.append(Task("lookup", LEVEL["lookup"], {"note": g, "field": lf},
                        frozenset(_names(notes[g]["fields"][lf]))))
    for x in pick(sorted(t["refs"]), lambda x: True, per_family):
        out.append(Task("refs", LEVEL["refs"], {"note": x}, frozenset(t["refs"][x])))
    names = sorted(notes)
    tries = 0
    while sum(1 for o in out if o.family == "path") < per_family and tries < per_family * 20:
        tries += 1
        a, b = rng.sample(names, 2)
        d = shortest(adj_all, a, b)
        if d and d >= 2:
            out.append(Task("path", LEVEL["path"], {"a": a, "b": b}, d))
    for g in pick(kinds[lk], lambda x: True, per_family):
        seen, frontier = {g}, {g}
        for _ in range(2):
            frontier = {y for x in frontier for y in adj_fields[x]} - seen
            seen |= frontier
        ans = frozenset(x for x in seen - {g} if notes[x]["kind"] == lt)
        out.append(Task("neighbourhood", LEVEL["neighbourhood"], {"note": g, "kind": lt, "depth": 2}, ans))
    pairs = sorted({(_names(d["fields"].get(f1))[0], y) for n, d in notes.items() if d["kind"] == fk
                    and _names(d["fields"].get(f1)) for y in _names(d["fields"].get(f2))})
    for x, y in rng.sample(pairs, min(per_family, len(pairs))):
        ans = frozenset(n for n, d in notes.items() if d["kind"] == fk
                        and x in _names(d["fields"].get(f1)) and y in _names(d["fields"].get(f2)))
        out.append(Task("filter", LEVEL["filter"], {"kind": fk, "f1": f1, "x": x, "f2": f2, "y": y}, ans))
    for c in pick(kinds[tk], lambda x: _names(notes[x]["fields"].get(tf)), per_family):
        up = set(_names(notes[c]["fields"].get(tf)))
        up |= {g for p in list(up) for g in _names(notes[p]["fields"].get(tf))}
        out.append(Task("ancestors", LEVEL["ancestors"], {"note": c, "field": tf, "depth": 2}, frozenset(up)))
    out.append(Task("missing", LEVEL["missing"], {}, frozenset(t["missing"])))
    for x in pick(sorted(t["unlinked"]), lambda x: True, per_family):
        out.append(Task("unlinked", LEVEL["unlinked"], {"note": x}, frozenset(t["unlinked"][x])))
    for p in pick(sorted(t["phrases"]), lambda x: True, per_family):
        out.append(Task("phrase", LEVEL["phrase"], {"phrase": p}, frozenset(t["phrases"][p])))
    return out
