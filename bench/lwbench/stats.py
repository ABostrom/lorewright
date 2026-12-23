"""Small, dependency-free statistics: medians, percentile bootstrap CIs and the Wilcoxon
signed-rank test (exact for up to 50 pairs that differ, else a normal approximation with tie and
continuity corrections)."""
from __future__ import annotations

import math
import random


def median(xs):
    s = sorted(xs)
    n = len(s)
    if not n:
        return float("nan")
    return s[n // 2] if n % 2 else (s[n // 2 - 1] + s[n // 2]) / 2


def mean(xs):
    return sum(xs) / len(xs) if xs else float("nan")


def geomean(xs):
    return math.exp(mean([math.log(x) for x in xs])) if xs else float("nan")


def bootstrap(xs, stat=median, n=2000, alpha=0.05, seed=0):
    """Percentile bootstrap CI of `stat` over `xs`: (low, high)."""
    if not xs:
        return float("nan"), float("nan")
    rng = random.Random(seed)
    k = len(xs)
    vals = sorted(stat([xs[rng.randrange(k)] for _ in range(k)]) for _ in range(n))
    return vals[int(n * alpha / 2)], vals[min(n - 1, int(n * (1 - alpha / 2)))]


def _phi(z):
    return 0.5 * (1 + math.erf(z / math.sqrt(2)))


def wilcoxon(a, b):
    """Two-sided Wilcoxon signed-rank test on pairs (a_i, b_i). Returns (W+, z, p, n used).
    Zero differences are dropped."""
    d = [x - y for x, y in zip(a, b) if x != y]
    n = len(d)
    if n == 0:
        return 0.0, 0.0, 1.0, 0
    order = sorted(range(n), key=lambda i: abs(d[i]))
    ranks = [0.0] * n
    ties = 0.0
    i = 0
    while i < n:
        j = i
        while j + 1 < n and abs(d[order[j + 1]]) == abs(d[order[i]]):
            j += 1
        r = (i + j) / 2 + 1
        for k in range(i, j + 1):
            ranks[order[k]] = r
        t = j - i + 1
        ties += t ** 3 - t
        i = j + 1
    w = sum(r for r, x in zip(ranks, d) if x > 0)
    mu = n * (n + 1) / 4
    var = n * (n + 1) * (2 * n + 1) / 24 - ties / 48
    if var <= 0:
        return w, 0.0, 1.0, n
    z = (w - mu - math.copysign(0.5, w - mu)) / math.sqrt(var) if w != mu else 0.0
    if n <= 50:
        # Every way of signing the ranks, by the doubled sum of the positive ones (ties make halves).
        ways = {0: 1}
        for r in (round(2 * r) for r in ranks):
            more = dict(ways)
            for total, c in ways.items():
                more[total + r] = more.get(total + r, 0) + c
            ways = more
        far = abs(2 * w - 2 * mu)
        return w, z, min(1.0, sum(c for total, c in ways.items() if abs(total - 2 * mu) >= far - 1e-9) / 2 ** n), n
    return w, z, min(1.0, 2 * (1 - _phi(abs(z)))), n


def slope(xs, ys):
    """Least-squares slope of log(y) on log(x): the scaling exponent (1 = linear)."""
    lx, ly = [math.log(x) for x in xs], [math.log(y) for y in ys]
    mx, my = mean(lx), mean(ly)
    den = sum((x - mx) ** 2 for x in lx)
    return sum((x - mx) * (y - my) for x, y in zip(lx, ly)) / den if den else float("nan")
