"""How much the grep methods' two redundant commands cost them.

`refs` (careful grep only) first locates the note's file, though its search needs only the name,
and `filter` (both grep methods) runs its first search twice. Neither changes an answer. This
rebuilds every vault in a results folder, runs those two families again without the extra command,
and prints the cost comparisons as published and with the extra command left out. The results
folder is not changed. From bench/ (needs `npm install` for the o200k token counts):

    python3 experiments/redundant_commands.py results/<date>
"""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import arms, ranks, score, tasks, worldgen  # noqa: E402
from lwbench.report import load, paired, ratio_summary  # noqa: E402

LW, ARMS = "lorewright-text", ["lorewright-text", "lorewright", "grep", "naive-grep", "talon"]
# The arms whose first command in each family is redundant.
REDUNDANT = {"refs": ["grep"], "filter": ["grep", "naive-grep"]}


def key(row):
    return row["profile"], row["size"], row["seed"], row["arm"], row["task"]


def rerun(rows, per_family, tok):
    """{row key: (tokens, calls)} without the redundant command, after checking that the full
    transcript still costs what the results folder says it did."""
    published = {key(r): r for r in rows}
    texts = {}
    with tempfile.TemporaryDirectory() as tmp:
        for prof, size, seed in sorted({(r["profile"], r["size"], r["seed"]) for r in rows}):
            vault = Path(tmp) / f"{prof}-{size}-{seed}"
            truth = worldgen.write(worldgen.build(prof, seed, size), vault)
            for i, task in enumerate(tasks.make(truth, per_family, seed)):
                for arm in REDUNDANT.get(task.family, []):
                    run = {"grep": arms.Grep, "naive-grep": arms.Naive}[arm](vault).run(task)
                    texts[prof, size, seed, arm, i] = [c.cmd + "\n" + c.out for c in run.calls]
    counts = iter(tok.count([t for ts in texts.values() for t in ts]))
    out = {}
    for k, ts in texts.items():
        each = [next(counts) for _ in ts]
        if sum(each) != published[k]["tokens"]:
            raise SystemExit(f"{k}: {sum(each)} tokens, but the results folder says {published[k]['tokens']}")
        out[k] = sum(each[1:]), len(each) - 1
    return out


def show(title, rows):
    print(f"\n{title}")
    for fam in [None, *REDUNDANT]:
        s = ratio_summary(paired(rows, LW, "grep", lambda r: fam in (None, r["family"])))
        print(f"  careful grep / Lorewright (text), {fam or 'all questions'}: median {s['median']:.2f}x "
              f"(95% CI {s['lo']:.2f}x to {s['hi']:.2f}x)")
    avg, _, _, cd, n = ranks.friedman(list(ranks.problems(rows, ARMS, "tokens").values()), ARMS, False)
    print(f"  average cost ranks over {n} problems (CD {cd:.2f}): " + ", ".join(f"{a} {avg[a]:.2f}" for a in ARMS))


def main():
    res = Path(sys.argv[1])
    rows = load(res / "results.jsonl")
    tok = score.Tokens()
    per_family = max(sum(1 for r in rows if key(r)[:4] == key(rows[0])[:4] and r["family"] == f) for f in REDUNDANT)
    less = rerun(rows, per_family, tok)
    show("As published", rows)
    show("Without the redundant commands",
         [{**r, "tokens": less[key(r)][0], "calls": less[key(r)][1]} if key(r) in less else r for r in rows])


if __name__ == "__main__":
    main()
