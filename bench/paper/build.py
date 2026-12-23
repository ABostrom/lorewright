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
import math
import re
import shutil
from collections import defaultdict
from pathlib import Path

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import arms, hard, ranks, score, stats, svg  # noqa: E402
from lwbench.archive import dataset_name  # noqa: E402
from lwbench.profiles import PROFILES  # noqa: E402
from lwbench.report import LABELS, LEVELS, RIVALS, by_family, compare, fmt_p, load, paired, ratio_summary  # noqa: E402
from lwbench.tasks import FAMILIES, LEVEL  # noqa: E402

LW, NAMES, SCRIPT = "lorewright-text", "lorewright-names", "lorewright-script"
KEYS = {"saved-script": "saved", "one-off": "one", "grep": "grep", "naive-grep": "naive", "talon": "talon", "obsidiantools": "ot"}
ARMS = [LW, *KEYS]
OUTSIDE = ["talon", "obsidiantools"]  # run afresh for the gaps folder; talon's first rows came from a harness with a fault in it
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
    gaps = res.parent / f"{res.name}-gaps"
    gmeta = json.loads((gaps / "meta.json").read_text())
    gstd = load(gaps / "standard.jsonl")
    by_name = {dataset_name(p, 0)[:-1]: p for p in PROFILES}
    for x in gstd:  # in the shape of results.jsonl
        name, x["seed"] = x["dataset"].rsplit("_", 1)
        kind, size = re.fullmatch(r"(\D+)(\d+)", name).groups()
        x.update(arm=x["method"], profile=by_name[kind], size=int(size), seed=int(x["seed"]), task=int(x["id"].rsplit("/")[-1]))
    every = [x for x in load(res / "results.jsonl") if x["arm"] in ARMS and x["arm"] not in OUTSIDE] + \
        [x for x in gstd if x["arm"] in OUTSIDE]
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
        body.append([LABELS[a], f"{ratio(s['median'])} ({ratio(s['lo'])} to {ratio(s['hi'])})", v[f"total_{k}"],
                     f"{v[f'fam_{k}']} of {v[f'fams_{k}']}", v[f"saves_{k}"]])
    t["ratios"] = table(["method", "median ratio (95% CI)", "ratio of totals", "families where Lorewright's median is lower",
                         "median tokens Lorewright saves per question"], body)
    tok = score.Tokens()
    v["tok_helper"], v["tok_skill"] = num(tok.count([arms.SavedScript.setup_text()])[0]), num(meta["skill_tokens"])
    v["helper_lines"] = str(len(arms.SavedScript.setup_text().splitlines()))
    v["machine"] = meta.get("machine", "")
    v["lw_version"] = meta.get("lorewright", "").replace("lorewright ", "")

    # Problems, ranks, win/draw/loss.
    done = compare(every, ARMS, gaps)
    by_family(rows, ARMS, gaps)  # its figure
    v["n_problems"] = num(done["cost"]["n"])
    v["n_problems_all"] = num(len({(x["profile"], x["size"], x["family"]) for x in every}))
    what = {"accuracy": "accuracy (mean F1)", "cost": "cost (median tokens)"}
    t["ranks"] = table(["measure"] + [LABELS[a] for a in ARMS] + ["Friedman chi2", "F(F)"],
                       [[what[k]] + [r(d["avg"][a]) for a in ARMS] + [r(d["chi2"], 1), r(d["ff"], 1)] for k, d in done.items()])
    t["pairs"] = table(["pair", "accuracy", "cost"],
                       [[f"{LABELS[a]} and {LABELS[b]}"] + [fmt_p(done[k]["ps"][(a, b)]) for k in done]
                        for i, a in enumerate(ARMS) for b in ARMS[i + 1:]])
    for k, d in done.items():
        for a in ARMS[1:]:
            v[f"p_{k}_{KEYS[a]}"] = fmt_p(d["ps"][(LW, a)])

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
    ghard = load(gaps / "hard.jsonl")
    hrows = load(res / "hard.jsonl") + load(res / "hard-revised.jsonl") + [x for x in ghard if x["method"] in OUTSIDE and not ranks.unsupported(x)]
    harms = [a for a in ARMS if any(x["method"] == a for x in hrows)]
    share = lambda xs: sum(x["f1"] == 1 for x in xs) / len(xs) if xs else math.nan
    pc = lambda z: "n/a" if math.isnan(z) else f"{z:.0%}"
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
            if xs:
                lo, hi = stats.bootstrap([share(q) for q in by.values()], stat=stats.mean)
                vals[(g, LABELS[a])] = (100 * share(xs), 100 * lo, 100 * hi)
            cells.append(pc(share(xs)))
        body.append([g, num(len(of(LW, lambda x: group(x["trap"]) == g)))] + cells)
    body.append(["**all**", v["n_hard"]] + [f"**{share(of(a)):.0%}**" for a in harms])
    t["hard"] = table(["the trap is in", "questions"] + [LABELS[a] for a in harms], body)
    (gaps / "hard-by-group.svg").write_text(svg.dots(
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
            if not math.isnan(z):
                passes[a][0 if z == 1 else 2 if z == 0 else 1] += 1
            cells.append(pc(z))
        body.append([trap, str(len(of(LW, lambda x: x["trap"] == trap)))] + cells)
    t["traps"] = table(["trap", "questions"] + [LABELS[a] for a in harms], body)
    # The margin that matters is over the traps, which we chose: draw as many again, with their questions.
    asks = {a: {trap: [sum(x["f1"] == 1 for x in xs), len(xs)] for trap in traps
                for xs in [of(a, lambda x: x["trap"] == trap)]} for a in harms}
    pooled = lambda a, ts: sum(asks[a][q][0] for q in ts) / sum(asks[a][q][1] for q in ts)
    span = lambda f: stats.bootstrap(traps, stat=f)
    even_span = lambda a, b: span(lambda ts: stats.mean([asks[a][q][0] / asks[a][q][1] - asks[b][q][0] / asks[b][q][1] for q in ts]))
    v["gap_even"] = "{:+.0f} to {:+.0f}".format(*(100 * z for z in even_span(LW, "grep")))
    margin = {a: span(lambda ts: pooled(a, ts)) for a in harms}
    for a in harms:
        for b in harms:
            if a != b:
                lo, hi = span(lambda ts: pooled(a, ts) - pooled(b, ts))
                v[f"gap_{'lw' if a == LW else KEYS[a]}_{'lw' if b == LW else KEYS[b]}"] = f"{100 * lo:+.0f} to {100 * hi:+.0f}".replace("-", "\u2212")
    body = []
    for a in harms:
        k = "lw" if a == LW else KEYS[a]
        bad = [x for x in of(a) if x["f1"] < 1]
        quiet = [x for x in bad if not x["warned"]]
        v[f"hard_{k}"], v[f"hard_f1_{k}"] = f"{share(of(a)):.0%}", r(stats.mean([x["f1"] for x in of(a)]), 3)
        v[f"always_{k}"], v[f"some_{k}"], v[f"never_{k}"] = map(str, passes[a])
        v[f"wrong_{k}"], v[f"quiet_{k}"], v[f"quiet_share_{k}"] = num(len(bad)), num(len(quiet)), f"{len(quiet) / len(bad):.0%}"
        body.append([LABELS[a], f"{v[f'hard_{k}']} ({margin[a][0]:.0%} to {margin[a][1]:.0%})", v[f"hard_f1_{k}"], *map(str, passes[a]), num(len(bad)), num(len(quiet)),
                     num(stats.median([x["tokens"] for x in of(a)]))])
    v["hard_n_ot"] = num(len(of("obsidiantools")))
    t["hardsum"] = table(["method", "exactly right (95% interval over the traps)", "mean F1", "traps never failed", "traps failed sometimes", "traps always failed",
                          "wrong answers", "of them, with no sign of trouble", "median tokens"], body)

    equal = lambda a: stats.mean([z for trap in traps for z in [share(of(a, lambda x: x["trap"] == trap))] if not math.isnan(z)])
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
    fshare = lambda a, f: pc(share(of(a, lambda x: x["family"] == f)))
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
    short = res.parent / f"{res.name}-short"
    shard, sstd, smeta = load(short / "hard.jsonl"), load(short / "standard.jsonl"), json.loads((short / "meta.json").read_text())
    fhard, ffresh, fstd = (load(fix / f"{x}.jsonl") for x in ("hard", "fresh", "standard"))
    ffresh += [x for x in load(gaps / "fresh.jsonl")]
    said = lambda rs, m: [x for x in rs if x["method"] == m]
    std_old = lambda a: [{**x, "method": a} for x in arm(a)]
    can = lambda rs: [x for x in rs if not ranks.unsupported(x)]
    score_of = lambda rs: f"{share(can(rs)):.0%}" if rs else ""
    med = lambda rs: num(stats.median([x["tokens"] for x in rs]))
    body = []
    for label, first, fresh, std in [
            ("Lorewright (text), first build", of(LW), said(ffresh, "lorewright-text-before"), std_old(LW)),
            ("Lorewright (text), repaired", said(fhard, LW), said(ffresh, LW), said(fstd, LW)),
            ("Lorewright (names only), repaired", said(fhard, NAMES), said(ffresh, NAMES), said(fstd, NAMES)),
            ("Lorewright (names only), short forms added", shard, [], sstd),
            ("saved script, first version", of("saved-script"), said(ffresh, "saved-script"), std_old("saved-script")),
            ("saved script, links, fields and phrases fixed", of("saved-script-full"), said(ffresh, "saved-script-full"), said(srows, "saved-script-full")),
            ("one-off script, first version", of("one-off"), said(ffresh, "one-off"), std_old("one-off")),
            *((LABELS[a], of(a), said(ffresh, a), std_old(a)) for a in ("grep", "naive-grep", *OUTSIDE))]:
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

    # What it costs to have the method at all, and then to ask.
    gsaid = lambda rs, m: [x for x in rs if x["method"] == m]
    avg_cost = lambda rs: stats.mean([x["tokens"] for x in rs])
    full = arms.SCRIPTS["saved-script-full"].setup_text()
    plans = [("one-off script", 0, avg_cost(arm("one-off"))),
             ("saved script, first version", tok.count([arms.SavedScript.setup_text()])[0], avg_cost(arm("saved-script"))),
             ("saved script, links, fields and phrases fixed", tok.count([full])[0], avg_cost(gsaid(srows, "saved-script-full"))),
             ("Lorewright (text), first build", meta["skill_tokens"], avg_cost(arm(LW))),
             ("Lorewright (names only), repaired", fmeta["skill_tokens"], avg_cost(gsaid(fstd, NAMES))),
             ("Lorewright (names only), short forms added", smeta["skill_tokens"], avg_cost(sstd)),
             ("link-aware grep", 0, avg_cost(arm("grep"))),
             ("talon", gmeta["talon_guide_tokens"], avg_cost(arm("talon")))]
    counts = (1, 10, 100, 1000)
    best = {n: min(s0 + n * c for _, s0, c in plans) for n in counts}
    t["setup"] = table(["method", "set-up, once", "mean per question"] + [f"{num(n)} question{'s' * (n > 1)}" for n in counts],
                       [[name, num(s0), num(c)] + [f"**{num(s0 + n * c)}**" if s0 + n * c == best[n] else num(s0 + n * c) for n in counts]
                        for name, s0, c in plans])
    even = lambda a, b: num(math.ceil((plans[a][1] - plans[b][1]) / (plans[b][2] - plans[a][2]))) if plans[b][2] > plans[a][2] else "never"
    v["even_saved_one"], v["even_full_one"], v["even_text_one"], v["even_names_one"] = (even(i, 0) for i in (1, 2, 3, 4))
    v["mean_short"], v["even_short_one"] = num(plans[5][2]), even(5, 0)
    v["mean_one"], v["mean_saved"], v["mean_full"], v["mean_text"], v["mean_names"] = (num(plans[i][2]) for i in range(5))

    # Questions of several steps: separate calls, one script that makes the calls, or a script with no tool.
    body = []
    for f, where, sets in [(f, "standard", (gsaid(fstd, NAMES), gsaid(gstd, SCRIPT), sstd, arm("one-off"), arm("saved-script"), gsaid(srows, "saved-script-full")))
                           for f in ("ancestors", "path", "neighbourhood")] + \
                          [(f, "hard", (gsaid(fhard, NAMES), gsaid(ghard, SCRIPT), shard, of("one-off"), of("saved-script"), of("saved-script-full")))
                           for f in ("ancestors", "chain", "path", "neighbourhood", "common")]:
        cells = []
        for rs in sets:
            xs = [x for x in rs if x["family"] == f]
            cells.append(f"{num(stats.median([x['tokens'] for x in xs]))} ({share(xs):.0%})")
        body.append([f"`{f}`", where] + cells)
    t["steps"] = table(["family", "set", "Lorewright, a call at a time", "script calling Lorewright", "Lorewright, short forms added", "one-off script", "saved script, first version",
                        "saved script, links, fields and phrases fixed"], body)
    for f in ("ancestors", "chain", "path"):
        for rs, k in ((gsaid(fhard, NAMES), "calls"), (gsaid(ghard, SCRIPT), "script"), (of("one-off"), "one"), (shard, "short")):
            xs = [x for x in rs if x["family"] == f]
            v[f"steps_{f}_{k}"] = num(stats.median([x["tokens"] for x in xs]))

    # Time and memory of every method.
    speed = load(gaps / "speed.jsonl")
    names_ = {**LABELS, **REVISED}
    ssizes = sorted({x["size"] for x in speed})
    body = []
    for m in dict.fromkeys(x["method"] for x in speed):
        xs = [x for x in speed if x["method"] == m and x["family"] != "set-up"]
        at = lambda z, g=stats.median: g([x["secs"] for x in xs if x["size"] == z])
        first = [x["secs"] for x in speed if x["method"] == m and x["family"] == "set-up" and x["size"] == ssizes[-1]]
        body.append([names_[m] + (", repaired" if m in (LW, NAMES, SCRIPT) else "")] + [f"{at(z):.2f}" for z in ssizes] + [f"{at(ssizes[-1], max):.1f}",
                    f"{max(x['rss_kib'] for x in xs if x['size'] == ssizes[-1]) / 1024:,.0f} MB", f"{stats.mean(first):.0f} s" if first else ""])
        v["sec_" + m.replace("-", "_")] = f"{at(ssizes[-1]):.2f}"
    t["speed"] = table(["method"] + [f"{num(z)} notes" for z in ssizes] + [f"slowest question at {num(ssizes[-1])}", "peak memory", "set-up"], body)

    # Public vaults of real notes.
    pub = json.loads((gaps / "public-vaults.json").read_text())
    who = list(next(iter(pub.values()))["what links here"]["methods"])
    pct = lambda n, d: "100%" if n == d else "0%" if not n else f"{min(max(100 * n / d, 0.1), 99.9):.1f}%"
    body = []
    for n, d in pub.items():
        w = d["what links here"]
        body.append([n, num(d["counts"]["notes"]), num(w["asked"]), num(w["pairs"])] + [pct(w["methods"][m]["right"], w["asked"]) for m in who])
    t["public"] = table(["vault", "notes", "asked about", "linked pairs"] + [names_[m] for m in who], body)
    seen = list(dict.fromkeys(k for d in pub.values() for k in d["notes"]))
    order = sorted(seen, key=lambda k: -sum(d["notes"].get(k, 0) > 0 for d in pub.values()))
    t["pubtraps"] = table(["trap", "vaults with it"] + list(pub),
                          [[k, str(sum(d["notes"].get(k, 0) > 0 for d in pub.values()))] +
                           [f"{100 * d['notes'][k] / d['counts']['notes']:.1f}%" if d["notes"].get(k) else "" for d in pub.values()] for k in order])
    v["n_public"], v["n_pubtraps"] = {5: "five", 6: "six", 7: "seven"}[len(pub)], str(len(seen))

    for x in ("text", "names", "script"):
        v[f"mem_{x}"] = f"{max(z['rss_kib'] for z in speed if z['method'] == 'lorewright-' + x and z['size'] == ssizes[-1]) / 1024:,.0f}"
    slow = lambda m: f"{max(z['secs'] for z in speed if z['method'] == m and z['size'] == ssizes[-1]):.0f}"
    v["slow_grep"], v["slow_talon"] = slow("grep"), slow("talon")
    v["index_talon"] = f"{stats.mean([z['secs'] for z in speed if z['family'] == 'set-up' and z['size'] == ssizes[-1]]) / 60:.0f}"

    # How far the limit on commands decides link-aware grep's routes.
    bud = load(res.parent / "2026-12-22" / "budget.jsonl")
    lims = sorted({x["budget"] for x in bud})
    t["budget"] = table(["notes"] + [f"{num(b)} commands" for b in lims], [[num(z)] + [
        f"{sum(x['f1'] == 1 for x in q)} of {len(q)}" for b in lims for q in [[x for x in bud if x["size"] == z and x["budget"] == b]]]
        for z in sorted({x["size"] for x in bud})])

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
    for a in KEYS:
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
    gaps = res.parent / f"{res.name}-gaps"
    for name in re.findall(r"\]\(([\w-]+\.svg)\)", text):
        shutil.copy(gaps / name if (gaps / name).exists() else res / name, site / name)
    print(site / "index.md")


if __name__ == "__main__":
    main()
