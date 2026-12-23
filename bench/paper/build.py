"""Fill the paper's numbers and tables from a results folder, and write the paper as a site.

    python3 paper/build.py results/<date> [--author "Name"]

Reads results.jsonl, hard.jsonl, perf.jsonl and meta.json from the results folder, fills every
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
from lwbench import arms, hard, ranks, score, stats, svg  # noqa: E402
from lwbench.archive import dataset_name  # noqa: E402
from lwbench.profiles import PROFILES  # noqa: E402
from lwbench.report import ARMS, LABELS, LEVELS, RIVALS, fmt_p, load, paired, ratio_summary  # noqa: E402
from lwbench.tasks import FAMILIES, LEVEL  # noqa: E402

LW = "lorewright-text"
KEYS = {"saved-script": "saved", "one-off": "one", "grep": "grep", "naive-grep": "naive", "talon": "talon", "lorewright": "json"}
REVISED = {"saved-script-links": "saved script, links fixed", "saved-script-full": "saved script, links, fields and phrases fixed",
           "one-off-revised": "one-off script, fields fixed"}
# How the hard set's traps are grouped in the paper: (group, the traps in it).
NONE = ["nothing to find", "no such note", "no match", "no route", "phrase: the words, apart", "field: empty"]
GROUPS = [
    ("ways to write a link", lambda t: t.startswith("link: ")),
    ("things that only look like a link", lambda t: t.startswith("not a link: ") or t == "links to itself"),
    ("names that collide or hold odd marks", lambda t: t in ("two notes, one name", "near-identical names", "awkward name")),
    ("ways to write a field", lambda t: t.startswith("field: ") or t == "empty in many ways"),
    ("loops, long routes and several steps", lambda t: t in (
        "loop", "route of mixed links", "shorter through the text", "far apart", "many steps", "three fields in turn",
        "both of two", "nothing links here", "unwritten notes")),
    ("names said without a link", lambda t: t.startswith("mention: ")),
    ("phrases", lambda t: t.startswith("phrase: ")),
    ("tags", lambda t: t.startswith("tag: ")),
]


def group(trap):
    return "the answer is none" if trap in NONE else next(g for g, has in GROUPS if has(trap))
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
    meta = json.loads((res / "meta.json").read_text())
    arm = lambda a, w=lambda r_: True: [x for x in rows if x["arm"] == a and w(x)]
    v, t = {}, {}
    profiles = list(dict.fromkeys(x["profile"] for x in rows))
    sizes = sorted({x["size"] for x in rows})
    v["author"] = author
    v["n_datasets"] = str(len(profiles) * len(sizes))
    v["n_vaults"] = str(len({(x["profile"], x["size"], x["seed"]) for x in rows}))
    v["n_questions"] = num(len(arm(LW)))
    v["talon_cover"] = f"{cover['talon']:.0%}"
    tl = sum(x["tokens"] for x in arm(LW))
    v["tok_lw"], v["calls_lw"] = num(tl), num(sum(x["calls"] for x in arm(LW)))
    body = []
    for a, k in KEYS.items():
        rs = arm(a)
        v[f"f1_{k}"] = r(stats.mean([x["f1"] for x in rs]), 3)
        v[f"tok_{k}"], v[f"calls_{k}"] = num(sum(x["tokens"] for x in rs)), num(sum(x["calls"] for x in rs))
        s = ratio_summary(paired(rows, LW, a))
        both = {(x["profile"], x["size"], x["seed"], x["task"]) for x in rs}
        same = sum(x["tokens"] for x in arm(LW) if (x["profile"], x["size"], x["seed"], x["task"]) in both)
        v[f"ratio_{k}"], v[f"ci_{k}"], v[f"total_{k}"] = ratio(s["median"]), ci(s), ratio(sum(x["tokens"] for x in rs) / same)
        fam = [f for f in FAMILIES if arm(a, lambda x, f=f: x["family"] == f)]
        mid = lambda b, f: stats.median([x["tokens"] for x in arm(b, lambda x: x["family"] == f)])
        v[f"fam_{k}"], v[f"fams_{k}"] = str(sum(mid(LW, f) < mid(a, f) for f in fam)), str(len(fam))
        v[f"saves_{k}"] = num(stats.median([b_ - a_ for a_, b_ in paired(rows, LW, a)]))
        v[f"mean_saves_{k}"] = num(stats.mean([b_ - a_ for a_, b_ in paired(rows, LW, a)]))
        if a != "lorewright":
            body.append([LABELS[a], f"{ratio(s['median'])} ({ratio(s['lo'])} to {ratio(s['hi'])})", v[f"total_{k}"],
                         f"{v[f'fam_{k}']} of {v[f'fams_{k}']}", v[f"saves_{k}"], fmt_p(s["p"])])
    t["ratios"] = table(["method", "median ratio (95% CI)", "ratio of totals", "families where Lorewright's median is lower",
                         "median tokens Lorewright saves per question", "Wilcoxon p"], body)
    tok = score.Tokens()
    v["tok_helper"], v["tok_skill"] = num(tok.count([arms.SavedScript.setup_text()])[0]), num(meta["skill_tokens"])
    v["helper_lines"] = str(len(arms.SavedScript.setup_text().splitlines()))
    v["machine"] = meta.get("machine", "")
    v["lw_version"] = meta.get("lorewright", "").replace("lorewright ", "")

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
    for other, k in KEYS.items():
        for name, metric, hb in [("acc", "f1", True), ("cost", "tokens", False)]:
            tab = ranks.problems(every, [LW, other], metric)
            w, d, l_ = ranks.win_draw_loss(list(tab.values()), LW, other, hb)
            v[f"{name}_{k}_w"], v[f"{name}_{k}_d"], v[f"{name}_{k}_l"] = str(w), str(d), str(l_)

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

    # Families.
    body = []
    for f in FAMILIES:
        w = lambda x, f=f: x["family"] == f
        cells = []
        for a in ARMS:
            xs = arm(a, w)
            f1 = stats.mean([x["f1"] for x in xs]) if xs else 0
            cells.append((num(stats.median([x["tokens"] for x in xs])) + ("" if f1 == 1 else f" ({f1:.3f})")) if xs else "n/a")
        body.append([f"`{f}`"] + cells)
    t["family"] = table(["family"] + [LABELS[a] for a in ARMS], body)
    body = []
    for sz in sizes:
        w = lambda x, sz=sz: x["size"] == sz
        body.append([num(sz)] + [r(stats.mean([x["f1"] for x in arm(a, w)]), 3) for a in ARMS] +
                    [ratio(ratio_summary(paired(rows, LW, a, w))["median"]) for a in RIVALS])
    t["size"] = table(["notes"] + [f"F1, {LABELS[a]}" for a in ARMS] + [f"ratio, {LABELS[a]}" for a in RIVALS], body)
    path = lambda a, sz: arm(a, lambda x: x["family"] == "path" and x["size"] == sz)
    for sz in sizes:
        v[f"path_f1_{sz}"] = r(stats.mean([x["f1"] for x in path("grep", sz)]))
        v[f"path_{sz}"] = num(stats.median([x["tokens"] for x in path("grep", sz)]))

    # The hard set.
    hrows = load(res / "hard.jsonl") + load(res / "hard-revised.jsonl")
    harms = [a for a in ARMS if a != "lorewright" and any(x["method"] == a for x in hrows)]
    share = lambda xs: sum(x["f1"] == 1 for x in xs) / len(xs)
    of = lambda a, w=lambda x: True: [x for x in hrows if x["method"] == a and w(x)]
    v["n_hard"], v["n_hard_vaults"] = num(len(of(LW))), str(len({x["dataset"] for x in hrows}))
    v["n_traps"] = str(len({x["trap"] for x in hrows}))
    names = [g for g, _ in GROUPS] + ["the answer is none"]
    vals, body = {}, []
    for g in names:
        cells = []
        for a in harms:
            xs = of(a, lambda x: group(x["trap"]) == g)
            by = defaultdict(list)
            for x in xs:
                by[x["dataset"]].append(x)
            lo, hi = stats.bootstrap([share(q) for q in by.values()], stat=stats.mean)
            vals[(g, LABELS[a])] = (100 * share(xs), 100 * lo, 100 * hi)
            cells.append(f"{share(xs):.0%}")
        body.append([g, num(len(of(LW, lambda x: group(x["trap"]) == g)))] + cells)
    body.append(["**all**", v["n_hard"]] + [f"**{share(of(a)):.0%}**" for a in harms])
    t["hard"] = table(["the trap is in", "questions"] + [LABELS[a] for a in harms], body)
    (res / "hard-by-group.svg").write_text(svg.dots(
        "Questions answered exactly right on the hard set, by kind of trap",
        f"{v['n_hard']} questions a method over {v['n_hard_vaults']} vaults; whiskers are 95% bootstrap intervals over vaults.",
        names, [LABELS[a] for a in harms], vals, "per cent exactly right", log=False, lo=0, hi=100, width=900,
        colours=[svg.SERIES[ARMS.index(a)] for a in harms]))
    traps = [x for x in hard.RULES if any(q["trap"] == x for q in hrows)]
    body, passes = [], defaultdict(lambda: [0, 0, 0])
    for trap in sorted(traps, key=lambda x: names.index(group(x))):
        cells = []
        for a in harms:
            z = share(of(a, lambda x: x["trap"] == trap))
            passes[a][0 if z == 1 else 2 if z == 0 else 1] += 1
            cells.append(f"{z:.0%}")
        body.append([trap, str(len(of(LW, lambda x: x["trap"] == trap)))] + cells)
    t["traps"] = table(["trap", "questions"] + [LABELS[a] for a in harms], body)
    body = []
    for a in harms:
        k = "lw" if a == LW else KEYS[a]
        bad = [x for x in of(a) if x["f1"] < 1]
        quiet = [x for x in bad if not x["warned"]]
        v[f"hard_{k}"], v[f"hard_f1_{k}"] = f"{share(of(a)):.0%}", r(stats.mean([x["f1"] for x in of(a)]), 3)
        v[f"always_{k}"], v[f"some_{k}"], v[f"never_{k}"] = map(str, passes[a])
        v[f"wrong_{k}"], v[f"quiet_{k}"], v[f"quiet_share_{k}"] = num(len(bad)), num(len(quiet)), f"{len(quiet) / len(bad):.0%}"
        body.append([LABELS[a], v[f"hard_{k}"], v[f"hard_f1_{k}"], *map(str, passes[a]), num(len(bad)), num(len(quiet)),
                     num(stats.median([x["tokens"] for x in of(a)]))])
    t["hardsum"] = table(["method", "exactly right", "mean F1", "traps never failed", "traps failed sometimes", "traps always failed",
                          "wrong answers", "of them, with no sign of trouble", "median tokens"], body)

    equal = lambda a: stats.mean([share(of(a, lambda x: x["trap"] == trap)) for trap in traps])
    failed = lambda a: {trap for trap in traps if not any(x["f1"] == 1 for x in of(a, lambda x: x["trap"] == trap))}
    for a in harms:
        v[f"equal_{'lw' if a == LW else KEYS[a]}"] = f"{equal(a):.0%}"
    for a in ("saved-script", "saved-script-links"):
        v["loops_" + a.split("-")[-1].replace("script", "saved")] = f"{share(of(a, lambda x: group(x['trap']) == 'loops, long routes and several steps')):.0%}"
    v["cleared_links"] = str(len(failed("saved-script") - failed("saved-script-links")))
    exact = lambda a: {(x["dataset"], x["id"]) for x in of(a) if x["f1"] == 1}
    v["grep_beats_lw"] = num(len(exact("grep") - exact(LW)))

    # The scripts revised with the results in hand.
    body = []
    for a in [LW, "saved-script", "saved-script-links", "saved-script-full", "one-off", "one-off-revised"]:
        text = arms.SCRIPTS[a].setup_text() if a.startswith("saved") else None
        lines, size = (str(len(text.splitlines())), num(tok.count([text])[0])) if text else ("", "")
        body.append([REVISED.get(a) or LABELS[a], "afterwards" if a in REVISED else "before", lines, size, f"{share(of(a)):.0%}",
                     f"{equal(a):.0%}", str(len(failed(a))), num(stats.median([x["tokens"] for x in of(a)]))])
        v["rev_" + a.split("-")[-1]], v["lines_" + a.split("-")[-1]] = f"{share(of(a)):.0%}", lines
    t["revised"] = table(["method", "written", "lines", "tokens to write", "exactly right", "traps counted equally",
                          "traps always failed", "median tokens per question"], body)
    every_arm = harms + list(REVISED)
    fams = list(dict.fromkeys(x["family"] for x in hrows))
    fshare = lambda a, f: f"{share(of(a, lambda x: x['family'] == f)):.0%}"
    t["hardfam"] = table(["family", "questions"] + [LABELS.get(a) or REVISED[a] for a in every_arm],
                         [[f"`{f}`", num(len(of(LW, lambda x, f=f: x["family"] == f)))] + [fshare(a, f) for a in every_arm] for f in fams])
    for f in ("lookup", "tagged"):
        v[f"fam_lw_{f}"], v[f"fam_grep_{f}"] = fshare(LW, f), fshare("grep", f)
    srows = load(res / "standard-revised.jsonl")
    bad = {REVISED[a]: sum(x["f1"] < 1 for x in srows if x["method"] == a) for a in REVISED}
    asked = num(len(srows) // len(REVISED))
    v["rev_std"] = f"All three are still exact on all {asked} questions of the standard set." if not any(bad.values()) else \
        f"On the {asked} questions of the standard set they are wrong on " + ", ".join(f"{n} ({a})" for a, n in bad.items()) + "."

    # Lorewright after the repairs, beside its first scores.
    fix = res.parent / f"{res.name}-repair"
    fmeta = json.loads((fix / "meta.json").read_text())
    v["fix_version"], v["fix_skill"] = fmeta["lorewright"].replace("lorewright ", ""), num(fmeta["skill_tokens"])
    fhard, ffresh, fstd = (load(fix / f"{x}.jsonl") for x in ("hard", "fresh", "standard"))
    said = lambda rs, m: [x for x in rs if x["method"] == m]
    NAMES = "lorewright-names"
    std_old = lambda a: [{**x, "method": a} for x in arm(a)]
    score_of = lambda rs: f"{share(rs):.0%}" if rs else ""
    med = lambda rs: num(stats.median([x["tokens"] for x in rs]))
    body = []
    for label, first, fresh, std in [
            ("Lorewright (text), first build", of(LW), said(ffresh, "lorewright-text-before"), std_old(LW)),
            ("Lorewright (text), repaired", said(fhard, LW), said(ffresh, LW), said(fstd, LW)),
            ("Lorewright (names only), repaired", said(fhard, NAMES), said(ffresh, NAMES), said(fstd, NAMES)),
            ("saved script, first version", of("saved-script"), said(ffresh, "saved-script"), std_old("saved-script")),
            ("saved script, links, fields and phrases fixed", of("saved-script-full"), said(ffresh, "saved-script-full"), said(srows, "saved-script-full")),
            ("one-off script, first version", of("one-off"), said(ffresh, "one-off"), std_old("one-off"))]:
        body.append([label, score_of(first), score_of(fresh), score_of(std), med(std), num(sum(x["tokens"] for x in std))])
    t["repair"] = table(["method", "hard set", "30 fresh vaults", "standard set", "median tokens, standard set", "total tokens, standard set"], body)
    v["ref_before"], v["ref_after"] = num(meta["reference_tokens"]), num(fmeta["reference_tokens"])
    for rs, k in ((said(fhard, NAMES), "names"), (of("saved-script-full"), "full")):
        v[f"hard_{k}_med"], v[f"hard_{k}_tot"] = med(rs), num(sum(x["tokens"] for x in rs))
    v["n_fresh"] = str(len({x["dataset"] for x in ffresh}))
    mids = lambda rs, f: stats.median([x["tokens"] for x in rs if x["family"] == f])
    for a, k in (("one-off", "one"), ("saved-script", "saved")):
        v[f"names_fam_{k}"] = str(sum(mids(said(fstd, NAMES), f) < mids(arm(a), f) for f in FAMILIES))
    v["lw_med"] = med(arm(LW))
    v["names_med"], v["saved_med"] = med(said(fstd, NAMES)), med(arm("saved-script"))
    v["fix_hard"], v["fix_fresh"] = score_of(said(fhard, LW)), score_of(said(ffresh, LW))
    big = max(x["size"] for x in perf)
    slow = lambda rs: num(1000 * stats.median([x["median"] for x in rs if x["command"] == "find" and x["size"] == big]))
    v["find_before"], v["find_after"] = slow(perf), slow(load(fix / "perf.jsonl"))

    # Search, then links (from the search-by-meaning results).
    md = (res.parent / "2026-12-22-meaning" / "MEANING.md").read_text(encoding="utf-8")
    block = md.split("## HotpotQA: pairs with a link", 1)[1].split("\n## ", 1)[0]
    keep = ("| Both", "|---", "| Search by meaning", "| Ranked find", "| Meaning + links", "| Find + links", "| grep", "| bge")
    t["split"] = "\n".join(x for x in block.splitlines() if x.startswith(keep))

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
    for a in ["saved-script", "one-off", "grep", "naive-grep", "talon"]:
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
    for old in site.glob("*.svg"):
        old.unlink()
    for name in re.findall(r"\]\(([\w-]+\.svg)\)", text):
        shutil.copy(res / name, site / name)
    print(site / "index.md")


if __name__ == "__main__":
    main()
