"""Comparing methods over many problems, as classifiers are compared over many datasets.

A problem is one vault and one task family. Each method gets a score per problem (mean F1, or
median tokens read); methods are ranked within each problem, ties sharing the mean rank, and the
average ranks are compared with the Friedman test and the Nemenyi post-hoc test (Demsar, 2006).
"""
from __future__ import annotations

import math
import statistics
from collections import defaultdict

# q_alpha for the Nemenyi test at alpha = 0.05: the Studentised range statistic divided by sqrt(2).
Q05 = {2: 1.960, 3: 2.343, 4: 2.569, 5: 2.728, 6: 2.850, 7: 2.949, 8: 3.031}


def problems(rows, arms, metric):
    """{(profile, size, seed, family): {arm: score}} with score = mean F1 or median tokens.
    A problem is left out when any method has no command for its family (as a classifier that
    cannot take a dataset's kind of data is left off that dataset); coverage is reported apart."""
    cell = defaultdict(lambda: defaultdict(list))
    for r in rows:
        cell[(r["profile"], r["size"], r["seed"], r["family"])][r["arm"]].append(r)
    agg = statistics.mean if metric == "f1" else statistics.median
    return {k: {a: agg([x[metric] for x in c[a]]) for a in arms}
            for k, c in cell.items() if all(c[a] for a in arms)
            and not any(unsupported(x) for a in arms for x in c[a])}


def unsupported(row) -> bool:
    return (row.get("failed") or "").startswith("NotImplementedError")


def rank(values, higher_better):
    """Ranks from 1 (best); tied values share the mean of the ranks they span."""
    order = sorted(range(len(values)), key=lambda i: -values[i] if higher_better else values[i])
    out = [0.0] * len(values)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and values[order[j + 1]] == values[order[i]]:
            j += 1
        for k in range(i, j + 1):
            out[order[k]] = (i + j) / 2 + 1
        i = j + 1
    return out


def friedman(table, arms, higher_better):
    """table: list of {arm: score}. Returns average ranks, Friedman chi2, Iman-Davenport F, CD, n."""
    rs = [rank([row[a] for a in arms], higher_better) for row in table]
    n, k = len(rs), len(arms)
    avg = {a: statistics.mean(r[i] for r in rs) for i, a in enumerate(arms)}
    chi2 = 12 * n / (k * (k + 1)) * (sum(v * v for v in avg.values()) - k * (k + 1) ** 2 / 4)
    denom = n * (k - 1) - chi2
    ff = (n - 1) * chi2 / denom if denom > 0 else math.inf
    cd = Q05[k] * math.sqrt(k * (k + 1) / (6 * n))
    return avg, chi2, ff, cd, n


def cliques(avg, cd):
    """Maximal runs of methods (sorted by rank) whose average ranks differ by less than cd."""
    s = sorted(avg, key=avg.get)
    out = []
    for i in range(len(s)):
        j = i
        while j + 1 < len(s) and avg[s[j + 1]] - avg[s[i]] < cd:
            j += 1
        if j > i and not any(a <= i and j <= b for a, b in out):
            out.append((i, j))
    return s, out


def win_draw_loss(table, a, b, higher_better):
    w = d = l = 0
    for row in table:
        if row[a] == row[b]:
            d += 1
        elif (row[a] > row[b]) == higher_better:
            w += 1
        else:
            l += 1
    return w, d, l
