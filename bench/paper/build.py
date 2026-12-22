"""Fill the paper's numbers and tables from a results folder, and write the paper as a site.

    python3 paper/build.py results/<date> [--author "Name"]

Reads results.jsonl, perf.jsonl, budget.jsonl and meta.json from the results folder, fills every
{{key}} and {{table:name}} in paper/paper.md, and writes paper/site/index.md (with the figures
copied beside it) for GitHub Pages. Everything quoted in the paper comes from here, so a re-run
of the benchmark re-writes the paper's numbers with it.
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
from collections import defaultdict
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import ranks, stats  # noqa: E402
from lwbench.archive import dataset_name  # noqa: E402
from lwbench.profiles import PROFILES  # noqa: E402
from lwbench.report import LABELS, LEVELS, fmt_p, load, paired, ratio_summary  # noqa: E402
from lwbench.tasks import FAMILIES, LEVEL  # noqa: E402

LW, ARMS = "lorewright-text", ["lorewright-text", "lorewright", "grep", "naive-grep", "talon"]
QUESTION = {
    "lookup": "the notes one field of one note links to",
    "refs": "every note that links to a note",
    "filter": "notes of a kind with field A = x and list field B holding y",
    "phrase": "every note containing a phrase",
    "path": "how many links apart two notes are",
    "neighbourhood": "every note of a kind within two field links",
    "ancestors": "the notes reached by following one field twice",
    "missing": "every link target with no note",
    "unlinked": "every note naming a note in prose without a link",
}


def table(head, body):
    return "\n".join(["| " + " | ".join(head) + " |", "|" + "---|" * len(head)] +
                     ["| " + " | ".join(str(c) for c in row) + " |" for row in body])


def r(v, nd=2):
    return f"{v:.{nd}f}"


def ratio(v):
    return f"{v:.1f}x" if v >= 1 else f"{v:.2f}x"


def ci(s):
    return f"95% CI {ratio(s['lo'])} to {ratio(s['hi'])}"


def num(n):
    return f"{n:,.0f}"


def build(res: Path, author: str):
    every = load(res / "results.jsonl")
    # A method with no command for a family is scored only on the families it has commands for;
    # coverage says how many questions that is.
    rows = [x for x in every if not ranks.unsupported(x)]
    cover = {a: sum(1 for x in rows if x["arm"] == a) / max(1, sum(1 for x in every if x["arm"] == a)) for a in ARMS}
    perf = load(res / "perf.jsonl")
    budget = load(res / "budget.jsonl")
    meta = json.loads((res / "meta.json").read_text())
    arm = lambda a, w=lambda r_: True: [x for x in rows if x["arm"] == a and w(x)]
    v, t = {}, {}
    profiles = list(dict.fromkeys(x["profile"] for x in rows))
    sizes = sorted({x["size"] for x in rows})
    v["author"] = author
    v["n_datasets"] = str(len(profiles) * len(sizes))
    v["n_vaults"] = str(len({(x["profile"], x["size"], x["seed"]) for x in rows}))
    v["n_questions"] = num(len(arm(LW)))
    v["f1_talon"] = r(stats.mean([x["f1"] for x in arm("talon")]), 3)
    v["talon_cover"] = f"{cover['talon']:.0%}"
    st = ratio_summary(paired(rows, LW, "talon"))
    v["ratio_talon"], v["ratio_talon_ci"] = ratio(st["median"]), ci(st)
    v["tok_talon"] = num(sum(x["tokens"] for x in arm("talon")))
    v["talon_unsupported"] = ", ".join(f"`{f}`" for f in sorted({x["family"] for x in every
                                                                 if x["arm"] == "talon" and ranks.unsupported(x)}))
    v["machine"] = meta.get("machine", "")
    v["lw_version"] = meta.get("lorewright", "").replace("lorewright ", "")
    for a, k in [("grep", "f1_grep"), ("naive-grep", "f1_naive")]:
        v[k] = r(stats.mean([x["f1"] for x in arm(a)]), 3)
    s = ratio_summary(paired(rows, LW, "grep"))
    v["ratio_med"], v["ratio_ci"], v["ratio_geo"], v["ratio_p"] = ratio(s["median"]), ci(s), ratio(s["geo"]), fmt_p(s["p"])
    tl, tg = sum(x["tokens"] for x in arm(LW)), sum(x["tokens"] for x in arm("grep"))
    v["tok_lw"], v["tok_grep"], v["ratio_total"] = num(tl), num(tg), ratio(tg / tl)
    v["calls_lw"], v["calls_grep"] = num(sum(x["calls"] for x in arm(LW))), num(sum(x["calls"] for x in arm("grep")))
    v["grep_multihop_calls"] = num(stats.median([x["calls"] for x in arm("grep", lambda x: x["level"] == "multi-hop")]))

    # Problems, ranks, win/draw/loss.
    acc = ranks.problems(every, ARMS, "f1")
    cost = ranks.problems(every, ARMS, "tokens")
    v["n_problems"] = num(len(acc))
    v["n_problems_all"] = num(len({(x["profile"], x["size"], x["seed"], x["family"]) for x in every}))
    body = []
    for name, tab, hb in [("accuracy (mean F1)", acc, True), ("cost (median tokens)", cost, False)]:
        avg, chi2, ff, cd, n = ranks.friedman(list(tab.values()), ARMS, hb)
        body.append([name] + [r(avg[a]) for a in ARMS] + [r(chi2, 1), r(ff, 1), r(cd, 3)])
    t["ranks"] = table(["measure"] + [LABELS[a] for a in ARMS] + ["Friedman chi2", "F(F)", "CD"], body)
    for other, pre in [("grep", "wdl"), ("talon", "wdlt")]:
        for name, metric, hb in [("acc", "f1", True), ("cost", "tokens", False)]:
            tab = ranks.problems(every, [LW, other], metric)
            w, d, l_ = ranks.win_draw_loss(list(tab.values()), LW, other, hb)
            v[f"{pre}_{name}_w"], v[f"{pre}_{name}_d"], v[f"{pre}_{name}_l"] = str(w), str(d), str(l_)

    # Headline.
    body = []
    for a in ARMS:
        rs = arm(a)
        f1 = [x["f1"] for x in rs]
        lo, hi = stats.bootstrap(f1, stat=stats.mean)
        body.append([LABELS[a], f"{cover[a]:.0%}", f"{stats.mean(f1):.3f} ({lo:.3f} to {hi:.3f})",
                     f"{sum(x['f1'] == 1 for x in rs) / len(rs):.1%}", num(stats.median([x["tokens"] for x in rs])),
                     num(sum(x["tokens"] for x in rs)), num(sum(x["calls"] for x in rs))])
    t["headline"] = table(["method", "questions it has commands for", "mean F1 (95% CI)", "exactly right", "median tokens per question",
                           "tokens, total", "commands, total"], body)

    # Profiles and datasets.
    body = []
    for p in profiles:
        pr = PROFILES[p]
        kinds = sorted(pr["kinds"].items(), key=lambda kv: -kv[1]["share"])
        body.append([f"`{dataset_name(p, 0)[:-1]}`", pr["about"],
                     ", ".join(f"{k} {round(d['share'] * 100)}%" for k, d in kinds[:4]) + ", ...",
                     ", ".join(f"`{f}`" for f in list(dict.fromkeys(rule[1] for rule in pr["links"]))[:5])])
    t["profiles"] = table(["profile", "what it is", "kinds of note", "typed fields (first five)"], body)
    man = {}
    mpath = Path(__file__).resolve().parent.parent / "archive" / "MANIFEST.tsv"
    if mpath.exists():
        lines = mpath.read_text().splitlines()
        cols = lines[0].split("\t")
        for line in lines[1:]:
            d = dict(zip(cols, line.split("\t")))
            man.setdefault(d["dataset"], []).append(d)
    body = []
    for p in profiles:
        for sz in sizes:
            name = dataset_name(p, sz)
            m = man.get(name, [])
            notes = stats.mean([int(d["notes"]) for d in m]) if m else 0
            links = stats.mean([int(d["links"]) for d in m]) if m else 0
            qs = sum(int(d["questions"]) for d in m)
            body.append([f"`{name}`", num(notes), num(links), f"{links / notes:.1f}" if notes else "", str(len(m)), str(qs)])
    t["datasets"] = table(["dataset", "notes", "links", "links per note", "resamples", "questions"], body)
    t["families"] = table(["level", "family", "the question", "answer"],
                          [[LEVEL[f], f"`{f}`", QUESTION[f], "a number" if f == "path" else "a set of names"]
                           for lv in LEVELS for f in FAMILIES if LEVEL[f] == lv])

    # Levels and families.
    body = []
    for lv in LEVELS:
        w = lambda x, lv=lv: x["level"] == lv
        s = ratio_summary(paired(rows, LW, "grep", w))
        body.append([lv] + [num(stats.median([x["tokens"] for x in arm(a, w)])) for a in ARMS] +
                    [r(stats.mean([x["f1"] for x in arm(a, w)]), 3) for a in ARMS] +
                    [f"{ratio(s['median'])} ({ratio(s['lo'])} to {ratio(s['hi'])})"])
    t["levels"] = table(["level"] + [f"tokens, {LABELS[a]}" for a in ARMS] + [f"F1, {LABELS[a]}" for a in ARMS] +
                        ["ratio, link-aware grep / Lorewright (text) (95% CI)"], body)
    body = []
    for f in FAMILIES:
        w = lambda x, f=f: x["family"] == f
        s = ratio_summary(paired(rows, LW, "grep", w))
        body.append([f"`{f}`"] + [num(stats.median([x["tokens"] for x in arm(a, w)])) if arm(a, w) else "n/a"
                                  for a in ARMS] +
                    [f"{ratio(s['median'])} ({ratio(s['lo'])} to {ratio(s['hi'])})", fmt_p(s["p"])])
    t["family"] = table(["family"] + [LABELS[a] for a in ARMS] + ["ratio (95% CI)", "Wilcoxon p"], body)

    # Size.
    body = []
    for sz in sizes:
        cells = [num(sz)]
        for lv in LEVELS:
            s = ratio_summary(paired(rows, LW, "grep", lambda x, sz=sz, lv=lv: x["size"] == sz and x["level"] == lv))
            cells.append(ratio(s["median"]))
        cells += [r(stats.mean([x["f1"] for x in arm(a, lambda x, sz=sz: x["size"] == sz)]), 3) for a in ARMS]
        body.append(cells)
    t["size"] = table(["notes"] + [f"ratio, {lv}" for lv in LEVELS] + [f"F1, {LABELS[a]}" for a in ARMS], body)
    path = lambda sz: arm("grep", lambda x: x["family"] == "path" and x["size"] == sz)
    meds = [stats.median([x["tokens"] for x in path(sz)]) for sz in sizes]
    v["path_200"], v["path_5000"] = num(meds[0]), num(meds[-1])
    v["path_slope"] = r(stats.slope(sizes, meds))
    for sz in sizes:
        v[f"path_f1_{sz}"] = r(stats.mean([x["f1"] for x in path(sz)]))

    # Profile.
    body = []
    for p in profiles:
        w = lambda x, p=p: x["profile"] == p
        s = ratio_summary(paired(rows, LW, "grep", w))
        body.append([f"`{p}`"] + [r(stats.mean([x["f1"] for x in arm(a, w)]), 3) for a in ARMS] +
                    [f"{ratio(s['median'])} ({ratio(s['lo'])} to {ratio(s['hi'])})"])
    t["profile"] = table(["profile"] + [f"F1, {LABELS[a]}" for a in ARMS] + ["ratio (95% CI)"], body)

    # Budget.
    g = defaultdict(list)
    for x in budget:
        g[(x["size"], x["budget"])].append(x)
    body = []
    for (sz, b), xs in sorted(g.items()):
        body.append([num(sz), num(b), r(stats.mean([x["f1"] for x in xs])), f"{sum(x['f1'] == 1 for x in xs)} of {len(xs)}",
                     num(stats.median([x["calls"] for x in xs])), num(stats.median([x["chars"] for x in xs]) / 4)])
        if sz == max(s_ for s_, _ in g) and b == max(b_ for _, b_ in g):
            v["budget_5000_1600"] = f"{sum(x['f1'] == 1 for x in xs)} of {len(xs)}"
        v["budget_n"] = str(len(xs))
    t["budget"] = table(["notes", "budget", "mean F1", "exactly right", "median commands", "median tokens"], body)

    # Perf.
    by = defaultdict(list)
    for x in perf:
        by[(x["command"], x["size"])].append(x)
    cmds = list(dict.fromkeys(x["command"] for x in perf))
    psizes = sorted({x["size"] for x in perf})
    body = []
    for c in cmds:
        cells, xs, ys = [f"`{c}`"], [], []
        for sz in psizes:
            m = stats.median([x["median"] for x in by[(c, sz)]]) * 1000
            cells.append(f"{m:,.0f} ms")
            xs.append(stats.median([x["notes"] for x in by[(c, sz)]]))
            ys.append(m)
        rss = max((x["rss_kib"] or 0) for x in by[(c, psizes[-1])]) / 1024
        body.append(cells + [r(stats.slope(xs, ys)), f"{rss:,.0f} MB"])
    t["perf"] = table(["command"] + [f"{num(s_)} notes" for s_ in psizes] + ["exponent", f"peak memory at {num(psizes[-1])}"], body)

    # Errors.
    body = []
    for a in ["grep", "naive-grep", "talon"]:
        for f in FAMILIES:
            bad = [x for x in arm(a, lambda x, f=f: x["family"] == f) if x["f1"] < 1]
            if bad:
                tot = len(arm(a, lambda x, f=f: x["family"] == f))
                body.append([LABELS[a], f"`{f}`", f"{len(bad)} of {tot}", r(stats.mean([x["precision"] for x in bad])),
                             r(stats.mean([x["recall"] for x in bad])),
                             str(sum(x["calls"] >= 400 for x in bad))])
    t["errors"] = table(["method", "family", "wrong", "precision", "recall", "out of budget"], body)
    return v, t


def fill(text, v, t):
    text = re.sub(r"\{\{table:(\w+)\}\}", lambda m: t[m.group(1)], text)
    return re.sub(r"\{\{(\w+)\}\}", lambda m: v[m.group(1)], text)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("results")
    ap.add_argument("--author", default="Aaron Bostrom")
    a = ap.parse_args()
    res = Path(a.results)
    here = Path(__file__).resolve().parent
    v, t = build(res, a.author)
    text = fill((here / "paper.md").read_text(), v, t)
    left = re.findall(r"\{\{[^}]+\}\}", text)
    if left:
        raise SystemExit(f"unfilled: {left}")
    site = here / "site"
    site.mkdir(exist_ok=True)
    title = text.splitlines()[0].lstrip("# ").strip()
    body = "\n".join(text.splitlines()[1:])
    (site / "index.md").write_text(f"---\nlayout: default\ntitle: \"{title}\"\n---\n\n# {title}\n{body}")
    shutil.copy(here / "_config.yml", site / "_config.yml")
    for svg in list(res.glob("*.svg")) + list(res.parent.glob(f"{res.name}-meaning/*.svg")):
        shutil.copy(svg, site / svg.name)
    print(site / "index.md")


if __name__ == "__main__":
    main()
