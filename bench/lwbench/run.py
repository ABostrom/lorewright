"""The accuracy-and-cost run: every profile x size x seed, every task through every arm.

Writes, under --out:
  results.jsonl  one row per (vault, arm, task): precision, recall, f1, calls, tokens, secs
  meta.json      what ran: Lorewright version and commit, tokenizer, sizes, seeds, machine
  examples.md    the full transcript of one task per family per arm (smallest vault, first seed)
"""
from __future__ import annotations

import json
import platform
import subprocess
import tempfile
import time
from pathlib import Path

from . import arms, score, tasks, worldgen
from .profiles import PROFILES


def lorewright_version(exe: str) -> str:
    p = subprocess.run([exe, "--version"], capture_output=True, text=True)
    return (p.stdout or p.stderr).strip()


def git_commit() -> str:
    p = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True,
                       cwd=Path(__file__).resolve().parent)
    return p.stdout.strip()


def describe(answer):
    if isinstance(answer, frozenset):
        return sorted(answer)
    return answer


def run(profiles, sizes, seeds, per_family, out: Path, exe: str, arm_names=None, log=print,
        work: Path | None = None) -> list[dict]:
    out.mkdir(parents=True, exist_ok=True)
    tok = score.Tokens()
    arm_names = arm_names or ["naive-grep", "grep", "lorewright", "lorewright-text"]
    meta = {"lorewright": lorewright_version(exe), "commit": git_commit(), "tokenizer": tok.name,
            "profiles": profiles, "sizes": sizes, "seeds": seeds, "per_family": per_family,
            "arms": arm_names, "python": platform.python_version(), "machine": platform.platform(),
            "started": time.strftime("%Y-%m-%d %H:%M:%S")}
    rows, examples = [], []
    tmp = Path(work) if work else Path(tempfile.mkdtemp(prefix="lwbench-"))
    with open(out / "results.jsonl", "w") as f:
        for prof in profiles:
            for size in sizes:
                for seed in seeds:
                    vault = tmp / f"{prof}-{size}-{seed}"
                    t = worldgen.write(worldgen.build(prof, seed, size), vault)
                    ts = tasks.make(t, per_family, seed)
                    made = {"naive-grep": lambda: arms.Naive(vault), "grep": lambda: arms.Grep(vault),
                            "lorewright": lambda: arms.Lorewright(vault, exe),
                            "lorewright-text": lambda: arms.LorewrightText(vault, exe),
                            "talon": lambda: arms.Talon(vault, arms.talon_exe())}
                    batch = []
                    for name in arm_names:
                        arm = made[name]()
                        seen = set()
                        for i, task in enumerate(ts):
                            r = arm.run(task)
                            p, rc, f1 = score.prf(r.answer, task.answer)
                            texts = [c.cmd + "\n" + c.out for c in r.calls]
                            row = {"profile": prof, "size": size, "notes": len(t["notes"]), "seed": seed,
                                   "arm": name, "family": task.family, "level": task.level, "task": i,
                                   "args": task.args, "precision": p, "recall": rc, "f1": f1,
                                   "calls": len(r.calls), "chars": sum(map(len, texts)),
                                   "secs": sum(c.secs for c in r.calls), "failed": r.failed}
                            batch.append((row, texts))
                            if size == min(sizes) and seed == seeds[0] and task.family not in seen:
                                seen.add(task.family)
                                examples.append((prof, name, task, r))
                    counts = tok.count([x for _, texts in batch for x in texts])
                    k = 0
                    for row, texts in batch:
                        row["tokens"] = sum(counts[k:k + len(texts)])
                        k += len(texts)
                        f.write(json.dumps(row) + "\n")
                        rows.append(row)
                    f.flush()
                    by = {}
                    for row, _ in batch:
                        by.setdefault(row["arm"], []).append(row)
                    log(f"{prof} {size} seed {seed} ({len(t['notes'])} notes): " + "; ".join(
                        f"{a} f1 {sum(r['f1'] for r in rs) / len(rs):.3f} tokens {sum(r['tokens'] for r in rs)}"
                        for a, rs in by.items()))
    meta["finished"] = time.strftime("%Y-%m-%d %H:%M:%S")
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    write_examples(out / "examples.md", examples)
    return rows


def write_examples(path: Path, examples):
    lines = ["# Example transcripts", "",
             "One task per family per arm, on the smallest vault of the first seed: every command an "
             "arm ran and everything it read. Long outputs are cut at 1,500 characters here (the "
             "scores count all of it).", ""]
    for prof, arm, task, r in examples:
        lines += [f"## {prof} / {task.family} / {arm}", "",
                  f"Task: `{json.dumps(task.args)}`. True answer: `{json.dumps(describe(task.answer))[:400]}`",
                  f"Arm's answer: `{json.dumps(describe(r.answer))[:400]}`" + (f" (failed: {r.failed})" if r.failed else ""),
                  ""]
        for c in r.calls[:12]:
            o = c.out if len(c.out) < 1500 else c.out[:1500] + f"\n... ({len(c.out)} characters in all)"
            lines += ["```", f"$ {c.cmd}", o.rstrip(), "```", ""]
        if len(r.calls) > 12:
            lines += [f"... and {len(r.calls) - 12} more commands.", ""]
    path.write_text("\n".join(lines))


def main(argv=None):
    import argparse
    ap = argparse.ArgumentParser(prog="python3 -m lwbench.run", description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--profiles", default=",".join(PROFILES))
    ap.add_argument("--sizes", default="200,1000,5000")
    ap.add_argument("--seeds", default="1,2,3")
    ap.add_argument("--per-family", type=int, default=5)
    ap.add_argument("--arms", default="naive-grep,grep,lorewright,lorewright-text")
    ap.add_argument("--out", default="bench/results/latest")
    ap.add_argument("--work", help="where to write the vaults (default: a temp folder)")
    a = ap.parse_args(argv)
    exe = arms.lorewright_exe()
    if not exe:
        raise SystemExit("no lorewright CLI: build it (cargo build --release -p lorewright) or set $LOREWRIGHT")
    run(a.profiles.split(","), [int(x) for x in a.sizes.split(",")], [int(x) for x in a.seeds.split(",")],
        a.per_family, Path(a.out), exe, a.arms.split(","), work=Path(a.work) if a.work else None)


if __name__ == "__main__":
    main()
