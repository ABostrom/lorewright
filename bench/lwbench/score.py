"""Scoring: how right an answer is, and what it cost to read.

Names are compared case-insensitively (note names are unique that way, and links resolve in any
case). A set answer scores precision, recall and F1 against the truth; a number (a path length)
scores 1 when equal, else 0. A failed or empty run of a non-empty truth scores 0.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path


def _norm(x):
    if isinstance(x, (set, frozenset, list, tuple)):
        return frozenset(str(v).lower() for v in x)
    return x


def prf(answer, truth) -> tuple[float, float, float]:
    """(precision, recall, f1). Both empty is a perfect score; no answer at all (None) scores 0."""
    if answer is None:
        return 0.0, 0.0, 0.0
    a, t = _norm(answer), _norm(truth)
    if isinstance(t, frozenset):
        if not isinstance(a, frozenset):
            a = frozenset()
        if not a and not t:
            return 1.0, 1.0, 1.0
        hit = len(a & t)
        p = hit / len(a) if a else 0.0
        r = hit / len(t) if t else 0.0
        return p, r, (2 * p * r / (p + r) if p + r else 0.0)
    ok = 1.0 if a == t else 0.0
    return ok, ok, ok


# --- tokens ----------------------------------------------------------------------------------

class Tokens:
    """Counts tokens with the o200k_base encoding when one can be had: Python's tiktoken (needs
    its encoding file, cached or downloadable), else Node's gpt-tokenizer (`npm i` in bench/).
    Otherwise characters / 4, the usual rule of thumb. `name` says which was used."""

    def __init__(self, prefer: str | None = None):
        self.name, self._enc, self._node = "chars/4", None, None
        prefer = prefer or os.environ.get("LWBENCH_TOKENIZER", "auto")
        if prefer in ("auto", "tiktoken"):
            try:
                import tiktoken  # type: ignore
                self._enc = tiktoken.get_encoding("o200k_base")
                self.name = "o200k_base (tiktoken)"
                return
            except Exception:
                pass
        if prefer in ("auto", "node"):
            here = Path(__file__).resolve().parents[1]
            if shutil.which("node") and (here / "node_modules" / "gpt-tokenizer").exists():
                self._node = here
                self.name = "o200k_base (gpt-tokenizer)"

    def count(self, texts: list[str]) -> list[int]:
        if self._enc is not None:
            return [len(self._enc.encode(t, disallowed_special=())) for t in texts]
        if self._node is not None:
            js = ("const {encode}=require('gpt-tokenizer/encoding/o200k_base');"
                  "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{"
                  "process.stdout.write(JSON.stringify(JSON.parse(s).map(t=>encode(t).length)))})")
            p = subprocess.run(["node", "-e", js], cwd=self._node, input=json.dumps(texts),
                               capture_output=True, text=True, check=True)
            return json.loads(p.stdout)
        return [(len(t) + 3) // 4 for t in texts]
