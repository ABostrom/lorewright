"""E5: how many commands link-aware grep needs to answer `path` questions.

Runs the link-aware grep method on the `path` questions of one seed per profile at
1,000 and 5,000 notes, with a command budget of 100, 400 and 1,600, and writes
one JSON line per run. From bench/:

    python3 experiments/budget.py results/<date>/budget.jsonl [work dir]
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import arms, score, tasks, worldgen  # noqa: E402
from lwbench.profiles import PROFILES  # noqa: E402

out_path = Path(sys.argv[1] if len(sys.argv) > 1 else "budget.jsonl")
work = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/lwbench-budget")
with open(out_path, "w") as out:
    for prof in list(PROFILES):
        for size in [1000, 5000]:
            v = work / f"{prof}-{size}"
            truth = worldgen.write(worldgen.build(prof, 1, size), v)
            path_tasks = [x for x in tasks.make(truth, 5, 1) if x.family == "path"]
            for i, task in enumerate(path_tasks):
                for budget in [100, 400, 1600]:
                    g = arms.Grep(v)
                    g.MAX_CALLS = budget
                    r = g.run(task)
                    p, rc, f1 = score.prf(r.answer, task.answer)
                    row = dict(profile=prof, size=size, task=i, budget=budget, truth=task.answer,
                               f1=f1, calls=len(r.calls),
                               chars=sum(len(c.cmd) + len(c.out) + 1 for c in r.calls))
                    out.write(json.dumps(row) + "\n")
                    out.flush()
                    print(row, flush=True)
