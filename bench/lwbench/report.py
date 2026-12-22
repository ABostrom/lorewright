"""Turns results.jsonl (and perf.jsonl when present) into REPORT.md and SVG charts, with medians,
bootstrap 95% confidence intervals and Wilcoxon signed-rank tests on paired tasks."""
from __future__ import annotations

import json
import math
from collections import defaultdict
from pathlib import Path

from . import ranks, stats, svg
from .tasks import FAMILIES

LW = "lorewright-text"  # the Lorewright arm the ratios are taken against (set in build)
LEVELS = ["simple", "multi-hop", "vault-wide"]
ARMS = ["lorewright-text", "lorewright", "grep", "naive-grep", "talon"]
LABELS = {"lorewright-text": "Lorewright (text)", "lorewright": "Lorewright (JSON)",
          "grep": "link-aware grep", "naive-grep": "literal grep", "talon": "talon"}


def label(a):
    return LABELS.get(a, a)


def load(path: Path):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()] if path.exists() else []


def key(r):
    return (r["profile"], r["size"], r["seed"], r["task"])


def paired(rows, a, b, where=lambda r: True, metric="tokens"):
    """[(a's value, b's value)] for the same task, both arms."""
    A = {key(r): r for r in rows if r["arm"] == a and where(r)}
    B = {key(r): r for r in rows if r["arm"] == b and where(r)}
    return [(A[k][metric], B[k][metric]) for k in sorted(A) if k in B]


def ratio_summary(pairs, seed=0):
    """Median of b/a per task with a bootstrap CI, geometric mean, Wilcoxon on log values."""
    rs = [b / a for a, b in pairs if a > 0 and b > 0]
    if not rs:
        return None
    lo, hi = stats.bootstrap(rs, seed=seed)
    _, z, p, n = stats.wilcoxon([math.log(b) for a, b in pairs if a > 0 and b > 0],
                                [math.log(a) for a, b in pairs if a > 0 and b > 0])
    return {"median": stats.median(rs), "lo": lo, "hi": hi, "geo": stats.geomean(rs), "p": p, "n": len(rs),
            "a_wins": sum(1 for a, b in pairs if a < b), "b_wins": sum(1 for a, b in pairs if b < a)}


def fmt_p(p):
    return "< 0.0001" if p < 1e-4 else f"{p:.4f}"


def x(v):
    return f"{v:.1f}x" if v >= 1 else f"{v:.2f}x"


def table(head, body):
    out = ["| " + " | ".join(head) + " |", "|" + "|".join("---" for _ in head) + "|"]
    out += ["| " + " | ".join(str(c) for c in row) + " |" for row in body]
    return out


def build(out: Path):
    rows = load(out / "results.jsonl")
    perf = load(out / "perf.jsonl")
    meta = json.loads((out / "meta.json").read_text()) if (out / "meta.json").exists() else {}
    global LW
    arms = [a for a in ARMS if any(r["arm"] == a for r in rows)]
    LW = "lorewright-text" if "lorewright-text" in arms else "lorewright"
    md = ["# Lorewright benchmark report", ""]
    if meta:
        md += [f"Lorewright `{meta.get('lorewright')}` (commit `{meta.get('commit')}`), run {meta.get('started')}. "
               f"Profiles: {', '.join(meta.get('profiles', []))}. Sizes: {', '.join(map(str, meta.get('sizes', [])))} notes. "
               f"Seeds: {', '.join(map(str, meta.get('seeds', [])))}. {meta.get('per_family')} tasks per family per vault. "
               f"Tokens: {meta.get('tokenizer')}. Machine: {meta.get('machine')}.", ""]
    if rows:
        every = rows
        # Questions a method has no command for count in its coverage and are left out elsewhere.
        rows = [r for r in rows if not ranks.unsupported(r)]
        md += headline(rows, arms, every) + over_problems(every, arms, out) + by_level(rows, arms) + by_family(rows, arms, out) + by_size(rows, arms, out) \
            + by_profile(rows, arms)
    if perf:
        md += perf_section(perf, out)
    md += method()
    (out / "REPORT.md").write_text("\n".join(md) + "\n")
    return out / "REPORT.md"


def headline(rows, arms, every=None):
    md = ["## Headline", ""]
    body = []
    for a in arms:
        rs = [r for r in rows if r["arm"] == a]
        f1 = [r["f1"] for r in rs]
        lo, hi = stats.bootstrap(f1, stat=stats.mean)
        n_all = sum(1 for r in (every or rows) if r["arm"] == a)
        body.append([a, f"{len(rs)} of {n_all}", f"{stats.mean(f1):.3f} ({lo:.3f} to {hi:.3f})",
                     f"{sum(1 for r in rs if r['f1'] == 1) / len(rs):.1%}",
                     f"{sum(r['tokens'] for r in rs):,}", f"{stats.median([r['tokens'] for r in rs]):,.0f}",
                     f"{sum(r['calls'] for r in rs):,}", f"{sum(r['secs'] for r in rs):.1f}"])
    md += table(["arm", "tasks it has commands for", "mean F1 (95% CI)", "exactly right", "tokens read, total", "median tokens per task",
                 "commands", "seconds"], body) + [""]
    s = ratio_summary(paired(rows, LW, "grep"))
    if s:
        md += [f"Per task, link-aware grep read a median **{x(s['median'])}** the tokens Lorewright did "
               f"(95% CI {x(s['lo'])} to {x(s['hi'])}; geometric mean {x(s['geo'])}; Wilcoxon signed-rank p {fmt_p(s['p'])}, "
               f"n = {s['n']}), reading Lorewright's text output. Lorewright read less on {s['a_wins']} tasks, grep on {s['b_wins']}.", ""]
    tl = sum(r["tokens"] for r in rows if r["arm"] == LW)
    tg = sum(r["tokens"] for r in rows if r["arm"] == "grep")
    if tl:
        md += [f"In total over every task, link-aware grep read **{x(tg / tl)}** the tokens and ran "
               f"{x(sum(r['calls'] for r in rows if r['arm'] == 'grep') / max(1, sum(r['calls'] for r in rows if r['arm'] == LW)))} "
               f"the commands. The total is driven by the multi-hop questions, where grep has to walk links one note at a time; "
               f"the per-task median is the typical single question.", ""]
    j = ratio_summary(paired(rows, "lorewright", "grep")) if LW != "lorewright" else None
    if j:
        md += [f"Counting Lorewright's wordier `--json` output instead: **{x(j['median'])}** "
               f"(95% CI {x(j['lo'])} to {x(j['hi'])}; geometric mean {x(j['geo'])}; p {fmt_p(j['p'])}).", ""]
    return md


def over_problems(rows, arms, out):
    """Methods compared as classifiers are compared over datasets: one problem is one vault and one
    task family; average ranks, Friedman and Nemenyi tests, critical difference diagrams, pairwise
    scatter plots and win/draw/loss counts."""
    md = ["## Ranks over problems", "",
          "A problem is one dataset (vault) and one task family. Each method's score on a problem is its mean F1, "
          "or its median tokens read, over that problem's tasks. Methods are ranked on each problem (1 is best; ties "
          "share the mean rank) and the average ranks compared with the Friedman test and the Nemenyi post-hoc test "
          "(Demsar, 2006). Methods joined by a bar in a critical difference diagram are not significantly different "
          "at alpha 0.05.", ""]
    gaps = {a: sorted({r["family"] for r in rows if r["arm"] == a and ranks.unsupported(r)}) for a in arms}
    gaps = {a: f for a, f in gaps.items() if f}
    if gaps:
        md += ["Coverage: " + "; ".join(f"{label(a)} has no command for {', '.join(f)}" for a, f in gaps.items())
               + ". Problems of those families are left out of the ranks below, as a classifier that cannot take "
               "a dataset's kind of data is left off that dataset.", ""]
    body = []
    for metric, hb, name in [("f1", True, "accuracy"), ("tokens", False, "cost")]:
        table_ = list(ranks.problems(rows, arms, metric).values())
        if len(table_) < 2 or len(arms) < 2:
            return []
        avg, chi2, ff, cd, n = ranks.friedman(table_, arms, hb)
        what = "mean F1" if metric == "f1" else "median tokens read"
        (out / f"cd-{name}.svg").write_text(svg.cd_diagram(
            f"Critical difference diagram, {what}", f"Average ranks over {n} problems; Nemenyi test, alpha 0.05.",
            avg, ranks.cliques(avg, cd), cd, LABELS))
        body.append([name, str(n)] + [f"{avg[a]:.2f}" for a in arms] + [f"{chi2:.1f}", f"{ff:.1f}", f"{cd:.3f}"])
    md += table(["measure", "problems"] + [f"rank, {label(a)}" for a in arms] +
                ["Friedman chi2", "Iman-Davenport F", "CD"], body) + [""]
    md += ["![Critical difference diagram, accuracy](cd-accuracy.svg)", "",
           "![Critical difference diagram, cost](cd-cost.svg)", ""]
    if LW in arms and "grep" in arms:
        acc = ranks.problems(rows, [LW, "grep"], "f1")
        cost = ranks.problems(rows, [LW, "grep"], "tokens")
        wdl = []
        for other in [o for o in ("grep", "naive-grep", "talon") if o in arms]:
            for name, metric, hb in [("accuracy", "f1", True), ("cost", "tokens", False)]:
                tab = ranks.problems(rows, [LW, other], metric)
                w, d, l_ = ranks.win_draw_loss(list(tab.values()), LW, other, hb)
                wdl.append([label(other), name, w, d, l_])
        md += [f"Pairwise, {label(LW)} against each other method, per problem (wins are {label(LW)}'s):", ""]
        md += table(["against", "measure", "wins", "draws", "losses"], wdl) + [""]
        # Accuracy per problem sits at 1 for Lorewright almost everywhere, so only cost is plotted.
        lv = {r["family"]: r["level"] for r in rows}
        pts = defaultdict(list)
        for k, v in cost.items():
            pts[lv[k[3]]].append((v["grep"], v[LW]))
        (out / "pairwise-cost.svg").write_text(svg.scatter(
            f"Median tokens read per problem, {label(LW)} against link-aware grep",
            "Below the diagonal: Lorewright read fewer tokens. Log scales.",
            [x_ for x_ in LEVELS if pts[x_]], pts, "link-aware grep, median tokens read",
            f"{label(LW)}, median tokens read", log=True))
        md += ["![Pairwise cost](pairwise-cost.svg)", ""]
    return md


def by_level(rows, arms):
    md = ["## By kind of question", "",
          "Simple: one note or one search (lookup, who links here, a phrase, a two-field filter). Multi-hop: "
          "following links (a path between two notes, everything of a kind within two links, ancestors). "
          "Vault-wide: one answer about the whole vault (unwritten notes, unlinked mentions).", ""]
    body = []
    for lv in LEVELS:
        w = lambda r, lv=lv: r["level"] == lv
        s = ratio_summary(paired(rows, LW, "grep", w))
        f1 = {a: stats.mean([r["f1"] for r in rows if r["arm"] == a and w(r)]) for a in arms}
        med = {a: stats.median([r["tokens"] for r in rows if r["arm"] == a and w(r)]) for a in arms}
        body.append([lv] + [f"{med[a]:,.0f}" for a in arms] + [f"{f1[a]:.3f}" for a in arms] +
                    ([f"{x(s['median'])} ({x(s['lo'])} to {x(s['hi'])})", fmt_p(s["p"])] if s else ["", ""]))
    md += table(["level"] + [f"median tokens, {a}" for a in arms] + [f"F1, {a}" for a in arms] +
                ["grep / Lorewright tokens (95% CI)", "p"], body) + [""]
    return md


def by_family(rows, arms, out):
    md = ["## By task family", "", "![Tokens per task by family](tokens-by-family.svg)", ""]
    body, vals, fvals = [], {}, {}
    fams = [f for f in FAMILIES if any(r["family"] == f for r in rows)]
    for f in fams:
        w = lambda r, f=f: r["family"] == f
        s = ratio_summary(paired(rows, LW, "grep", w))
        cells = [f]
        for a in arms:
            ts = [r["tokens"] for r in rows if r["arm"] == a and w(r)]
            if not ts:  # no command for this family
                cells.append("n/a")
                continue
            lo, hi = stats.bootstrap(ts)
            vals[(f, a)] = (stats.median(ts), lo, hi)
            f1 = [r["f1"] for r in rows if r["arm"] == a and w(r)]
            flo, fhi = stats.bootstrap(f1, stat=stats.mean)
            fvals[(f, a)] = (stats.mean(f1), flo, fhi)
            calls = stats.median([r["calls"] for r in rows if r["arm"] == a and w(r)])
            cells.append(f"{stats.median(ts):,.0f} / {calls:g} / {stats.mean(f1):.3f}")
        cells += [f"{x(s['median'])} ({x(s['lo'])} to {x(s['hi'])})", fmt_p(s["p"])] if s else ["", ""]
        body.append(cells)
    md += ["Each arm's cell: median tokens per task / median commands per task / mean F1.", ""]
    md += table(["family"] + arms + ["grep / Lorewright tokens (95% CI)", "p"], body) + [""]
    (out / "tokens-by-family.svg").write_text(svg.dots(
        "Median tokens read per task, by task family", "All datasets and resamples; whiskers are 95% bootstrap intervals. Log scale.",
        fams, [label(a) for a in arms], {(f, label(a)): v for (f, a), v in vals.items()}, "tokens read per task (log scale)"))
    return md


def by_size(rows, arms, out):
    sizes = sorted({r["size"] for r in rows})
    md = ["## By vault size", "", "![Token ratio by size](ratio-by-size.svg)", ""]
    body, pts = [], defaultdict(list)
    for sz in sizes:
        cells = [f"{sz:,}"]
        for lv in LEVELS:
            s = ratio_summary(paired(rows, LW, "grep", lambda r: r["size"] == sz and r["level"] == lv))
            cells.append(f"{x(s['median'])} ({x(s['lo'])} to {x(s['hi'])})" if s else "")
            if s:
                pts[lv].append((sz, s["median"]))
        for a in arms:
            cells.append(f"{stats.mean([r['f1'] for r in rows if r['arm'] == a and r['size'] == sz]):.3f}")
        body.append(cells)
    md += table(["notes"] + [f"grep / Lorewright tokens, {lv}" for lv in LEVELS] + [f"F1, {a}" for a in arms], body) + [""]
    if len(sizes) > 1:
        (out / "ratio-by-size.svg").write_text(svg.lines(
            "Token ratio, link-aware grep / Lorewright (text), by vault size", "Median of the per-task ratio for each level of task. Log scales.",
            [lv for lv in LEVELS if pts[lv]], pts, "notes in the vault", "grep tokens / Lorewright tokens"))
    return md


def by_profile(rows, arms):
    md = ["## By kind of knowledge base", ""]
    body = []
    for p in sorted({r["profile"] for r in rows}):
        s = ratio_summary(paired(rows, LW, "grep", lambda r: r["profile"] == p))
        body.append([p] + [f"{stats.mean([r['f1'] for r in rows if r['arm'] == a and r['profile'] == p]):.3f}" for a in arms] +
                    ([f"{x(s['median'])} ({x(s['lo'])} to {x(s['hi'])})", fmt_p(s["p"])] if s else ["", ""]))
    md += table(["profile"] + [f"F1, {a}" for a in arms] + ["grep / Lorewright tokens (95% CI)", "p"], body) + [""]
    return md


def perf_section(perf, out):
    md = ["## Speed and memory", "",
          "Each command is a fresh process (it reads the vault every time), warm file cache, median of repeated runs. "
          "Peak memory is the process's max RSS. The scaling exponent is the slope of log time on log notes "
          "(1.0 = time grows in step with the vault).", "", "![Latency by vault size](latency.svg)", "",
          "![Peak memory by vault size](memory.svg)", ""]
    cmds = list(dict.fromkeys(r["command"] for r in perf))
    sizes = sorted({r["notes"] for r in perf if r["profile"] == perf[0]["profile"]})
    by = defaultdict(list)
    for r in perf:
        by[(r["command"], r["size"])].append(r)
    nominal = sorted({r["size"] for r in perf})
    body = []
    for c in cmds:
        cells = [c]
        xs, ys = [], []
        for sz in nominal:
            rs = by[(c, sz)]
            if not rs:
                cells.append("")
                continue
            m = stats.median([r["median"] for r in rs]) * 1000
            cells.append(f"{m:,.0f} ms")
            xs.append(stats.median([r["notes"] for r in rs]))
            ys.append(m)
        rss = max((r["rss_kib"] or 0) for r in perf if r["command"] == c and r["size"] == nominal[-1]) / 1024
        cells += [f"{stats.slope(xs, ys):.2f}" if len(xs) > 1 else "", f"{rss:,.0f} MB"]
        body.append(cells)
    md += ["Median over the profiles at each size.", ""]
    md += table(["command"] + [f"{s:,} notes" for s in nominal] + ["scaling exponent", f"peak memory at {nominal[-1]:,}"], body) + [""]
    shown = [c for c in ["check", "query", "refs", "around", "find", "grep -r (floor)"] if c in cmds]
    pts = {c: [(sz, stats.median([r["median"] for r in by[(c, sz)]]) * 1000) for sz in nominal if by[(c, sz)]] for c in shown}
    (out / "latency.svg").write_text(svg.lines(
        "Lorewright command time against vault size", "Fresh process per run, including loading the vault. Median over datasets. Log scales.",
        shown, pts, "notes in the vault", "milliseconds"))
    if all(r["rss_kib"] for r in perf):
        mpts = {c: [(sz, stats.median([r["rss_kib"] for r in by[(c, sz)]]) / 1024) for sz in nominal if by[(c, sz)]]
                for c in shown}
        (out / "memory.svg").write_text(svg.lines(
            "Lorewright peak memory against vault size", "Maximum resident set size, median over datasets. Log scales.",
            shown, mpts, "notes in the vault", "MB"))
    return md


def method():
    return ["## How this was measured", "",
            "- **Vaults are generated, not borrowed.** `lwbench.worldgen` builds a knowledge base as a graph from a seed, "
            "writes it as Markdown notes with typed frontmatter, and writes the true answers beside it. The truth comes from "
            "the graph, never from reading the vault back, so no tool marks its own homework. Three kinds of knowledge base: "
            "a game world, an engineering wiki (modules, services, APIs, decisions) and a team wiki (people, projects, meetings).",
            "- **Real-vault traps are planted:** links in another case, links with display text and aliases, names inside other "
            "names, names said in prose without a link (sometimes on a line that also links them), links to unwritten notes, hubs.",
            "- **Arms answer from tool output alone, with perfect reasoning.** This measures what each tool lets an agent find and "
            "what it costs to read, not how well a model reasons. `grep` is link-aware grep (find, grep and cat, allowing for how links are written: "
            "case-insensitive where links are, `-l` where only names are needed, cutting links out before looking for plain "
            "mentions). `naive-grep` is literal grep, the same without those allowances. `lorewright` reads the CLI's `--json` "
            "output, which is wordier than its text output, so its cost is if anything overstated.",
            "- **Cost** is every command and everything it printed, in tokens. **Accuracy** is precision, recall and F1 of the "
            "answer set against the truth (a path length scores 1 when equal). Pairs are the same task on the same vault; "
            "ratios are per task, summarised by the median with a 95% percentile bootstrap CI (2,000 resamples), and tested "
            "with a two-sided Wilcoxon signed-rank test on log tokens.",
            "- **Limits:** no live model in the loop yet (the next layer); generated prose is plainer than real writing; one "
            "machine; times include process start. Re-run with `python3 -m lwbench all` (see bench/README.md).", ""]


def main(argv=None):
    import argparse
    ap = argparse.ArgumentParser(prog="python3 -m lwbench.report")
    ap.add_argument("out", nargs="?", default="bench/results/latest")
    a = ap.parse_args(argv)
    print(build(Path(a.out)))


if __name__ == "__main__":
    main()
