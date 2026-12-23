"""python3 -m lwbench <run|perf|report|all|quick> [options]

  run     accuracy and cost: every profile x size x seed, every task through every arm
  perf    speed and memory of Lorewright's commands as the vault grows
  report  REPORT.md and charts from a results folder
  all     run + perf + report into one folder (the full study; about an hour on a laptop)
  archive the named datasets (vaults, questions, answers) and MANIFEST.tsv
  try     run methods, or your own tool, on any part of the archive (see lwbench/trial.py)
  score   score answers made elsewhere, such as a model's
  meaning search by meaning on public question sets (see lwbench/meaning.py)
  quick   a small run that fails if the Lorewright arm is not exactly right (used by CI)
"""
from __future__ import annotations

import sys
import tempfile
from pathlib import Path

from . import archive, arms, meaning, perf, report, run, trial
from .profiles import PROFILES


def quick(argv):
    import argparse
    ap = argparse.ArgumentParser(prog="python3 -m lwbench quick")
    ap.add_argument("--out", default=None)
    a = ap.parse_args(argv)
    exe = arms.lorewright_exe()
    if not exe:
        raise SystemExit("no lorewright CLI: build it or set $LOREWRIGHT")
    out = Path(a.out or tempfile.mkdtemp(prefix="lwbench-quick-"))
    rows = run.run(list(PROFILES), [150], [1], 3, out, exe,
                   ["grep", "lorewright"], work=out / "vaults")
    bad = [r for r in rows if r["arm"] == "lorewright" and r["f1"] < 1]
    for r in bad:
        print(f"WRONG: {r['profile']} {r['family']} {r['args']} f1 {r['f1']:.3f} {r['failed'] or ''}")
    report.build(out)
    print(f"{len(rows)} task runs; Lorewright wrong on {len(bad)}. Report: {out / 'REPORT.md'}")
    return 1 if bad else 0


def main():
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        print(__doc__)
        return 0
    cmd, rest = sys.argv[1], sys.argv[2:]
    if cmd == "run":
        run.main(rest)
    elif cmd == "perf":
        perf.main(rest)
    elif cmd == "report":
        report.main(rest)
    elif cmd == "archive":
        archive.main(rest)
    elif cmd in ("try", "score"):
        trial.main(rest, scoring=cmd == "score")
    elif cmd == "meaning":
        meaning.main(rest)
    elif cmd == "quick":
        return quick(rest)
    elif cmd == "all":
        out = "bench/results/latest"
        if "--out" in rest:
            out = rest[rest.index("--out") + 1]
        run.main(rest)
        perf.main(["--out", out])
        report.main([out])
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
