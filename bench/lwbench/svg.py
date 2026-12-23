"""Plain SVG charts, no plotting library: a dot plot (one row per category, one dot per series,
optional whiskers) and a line chart, either on log or linear axes. Colours are the first slots of
a colour-blind-checked categorical palette, always in the same order; every series is named in a
legend and labels stay in text colours."""
from __future__ import annotations

import math
from html import escape

SERIES = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2"]
TEXT, MUTED, GRID, SURFACE = "#191919", "#666666", "#e6e6e6", "#ffffff"
FONT = "font-family='-apple-system, Segoe UI, Helvetica, Arial, sans-serif'"


def _ticks(lo, hi, log):
    if log:
        a, b = math.floor(math.log10(lo)), math.ceil(math.log10(hi))
        out = []
        for e in range(a, b + 1):
            for m in (1, 2, 5):
                v = m * 10 ** e
                if lo <= v <= hi:
                    out.append(v)
        return out
    base = 10 ** math.floor(math.log10(((hi - lo) or 1) / 5))
    step = next(base * m for m in (1, 2, 5, 10) if (hi - lo) / (base * m) <= 8)
    v = math.ceil(lo / step) * step
    out = []
    while v <= hi + 1e-9:
        out.append(round(v, 10))
        v += step
    return out


def _fmt(v):
    if v >= 1000:
        return f"{v / 1000:g}k" if v < 1e6 else f"{v / 1e6:g}M"
    return f"{v:g}"


class Axis:
    def __init__(self, lo, hi, a, b, log):
        if log:  # widen to the nearest 1, 2 or 5 times a power of ten
            steps = [m * 10 ** e for e in range(-6, 13) for m in (1, 2, 5)]
            lo = max(s for s in steps if s <= lo)
            hi = min(s for s in steps if s >= hi)
        self.lo, self.hi, self.a, self.b, self.log = lo, hi, a, b, log

    def __call__(self, v):
        if self.log:
            v = max(v, self.lo)
            f = (math.log10(v) - math.log10(self.lo)) / (math.log10(self.hi) - math.log10(self.lo))
        else:
            f = (v - self.lo) / ((self.hi - self.lo) or 1)
        return self.a + f * (self.b - self.a)


def _head(w, h, title, subtitle):
    return [f"<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' {FONT}>",
            f"<rect width='{w}' height='{h}' fill='{SURFACE}'/>",
            f"<text x='16' y='26' font-size='16' font-weight='600' fill='{TEXT}'>{escape(title)}</text>",
            f"<text x='16' y='46' font-size='12' fill='{MUTED}'>{escape(subtitle)}</text>"]


def _legend(series, x, y, width=None, colours=SERIES):
    """One row of names, or as many as `width` needs."""
    out, x0 = [], x
    for i, s in enumerate(series):
        if width and x > x0 and x + 14 + 7 * len(s) > width:
            x, y = x0, y + 20
        out.append(f"<circle cx='{x + 5}' cy='{y - 4}' r='5' fill='{colours[i]}'/>")
        out.append(f"<text x='{x + 14}' y='{y}' font-size='12' fill='{TEXT}'>{escape(s)}</text>")
        x += 24 + 7 * len(s)
    return out


def dots(title, subtitle, rows, series, values, xlabel, log=True, lo=None, hi=None, width=760, colours=SERIES):
    """rows: category names top to bottom. values[(row, series)] = (value, low, high) or None.
    Pass `colours` to keep a series the colour it has in another chart that shows more of them."""
    left, right = max(150, 7 * max(map(len, rows)) + 24), 24
    row_h, top = max(30, 9 * len(series) + 8), 84 + 20 * (sum(24 + 7 * len(s) for s in series) // (width - left - 8))
    h = top + row_h * len(rows) + 46
    vals = [v for v in values.values() if v]
    lo = lo if lo is not None else min(min(v[0], v[1]) for v in vals)
    hi = hi if hi is not None else max(max(v[0], v[2]) for v in vals)
    ax = Axis(lo, hi, left, width - right, log)
    out = _head(width, h, title, subtitle) + _legend(series, left, 70, width - 8, colours)
    y0, y1 = top, top + row_h * len(rows)
    for t in _ticks(ax.lo, ax.hi, log):
        x = ax(t)
        out.append(f"<line x1='{x:.1f}' x2='{x:.1f}' y1='{y0}' y2='{y1}' stroke='{GRID}'/>")
        out.append(f"<text x='{x:.1f}' y='{y1 + 16}' font-size='11' fill='{MUTED}' text-anchor='middle'>{_fmt(t)}</text>")
    out.append(f"<text x='{(left + width - right) / 2}' y='{y1 + 36}' font-size='12' fill='{MUTED}' text-anchor='middle'>{escape(xlabel)}</text>")
    n = len(series)
    for i, r in enumerate(rows):
        yc = top + row_h * i + row_h / 2
        out.append(f"<text x='{left - 10}' y='{yc + 4}' font-size='12' fill='{TEXT}' text-anchor='end'>{escape(r)}</text>")
        for j, s in enumerate(series):
            v = values.get((r, s))
            if not v:
                continue
            y = yc + (j - (n - 1) / 2) * 8
            if v[1] != v[2]:
                out.append(f"<line x1='{ax(v[1]):.1f}' x2='{ax(v[2]):.1f}' y1='{y:.1f}' y2='{y:.1f}' stroke='{colours[j]}' stroke-width='2' stroke-linecap='round' opacity='0.55'/>")
            out.append(f"<circle cx='{ax(v[0]):.1f}' cy='{y:.1f}' r='4.5' fill='{colours[j]}' stroke='{SURFACE}' stroke-width='2'><title>{escape(r)}, {escape(s)}: {v[0]:.4g} ({v[1]:.4g} to {v[2]:.4g})</title></circle>")
    out.append("</svg>")
    return "\n".join(out)


def lines(title, subtitle, series, points, xlabel, ylabel, logx=True, logy=True, width=760, height=420):
    """points[series] = [(x, y), ...]. Each line is named at its right end and in the legend."""
    top, left, right, bottom = 84, 70, 150, 56
    xs = [p[0] for ps in points.values() for p in ps]
    ys = [p[1] for ps in points.values() for p in ps]
    ax = Axis(min(xs), max(xs), left, width - right, logx)
    ay = Axis(min(ys), max(ys), height - bottom, top, logy)
    out = _head(width, height, title, subtitle) + _legend(series, left, 70)
    for t in _ticks(ay.lo, ay.hi, logy):
        y = ay(t)
        out.append(f"<line x1='{left}' x2='{width - right}' y1='{y:.1f}' y2='{y:.1f}' stroke='{GRID}'/>")
        out.append(f"<text x='{left - 8}' y='{y + 4:.1f}' font-size='11' fill='{MUTED}' text-anchor='end'>{_fmt(t)}</text>")
    for t in _ticks(ax.lo, ax.hi, logx):
        x = ax(t)
        out.append(f"<text x='{x:.1f}' y='{height - bottom + 16}' font-size='11' fill='{MUTED}' text-anchor='middle'>{_fmt(t)}</text>")
    out.append(f"<text x='{(left + width - right) / 2}' y='{height - 16}' font-size='12' fill='{MUTED}' text-anchor='middle'>{escape(xlabel)}</text>")
    out.append(f"<text x='16' y='{(top + height - bottom) / 2}' font-size='12' fill='{MUTED}' transform='rotate(-90 16 {(top + height - bottom) / 2})' text-anchor='middle'>{escape(ylabel)}</text>")
    ends = []
    for j, s in enumerate(series):
        ps = sorted(points.get(s, []))
        if not ps:
            continue
        d = " ".join(f"{'M' if k == 0 else 'L'}{ax(x):.1f},{ay(y):.1f}" for k, (x, y) in enumerate(ps))
        out.append(f"<path d='{d}' fill='none' stroke='{SERIES[j]}' stroke-width='2'/>")
        for x, y in ps:
            out.append(f"<circle cx='{ax(x):.1f}' cy='{ay(y):.1f}' r='4' fill='{SERIES[j]}' stroke='{SURFACE}' stroke-width='2'><title>{escape(s)}: {_fmt(x)}, {y:.4g}</title></circle>")
        ends.append([ay(ps[-1][1]), s, j])
    ends.sort()
    for k in range(1, len(ends)):  # keep end labels from overlapping
        ends[k][0] = max(ends[k][0], ends[k - 1][0] + 14)
    for y, s, j in ends:
        out.append(f"<text x='{width - right + 10}' y='{y + 4:.1f}' font-size='12' fill='{TEXT}'>{escape(s)}</text>")
    out.append("</svg>")
    return "\n".join(out)


def cd_diagram(title, subtitle, avg, cliques_, cd, labels, width=760):
    """A critical difference diagram: methods on an axis of average rank (1 at the left is best),
    thick bars joining methods that are not significantly different. `cd` draws the Nemenyi test's critical
    difference; None leaves it out, for bars that come from tests of each pair."""
    k = len(avg)
    s, cl = cliques_
    h = 194 + 28 * ((k + 1) // 2 - 1)
    left, right, top = 230, width - 230, 110
    x = lambda r: left + (r - 1) / (k - 1) * (right - left)
    out = _head(width, h, title, subtitle)
    out.append(f"<line x1='{x(1)}' y1='{top}' x2='{x(k)}' y2='{top}' stroke='{TEXT}'/>")
    for r in range(1, k + 1):
        out.append(f"<line x1='{x(r)}' y1='{top}' x2='{x(r)}' y2='{top - 6}' stroke='{TEXT}'/>")
        out.append(f"<text x='{x(r)}' y='{top - 10}' font-size='12' text-anchor='middle' fill='{TEXT}'>{r}</text>")
    if cd is not None:
        cdx = (x(2) - x(1)) * cd
        out.append(f"<line x1='{x(1)}' y1='76' x2='{x(1) + cdx:.1f}' y2='76' stroke='{TEXT}' stroke-width='2'/>")
        out.append(f"<text x='{x(1) + cdx + 6:.1f}' y='80' font-size='12' fill='{MUTED}'>CD = {cd:.3f}</text>")
    half = (k + 1) // 2
    for i, a in enumerate(s):
        ax = x(avg[a])
        label = escape(f"{labels.get(a, a)} ({avg[a]:.2f})")
        if i < half:
            y = top + 60 + i * 28
            out.append(f"<polyline points='{ax:.1f},{top} {ax:.1f},{y} {left - 10},{y}' fill='none' stroke='{TEXT}'/>")
            out.append(f"<text x='{left - 14}' y='{y + 4}' font-size='13' text-anchor='end' fill='{TEXT}'>{label}</text>")
        else:
            y = top + 60 + (k - 1 - i) * 28
            out.append(f"<polyline points='{ax:.1f},{top} {ax:.1f},{y} {right + 10},{y}' fill='none' stroke='{TEXT}'/>")
            out.append(f"<text x='{right + 14}' y='{y + 4}' font-size='13' fill='{TEXT}'>{label}</text>")
    for c, (i, j) in enumerate(cl):
        y = top + 18 + c * 10
        out.append(f"<line x1='{x(avg[s[i]]) - 4:.1f}' y1='{y}' x2='{x(avg[s[j]]) + 4:.1f}' y2='{y}' stroke='{TEXT}' stroke-width='4'/>")
    out.append("</svg>")
    return "\n".join(out)


def scatter(title, subtitle, groups, points, xlabel, ylabel, log=False, lo=None, hi=None, size=520):
    """A pairwise scatter plot: points[group] = [(x, y), ...], same scale on both axes, with the
    diagonal x = y drawn. Points above the diagonal are problems where the y method scored higher."""
    top, left, pad = 84, 70, 24
    w = left + size + 170
    h = top + size + 56
    vals = [v for ps in points.values() for p in ps for v in p]
    lo = lo if lo is not None else min(vals)
    hi = hi if hi is not None else max(vals)
    ax = Axis(lo, hi, left, left + size, log)
    ay = Axis(lo, hi, top + size, top, log)
    out = _head(w, h, title, subtitle) + _legend(groups, left, 70)
    for t in _ticks(ax.lo, ax.hi, log):
        out.append(f"<line x1='{left}' x2='{left + size}' y1='{ay(t):.1f}' y2='{ay(t):.1f}' stroke='{GRID}'/>")
        out.append(f"<line x1='{ax(t):.1f}' x2='{ax(t):.1f}' y1='{top}' y2='{top + size}' stroke='{GRID}'/>")
        out.append(f"<text x='{left - 8}' y='{ay(t) + 4:.1f}' font-size='11' fill='{MUTED}' text-anchor='end'>{_fmt(t)}</text>")
        out.append(f"<text x='{ax(t):.1f}' y='{top + size + 16}' font-size='11' fill='{MUTED}' text-anchor='middle'>{_fmt(t)}</text>")
    out.append(f"<line x1='{ax(ax.lo):.1f}' y1='{ay(ay.lo):.1f}' x2='{ax(ax.hi):.1f}' y2='{ay(ay.hi):.1f}' stroke='{MUTED}' stroke-dasharray='4 4'/>")
    out.append(f"<text x='{(left + left + size) / 2}' y='{h - 16}' font-size='12' fill='{MUTED}' text-anchor='middle'>{escape(xlabel)}</text>")
    my = top + size / 2
    out.append(f"<text x='16' y='{my}' font-size='12' fill='{MUTED}' transform='rotate(-90 16 {my})' text-anchor='middle'>{escape(ylabel)}</text>")
    for j, g in enumerate(groups):
        for x, y in points.get(g, []):
            out.append(f"<circle cx='{ax(x):.1f}' cy='{ay(y):.1f}' r='4' fill='{SERIES[j]}' fill-opacity='0.75' stroke='{SURFACE}' stroke-width='1'><title>{escape(g)}: {x:.4g}, {y:.4g}</title></circle>")
    out.append("</svg>")
    return "\n".join(out)
