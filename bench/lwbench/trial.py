"""Run methods, or your own tool, on any part of the archive, and score the answers.

    python3 -m lwbench archive --out data                      the standard datasets, the hard set and the cases
    python3 -m lwbench try --data data --methods grep,one-off  the methods in arms.py
    python3 -m lwbench try --data data --name mytool --cmd "python3 mytool.py"
    python3 -m lwbench score --data data --answers mine.jsonl  answers made elsewhere (a model's, say)

--data is one dataset folder or any folder above some; --only hard, --only CodeDocs200 and so on
pick by name. Your command is run once per question, in the vault's folder (notes are in docs/),
with the question on its standard input as one line of JSON:

    {"id": ..., "family": "refs", "question": "Which notes link to 'X'?", "args": {"note": "X"}}

It prints {"answer": [names]}, or a number or "none" for `path`; with "tokens" as well if you want
a cost reported. Any other output, or a non-zero exit, is no answer and scores 0. An answers file
holds {"id": ..., "answer": ...} per line. It may answer the questions in reader.jsonl too: those
need something that reads, and are scored on their own.

A wrong answer is `silent` when the method gave it with no sign of trouble: no error printed, no
budget run out.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import time
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from . import arms, score, stats
from .tasks import Task


def folders(data: Path, only: str | None = None):
    found = sorted({p.parent for p in data.rglob("questions.jsonl")})
    return [d for d in found if not only or only.lower() in d.relative_to(data).as_posix().lower() or only.lower() in d.name.lower()]


def questions(d: Path, file="questions.jsonl"):
    p = d / file
    return [json.loads(x) for x in p.read_text(encoding="utf-8").splitlines() if x.strip()] if p.exists() else []


def tidy(answer):
    """Names as the archive writes them: an answer may give a note's folder or .md as well."""
    if isinstance(answer, (list, set, frozenset, tuple)):
        return frozenset(str(x).strip().removesuffix(".md").rsplit("/", 1)[-1] for x in answer)
    return answer


def truth(q):
    return frozenset(q["answer"]) if isinstance(q["answer"], list) else q["answer"]


def mark(q, answer, **more):
    p, r, f1 = score.prf(tidy(answer), truth(q))
    return {"id": q["id"], "family": q["family"], "trap": q.get("trap"), "precision": p, "recall": r, "f1": f1, **more}


class Command:
    """An outside tool, run as the module's text says."""

    def __init__(self, cmd, timeout=120):
        self.cmd, self.timeout = cmd, timeout

    def __call__(self, vault, q):
        asked = json.dumps({k: q[k] for k in ("id", "family", "question", "args") if k in q}, ensure_ascii=False)
        t = time.perf_counter()
        try:
            p = subprocess.run(["bash", "-c", self.cmd], cwd=vault, input=asked + "\n", capture_output=True, text=True,
                               encoding="utf-8", errors="replace", timeout=self.timeout)
            got = json.loads(p.stdout) if p.returncode == 0 else {}
        except (subprocess.TimeoutExpired, json.JSONDecodeError):
            got = {}
        if not isinstance(got, dict):
            got = {"answer": got}
        ans = got.get("answer")
        return mark(q, ans, tokens=got.get("tokens"), warned=ans is None, secs=time.perf_counter() - t), None


def builtin(name, vault, exe):
    return {"grep": lambda: arms.Grep(vault), "naive-grep": lambda: arms.Naive(vault),
            "one-off": lambda: arms.OneOff(vault), "saved-script": lambda: arms.SavedScript(vault),
            "lorewright": lambda: arms.Lorewright(vault, exe),
            "lorewright-text": lambda: arms.LorewrightText(vault, exe)}[name]()


def run(dirs, out: Path, names=(), cmd=None, name="mytool", jobs=4, log=print):
    exe = arms.lorewright_exe()
    out.mkdir(parents=True, exist_ok=True)
    tok = score.Tokens()

    def one(d):
        rows, texts = [], []
        vault = (d / "vault").resolve()
        for m in names:
            arm = builtin(m, vault, exe)
            for q in questions(d):
                r = arm.run(Task(q["family"], "", q["args"], truth(q)))
                rows.append(mark(q, r.answer, method=m, dataset=d.name, calls=len(r.calls),
                                 warned=r.warned or bool(r.failed), failed=r.failed, secs=sum(c.secs for c in r.calls),
                                 gave=sorted(r.answer) if isinstance(r.answer, frozenset) else r.answer))
                texts.append("\n".join(c.cmd + "\n" + c.out for c in r.calls))
        if cmd:
            tool = Command(cmd)
            for q in questions(d):
                rows.append({**tool(vault, q)[0], "method": name, "dataset": d.name})
                texts.append(None)
        return rows, texts

    every = []
    with ThreadPoolExecutor(jobs) as ex, open(out / "results.jsonl", "w") as f:
        for d, (rows, texts) in zip(dirs, ex.map(one, dirs)):
            counts = iter(tok.count([t for t in texts if t is not None]))
            for r, t in zip(rows, texts):
                if t is not None:
                    r["tokens"] = next(counts)
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
            every += rows
            log(f"{d.name}: " + ", ".join(f"{m} {stats.mean([r['f1'] for r in rows if r['method'] == m]):.3f}"
                                          for m in dict.fromkeys(r["method"] for r in rows)))
    return every


def tables(rows, by="family") -> str:
    """Mean F1 and the share exactly right, by kind of question or by trap, one column a method."""
    methods = list(dict.fromkeys(r["method"] for r in rows))
    cell = defaultdict(list)
    for r in rows:
        cell[(r.get(by) or "", r["method"])].append(r)
        cell[("all", r["method"])].append(r)
    keys = list(dict.fromkeys(r.get(by) or "" for r in rows)) + ["all"]
    out = [f"| {by} | questions | " + " | ".join(methods) + " |", "|---|---|" + "---|" * len(methods)]
    for k in keys:
        n = len(cell[(k, methods[0])])
        out.append(f"| {k} | {n} | " + " | ".join(
            f"{sum(r['f1'] == 1 for r in cell[(k, m)]) / max(1, len(cell[(k, m)])):.0%}" for m in methods) + " |")
    silent = [f"{m} {sum(r['f1'] < 1 and not r.get('warned') for r in cell[('all', m)])} of {sum(r['f1'] < 1 for r in cell[('all', m)])}"
              for m in methods]
    return "\n".join(out + ["", "Cells: the share of questions answered exactly right.",
                            "Wrong answers given with no sign of trouble: " + "; ".join(silent) + "."])


def report(rows, out: Path):
    text = f"## By kind of question\n\n{tables(rows)}\n\n## By trap\n\n{tables([r for r in rows if r['trap']], 'trap')}\n" \
        if any(r["trap"] for r in rows) else f"## By kind of question\n\n{tables(rows)}\n"
    (out / "RESULTS.md").write_text(text, encoding="utf-8")
    return text


def main(argv=None, scoring=False):
    ap = argparse.ArgumentParser(prog="python3 -m lwbench " + ("score" if scoring else "try"), description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", required=True)
    ap.add_argument("--only")
    ap.add_argument("--out", default="results/mine")
    ap.add_argument("--name", default="mytool")
    if scoring:
        ap.add_argument("--answers", required=True)
    else:
        ap.add_argument("--methods", default="")
        ap.add_argument("--cmd")
        ap.add_argument("--jobs", type=int, default=4)
    a = ap.parse_args(argv)
    dirs, out = folders(Path(a.data), a.only), Path(a.out)
    if not dirs:
        raise SystemExit(f"no questions.jsonl under {a.data}")
    if scoring:
        given = {r["id"]: r for r in map(json.loads, filter(str.strip, Path(a.answers).read_text(encoding="utf-8").splitlines()))}
        rows = []
        for d in dirs:
            for q in questions(d) + questions(d, "reader.jsonl"):
                g = given.get(q["id"], {})
                if q["family"] != "reader" or q["id"] in given:
                    rows.append(mark(q, g.get("answer"), method=a.name, dataset=d.name, warned=g.get("answer") is None))
        out.mkdir(parents=True, exist_ok=True)
    else:
        names = [m for m in a.methods.split(",") if m]
        if not names and not a.cmd:
            raise SystemExit("name some --methods, or give your tool with --cmd")
        rows = run(dirs, out, names, a.cmd, a.name, a.jobs)
    print(report(rows, out))


if __name__ == "__main__":
    main()
