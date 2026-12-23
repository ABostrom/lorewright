"""The dataset archive: named, fixed datasets of linked-note vaults with questions and exact answers,
for comparing ways of finding things in a knowledge base (text search, graph tools, embeddings,
LLM agents) on the same problems.

It has three parts:
  the standard set  one kind of knowledge base at one size (FantasyWiki1000, CodeDocs5000, ...),
                    notes written one tidy way: what does each kind of question cost?
  the hard set      HardFantasyWiki300 and so on (hard.py): a trap in nearly every question
  the cases         small vaults written by hand, one JSON file each in archive/cases/: the place
                    to add a case of your own (archive/README.md says how)
 Each has
resamples 1, 2 and 3: different vaults drawn from the same generator. Everything is rebuilt byte for
byte from (profile, size, resample), and MANIFEST.tsv records a checksum of each one, so a copy
can be checked against the published archive.

    python3 -m lwbench archive --out <dir> [--parts standard,hard,cases] [--profiles ...] [--sizes ...] [--resamples ...]

Each resample folder holds the vault (docs/, .types/), truth.json (the generating graph) and
questions.jsonl: one line per question with its family, level, arguments, a plain-English
wording and the answer (a sorted list of note names, or a number).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
from pathlib import Path

from . import hard, tasks, worldgen
from .profiles import PROFILES

SIZES = [200, 1000, 5000]
RESAMPLES = [1, 2, 3]
PER_FAMILY = 5
HARD_SIZES = [300, 2000]
CASES = Path(__file__).resolve().parents[1] / "archive" / "cases"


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


LEFT = re.compile(r"v\.py|\.talon-.*")  # what methods write beside or in a vault when they are run on it


def tree_hash(root: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(x for x in root.rglob("*") if x.is_file() and not LEFT.fullmatch(x.name)):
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
    manifest(out / "MANIFEST.tsv", rows)
    return rows


def manifest(path: Path, rows: list[dict]):
    cols = ["dataset", "profile", "size", "resample", "notes", "links", "questions", "sha256"]
    path.write_text("\t".join(cols) + "\n" + "".join(
        "\t".join(str(r[c]) for c in cols) + "\n" for r in rows))


def build_hard(out: Path, profiles=None, sizes=None, resamples=None, log=print) -> list[dict]:
    rows = []
    for prof in profiles or list(PROFILES):
        for size in sizes or HARD_SIZES:
            name = "Hard" + dataset_name(prof, size)
            for r in resamples or RESAMPLES:
                d = out / name / f"{name}_{r}"
                h = hard.write(prof, r, size, d, f"{name}_{r}")
                rows.append({"dataset": name, "profile": prof, "size": size, "resample": r, "notes": len(h.notes),
                             "links": sum(len(h.out(k)) for k in h.notes), "questions": len(h.questions),
                             "sha256": tree_hash(d)})
                log(f"{name}_{r}: {rows[-1]['notes']} notes, {rows[-1]['links']} links, {rows[-1]['questions']} questions")
    manifest(out / "MANIFEST-hard.tsv", rows)
    return rows


def check(out: Path, log=print) -> list[str]:
    """The datasets under `out` whose files are not those the published manifests list. Any part of the
    archive can be checked: a dataset that is not there is named, and is no fault."""
    bad, seen, absent = [], 0, 0
    for name in ("MANIFEST.tsv", "MANIFEST-hard.tsv"):
        head, *rows = (CASES.parent / name).read_text().splitlines()
        for row in rows:
            r = dict(zip(head.split("\t"), row.split("\t")))
            d = out / r["dataset"] / f"{r['dataset']}_{r['resample']}"
            if not d.exists():
                absent += 1
                continue
            seen += 1
            if tree_hash(d) != r["sha256"]:
                bad.append(d.name)
    log(f"{seen - len(bad)} vaults are as published, {len(bad)} are not" + (f" ({', '.join(bad)})" if bad else "")
        + (f"; {absent} are not in {out}" if absent else ""))
    return bad if seen else ["no vaults"]


def build_cases(out: Path, log=print):
    """The hand-written cases, each as a folder like any other dataset's."""
    for p in sorted(CASES.glob("*.json")):
        c = json.loads(p.read_text(encoding="utf-8"))
        d = out / "Cases" / p.stem
        for rel, text in c["notes"].items():
            f = d / "vault" / "docs" / f"{rel}.md"
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(text.encode("utf-8"))
        rows = {"questions.jsonl": [], "reader.jsonl": []}
        for i, q in enumerate(c["questions"]):
            reads = "family" not in q
            q = {"id": f"{p.stem}/{i:03d}", "trap": None, **q, "family": q.get("family", "reader")}
            q["question"] = q.get("question") or hard.wording(q)
            rows["reader.jsonl" if reads else "questions.jsonl"].append(q)
        for f, qs in rows.items():
            (d / f).write_text("".join(json.dumps(q, ensure_ascii=False, sort_keys=True) + "\n" for q in qs), encoding="utf-8")
        log(f"Cases/{p.stem}: {len(c['notes'])} notes, {len(c['questions'])} questions")


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python3 -m lwbench archive")
    ap.add_argument("--out", required=True)
    ap.add_argument("--parts", default="standard,hard,cases")
    ap.add_argument("--profiles", default=",".join(PROFILES))
    ap.add_argument("--sizes", help="sizes for the standard and hard sets (default: each set's own)")
    ap.add_argument("--resamples", default=",".join(map(str, RESAMPLES)))
    ap.add_argument("--check", action="store_true", help="build nothing: compare the vaults in --out with the published checksums")
    a = ap.parse_args(argv)
    if a.check:
        raise SystemExit(1 if check(Path(a.out)) else 0)
    out, parts = Path(a.out), a.parts.split(",")
    sizes = [int(x) for x in a.sizes.split(",")] if a.sizes else None
    pick = (a.profiles.split(","), sizes, [int(x) for x in a.resamples.split(",")])
    if "standard" in parts:
        build(out, *pick)
    if "hard" in parts:
        build_hard(out, *pick)
    if "cases" in parts:
        build_cases(out)


if __name__ == "__main__":
    main()
