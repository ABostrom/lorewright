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


def _legend(series, x, y):
    out = []
    for i, s in enumerate(series):
        out.append(f"<circle cx='{x + 5}' cy='{y - 4}' r='5' fill='{SERIES[i]}'/>")
        out.append(f"<text x='{x + 14}' y='{y}' font-size='12' fill='{TEXT}'>{escape(s)}</text>")
        x += 24 + 7 * len(s)
    return out


def dots(title, subtitle, rows, series, values, xlabel, log=True, lo=None, hi=None, width=760):
    """rows: category names top to bottom. values[(row, series)] = (value, low, high) or None."""
    row_h, top, left, right = 30, 84, 150, 24
    h = top + row_h * len(rows) + 46
    vals = [v for v in values.values() if v]
    lo = lo if lo is not None else min(min(v[0], v[1]) for v in vals)
    hi = hi if hi is not None else max(max(v[0], v[2]) for v in vals)
    ax = Axis(lo, hi, left, width - right, log)
    out = _head(width, h, title, subtitle) + _legend(series, left, 70)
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
            y = yc + (j - (n - 1) / 2) * 7
            if v[1] != v[2]:
                out.append(f"<line x1='{ax(v[1]):.1f}' x2='{ax(v[2]):.1f}' y1='{y:.1f}' y2='{y:.1f}' stroke='{SERIES[j]}' stroke-width='2' stroke-linecap='round' opacity='0.55'/>")
            out.append(f"<circle cx='{ax(v[0]):.1f}' cy='{y:.1f}' r='4.5' fill='{SERIES[j]}' stroke='{SURFACE}' stroke-width='2'><title>{escape(r)}, {escape(s)}: {v[0]:.4g} ({v[1]:.4g} to {v[2]:.4g})</title></circle>")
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
