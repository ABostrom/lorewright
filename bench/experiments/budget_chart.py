"""Draw E5's chart from budget.jsonl: mean F1 on `path` questions by command budget.

    python3 experiments/budget_chart.py results/<date>/budget.jsonl
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import stats, svg  # noqa: E402

src = Path(sys.argv[1])
rows = [json.loads(line) for line in src.read_text().splitlines() if line.strip()]
points = {}
for size in sorted({r["size"] for r in rows}):
    name = f"{size:,} notes"
    points[name] = [(b, stats.mean([r["f1"] for r in rows if r["size"] == size and r["budget"] == b]))
                    for b in sorted({r["budget"] for r in rows})]
(src.parent / "budget.svg").write_text(svg.lines(
    "Link-aware grep mean F1 on path questions against command budget", "Each point is the mean of the path questions at that size and budget. Log scale on the x axis.",
    list(points), points, "commands allowed (log scale)", "mean F1", logx=True, logy=False))
