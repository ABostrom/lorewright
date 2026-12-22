"""The dataset archive: named, fixed datasets of linked-note vaults with questions and exact answers,
for comparing ways of finding things in a knowledge base (text search, graph tools, embeddings,
LLM agents) the way the UCR/UEA archives are used to compare time series classifiers.

A dataset is one kind of knowledge base at one size (FantasyWiki1000, CodeDocs5000, ...). Each has
resamples 1, 2 and 3: different vaults drawn from the same generator. Everything is rebuilt byte for
byte from (profile, size, resample), and MANIFEST.tsv records a checksum of each one, so a copy
can be checked against the published archive.

    python3 -m lwbench archive --out <dir> [--profiles ...] [--sizes ...] [--resamples ...]

Each resample folder holds the vault (docs/, .types/), truth.json (the generating graph) and
questions.jsonl: one line per question with its family, level, arguments, a plain-English
wording and the answer (a sorted list of note names, or a number).
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from . import tasks, worldgen
from .profiles import PROFILES

SIZES = [200, 1000, 5000]
RESAMPLES = [1, 2, 3]
PER_FAMILY = 5


def dataset_name(profile: str, size: int) -> str:
    return "".join(w.capitalize() for w in profile.split("-")) + str(size)


def wording(t: tasks.Task) -> str:
    a = t.args
    return {
        "lookup": lambda: f"Which notes does the '{a.get('field')}' field of '{a.get('note')}' link to?",
        "refs": lambda: f"Which notes link to '{a.get('note')}'?",
        "path": lambda: f"How many links apart are '{a.get('a')}' and '{a.get('b')}', following links in either direction?",
        "neighbourhood": lambda: f"Which {a.get('kind')} notes are within {a.get('depth')} field links of '{a.get('note')}'?",
        "filter": lambda: f"Which {a.get('kind')} notes have '{a.get('f1')}' set to '{a.get('x')}' and '{a.get('f2')}' including '{a.get('y')}'?",
        "ancestors": lambda: f"Which notes are reached from '{a.get('note')}' by following '{a.get('field')}' up to {a.get('depth')} times?",
        "missing": lambda: "Which link targets have no note?",
        "unlinked": lambda: f"Which notes name '{a.get('note')}' in their text without linking to it?",
        "phrase": lambda: f"Which notes contain the phrase '{a.get('phrase')}'?",
    }[t.family]()


def tree_hash(root: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(x for x in root.rglob("*") if x.is_file()):
        h.update(p.relative_to(root).as_posix().encode() + b"\0")
        h.update(hashlib.sha256(p.read_bytes()).digest())
    return h.hexdigest()


def build(out: Path, profiles=None, sizes=None, resamples=None, log=print) -> list[dict]:
    rows = []
    for prof in profiles or list(PROFILES):
        for size in sizes or SIZES:
            name = dataset_name(prof, size)
            for r in resamples or RESAMPLES:
                d = out / name / f"{name}_{r}"
                t = worldgen.write(worldgen.build(prof, r, size), d / "vault")
                (d / "truth.json").write_text((d / "vault" / "truth.json").read_text())
                (d / "vault" / "truth.json").unlink()
                qs = tasks.make(t, PER_FAMILY, r)
                with open(d / "questions.jsonl", "w") as f:
                    for i, q in enumerate(qs):
                        ans = sorted(q.answer) if isinstance(q.answer, frozenset) else q.answer
                        f.write(json.dumps({"id": f"{name}_{r}/{i:03d}", "family": q.family, "level": q.level,
                                            "question": wording(q), "args": q.args, "answer": ans},
                                           sort_keys=True) + "\n")
                row = {"dataset": name, "profile": prof, "size": size, "resample": r,
                       "notes": len(t["notes"]), "links": len(t["edges"]), "questions": len(qs),
                       "sha256": tree_hash(d)}
                rows.append(row)
                log(f"{name}_{r}: {row['notes']} notes, {row['links']} links, {row['questions']} questions")
    cols = ["dataset", "profile", "size", "resample", "notes", "links", "questions", "sha256"]
    (out / "MANIFEST.tsv").write_text("\t".join(cols) + "\n" + "".join(
        "\t".join(str(r[c]) for c in cols) + "\n" for r in rows))
    return rows


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python3 -m lwbench archive")
    ap.add_argument("--out", required=True)
    ap.add_argument("--profiles", default=",".join(PROFILES))
    ap.add_argument("--sizes", default=",".join(map(str, SIZES)))
    ap.add_argument("--resamples", default=",".join(map(str, RESAMPLES)))
    a = ap.parse_args(argv)
    build(Path(a.out), a.profiles.split(","), [int(x) for x in a.sizes.split(",")],
          [int(x) for x in a.resamples.split(",")])


if __name__ == "__main__":
    main()
