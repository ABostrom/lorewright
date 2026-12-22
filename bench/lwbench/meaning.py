"""Search by meaning: public question sets, written by other people, turned into vaults, and the
ways of finding a note compared on them. The archive's own questions all have one exact answer;
these are the other kind, where a person asks in their own words and the note may use none of them.

    python3 -m lwbench meaning build --cache <dir> --out <vaults>      fetch the sets, write vaults
    python3 -m lwbench meaning run --vaults <vaults> --out <results>   run every method
    python3 -m lwbench meaning report <results>                        MEANING.md and charts

Datasets (all from Hugging Face; licences in each set's card):
  SciFact, NFCorpus, ArguAna, SciDocs, FiQA   BEIR test sets (Thakur et al., 2021): a question
        and the documents judged relevant to it. No links between documents.
  HotpotQA   bridge questions from the distractor dev set (Yang et al., 2018): each needs two
        Wikipedia paragraphs, and the first names the second. Paragraph titles in another
        paragraph's text are written as links, as Wikipedia links them, so the vault has a graph.

Every vault holds all the documents judged relevant to the questions asked, made up to 2,500
notes with others drawn at random. Questions are split into 8 resamples of 25; a problem is one
dataset resample, as in the archive. Nothing was tuned on these questions.

Methods return their best ten notes, best first. Scores: the right note first (hit@1), in the
first ten (hit@10), reciprocal rank (MRR@10) and nDCG@10, the usual score for these sets; for
HotpotQA, both paragraphs in the first ten. Cost is what a method's commands print, in tokens,
and the time each search takes.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import random
import re
import shutil
import statistics
import subprocess
import time
import urllib.request
from collections import defaultdict
from pathlib import Path

from . import arms as A
from . import ranks, stats, svg
from .score import Tokens

HF = "https://huggingface.co/datasets"
BEIR = {"SciFact": "scifact", "NFCorpus": "nfcorpus", "ArguAna": "arguana", "SciDocs": "scidocs",
        "FiQA": "fiqa"}
DATASETS = list(BEIR) + ["HotpotQA"]
CAP = 2500
RESAMPLES, PER = 8, 25
SEED = 2026
TOP = 10


# ---------------------------------------------------------------- fetching and building

def _get(url: str, to: Path):
    if to.exists() and to.stat().st_size > 1000:
        return
    to.parent.mkdir(parents=True, exist_ok=True)
    for attempt in range(6):
        try:
            with urllib.request.urlopen(url, timeout=120) as r:
                data = r.read()
            if data[:4] == b"PAR1" or to.suffix != ".parquet":
                to.write_bytes(data)
                return
        except Exception:
            pass
        time.sleep(20 * (attempt + 1))
    raise SystemExit(f"could not fetch {url}")


def fetch(cache: Path):
    for name, d in BEIR.items():
        _get(f"{HF}/BeIR/{d}/resolve/main/corpus/corpus-00000-of-00001.parquet", cache / d / "corpus.parquet")
        _get(f"{HF}/BeIR/{d}/resolve/main/queries/queries-00000-of-00001.parquet", cache / d / "queries.parquet")
        _get(f"{HF}/BeIR/{d}-qrels/resolve/main/test.tsv", cache / d / "test.tsv")
    _get(f"{HF}/hotpotqa/hotpot_qa/resolve/main/distractor/validation-00000-of-00001.parquet",
         cache / "hotpot" / "validation.parquet")


BAD = re.compile(r'[\\/:*?"<>|#^\[\]\n\r\t]')


def note_name(title: str, did: str, used: set) -> str:
    t = BAD.sub(" ", title or "").strip()
    t = re.sub(r"\s+", " ", t)[:90].strip(" .")
    name = t if t else f"Document {did}"
    if name.lower() in used:
        name = f"{t[:70]} ({did})" if t else f"Document {did}"
    used.add(name.lower())
    return name


def write_vault(out: Path, notes: dict[str, str]):
    if out.exists():
        shutil.rmtree(out)
    (out / "docs").mkdir(parents=True)
    for name, text in notes.items():
        (out / "docs" / f"{name}.md").write_text(text.strip() + "\n", encoding="utf-8")


def build_beir(name: str, cache: Path, out: Path) -> dict:
    import pandas as pd
    d = cache / BEIR[name]
    corpus = pd.read_parquet(d / "corpus.parquet")
    queries = pd.read_parquet(d / "queries.parquet")
    qrels = pd.read_csv(d / "test.tsv", sep="\t", dtype=str)
    qrels = qrels[qrels["score"].astype(int) > 0]
    qtext = dict(zip(queries["_id"].astype(str), queries["text"]))
    ids = set(corpus["_id"].astype(str))
    rel = defaultdict(dict)
    for q, c, s in zip(qrels["query-id"], qrels["corpus-id"], qrels["score"]):
        if c in ids and q in qtext:
            rel[q][c] = int(s)
    rng = random.Random(f"{SEED}-{name}")
    qids = sorted(rel)
    rng.shuffle(qids)
    qids = qids[:RESAMPLES * PER]
    keep = {c for q in qids for c in rel[q]}
    rest = sorted(ids - keep)
    rng.shuffle(rest)
    keep |= set(rest[:max(0, CAP - len(keep))])
    used, names, notes = set(), {}, {}
    for did, title, text in zip(corpus["_id"].astype(str), corpus["title"], corpus["text"]):
        if did in keep:
            n = note_name(title if name != "FiQA" else "", did, used)
            names[did] = n
            notes[n] = text
    write_vault(out, notes)
    qs = [{"dataset": name, "resample": i // PER, "id": q, "question": qtext[q],
           "relevant": {names[c]: g for c, g in rel[q].items()}} for i, q in enumerate(qids)]
    return {"dataset": name, "notes": len(notes), "questions": qs}


def strip_paren(t: str) -> str:
    return re.sub(r"\s*\([^)]*\)\s*$", "", t).strip()


def build_hotpot(cache: Path, out: Path) -> dict:
    """Bridge questions; the vault holds every paragraph of the questions drawn until it reaches
    2,500 notes, and the questions asked are drawn from those."""
    import pandas as pd
    h = pd.read_parquet(cache / "hotpot" / "validation.parquet")
    h = h[h["type"] == "bridge"]
    rng = random.Random(f"{SEED}-HotpotQA")
    order = list(range(len(h)))
    rng.shuffle(order)
    paras: dict[str, str] = {}
    chosen = []
    for i in order:
        r = h.iloc[i]
        titles = list(r["context"]["title"])
        sents = list(r["context"]["sentences"])
        gold = list(dict.fromkeys(r["supporting_facts"]["title"]))
        if len(gold) != 2 or not all(g in titles for g in gold):
            continue
        new = [t for t in titles if t not in paras]
        if len(paras) + len(new) > CAP:
            break
        for t, s in zip(titles, sents):
            paras.setdefault(t, "".join(s))
        chosen.append((r["id"], r["question"], gold))
    used, names = set(), {}
    for t in paras:
        names[t] = note_name(t, str(len(used)), used)
    # links: a title (without its "(film)"-style tail) named in another paragraph links there,
    # first mention only, whole words, case as written; a tail shared by two titles is ambiguous
    # unless one title is the bare name.
    by_base = defaultdict(list)
    for t in paras:
        b = strip_paren(t)
        if len(b) >= 4:
            by_base[b].append(t)
    target = {}
    for b, ts in by_base.items():
        if len(ts) == 1:
            target[b] = ts[0]
        elif b in ts:
            target[b] = b
    pat = re.compile(r"\b(" + "|".join(re.escape(b) for b in sorted(target, key=len, reverse=True)) + r")\b")
    notes, links = {}, 0
    for t, text in paras.items():
        seen = set()

        def sub(m):
            nonlocal links
            b = m.group(1)
            dest = target[b]
            if dest == t or dest in seen:
                return b
            seen.add(dest)
            links += 1
            n = names[dest]
            return f"[[{n}]]" if n == b else f"[[{n}|{b}]]"
        notes[names[t]] = pat.sub(sub, text)
    write_vault(out, notes)
    rng.shuffle(chosen)
    chosen = chosen[:RESAMPLES * PER]
    linked = [qid for qid, _, g in chosen
              if f"[[{names[g[1]]}" in notes[names[g[0]]] or f"[[{names[g[0]]}" in notes[names[g[1]]]]
    qs = [{"dataset": "HotpotQA", "resample": i // PER, "id": qid, "question": q, "pair_linked": qid in linked,
           "relevant": {names[g]: 1 for g in gold}} for i, (qid, q, gold) in enumerate(chosen)]
    return {"dataset": "HotpotQA", "notes": len(notes), "links": links,
            "pairs_linked": len(linked), "linked_ids": linked, "questions": qs}


def build(cache: Path, out: Path):
    fetch(cache)
    meta = []
    for name in DATASETS:
        v = out / name
        info = build_hotpot(cache, v) if name == "HotpotQA" else build_beir(name, cache, v)
        with open(v / "questions.jsonl", "w") as f:
            for q in info.pop("questions"):
                f.write(json.dumps(q) + "\n")
        meta.append(info)
        print(json.dumps(info))
    (out / "datasets.json").write_text(json.dumps(meta, indent=1))


# ---------------------------------------------------------------- methods

STOP = set("""a about above after again against all am an and any are as at be because been before
being below between both but by can could did do does doing down during each few for from further
had has have having he her here hers herself him himself his how i if in into is it its itself just
me more most my myself no nor not now of off on once only or other our ours ourselves out over own
same she should so some such than that the their theirs them themselves then there these they this
those through to too under until up very was we were what when where which while who whom why will
with would you your yours yourself yourselves""".split())


def words(q: str) -> list[str]:
    ws = [w for w in re.findall(r"[A-Za-z0-9]+", q.lower()) if w not in STOP and len(w) > 2]
    return list(dict.fromkeys(ws))[:12]


class Method:
    """Ranks notes for a question: run(question) -> A.Run with answer = names, best first."""
    name = ""
    tool = True  # an agent could run it as a command (False: an in-process reference)

    def __init__(self, root: Path):
        self.root = root

    def run(self, question: str) -> A.Run:
        r = A.Run()
        try:
            r.answer = self.rank(A.Shell(self.root, r, self.shown()), question)[:TOP]
        except Exception as e:  # noqa: BLE001
            r.answer, r.failed = [], f"{type(e).__name__}: {e}"
        return r

    def shown(self):
        return {}


class Recall(Method):
    name = "recall"

    def __init__(self, root, exe):
        super().__init__(root)
        self.exe = exe
        subprocess.run([exe, "plugins", "--on", "search-by-meaning"], cwd=root, capture_output=True)

    def shown(self):
        return {self.exe: "lorewright"}

    def rank(self, sh, q):
        hits = json.loads(sh(f"{A.q(self.exe)} recall {A.q(q)} --most {TOP} --json"))["hits"]
        return list(dict.fromkeys(h["note"] for h in hits))


class Find(Method):
    """Lorewright's ranked word search (BM25), the question as typed."""
    name = "find"

    def __init__(self, root, exe):
        super().__init__(root)
        self.exe = exe

    def shown(self):
        return {self.exe: "lorewright"}

    def rank(self, sh, q):
        typed = " ".join(A.q(w) for w in re.findall(r"[^\s\"]+", q))
        out = json.loads(sh(f"{A.q(self.exe)} find {typed} --json"))
        names = [h.get("name") or h.get("note") for h in out.get("hits", []) + out.get("close", [])]
        return list(dict.fromkeys(n for n in names if n))


class Grep(Method):
    """What a careful agent does with grep for a question in other words: the question's content
    words, any of them, and the files that hold the most of them, in one pipeline."""
    name = "grep"

    def rank(self, sh, q):
        ws = words(q)
        if not ws:
            return []
        pat = "|".join(ws)
        out = sh(f"grep -rowiE {A.q(pat)} docs | awk -F: '{{print $1\":\"tolower($2)}}' | sort -u | cut -d: -f1 | uniq -c "
                 f"| sort -k1,1nr -k2 | head -{TOP}")
        return [A.stem(line.split(None, 1)[1]) for line in out.splitlines() if line.strip()]


class Talon(Method):
    """talon in its full hybrid mode (BM25 + embeddings + cross-encoder rerank + its graph
    signal), on the local sidecar; `fast` = its lexical mode, as in the archive."""

    def __init__(self, root, exe, fast=False, port=8000):
        super().__init__(root)
        self.exe, self.fast = exe, fast
        self.name = "talon-lexical" if fast else "talon"
        base = root.parent / f".talon-{root.name}"
        self.cfg = base.with_suffix(".toml")
        text = Path(os.path.expanduser("~/.config/talon/config.toml")).read_text() \
            if not hasattr(Talon, "_starter") else Talon._starter
        Talon._starter = text
        text = re.sub(r'(?m)^vault_path = .*$', f'vault_path = "{root / "docs"}"', text)
        text = re.sub(r'(?m)^db_path = .*$', f'db_path = "{base.with_suffix(".db")}"', text)
        text = text.replace("http://localhost:8000", f"http://127.0.0.1:{port}")
        self.cfg.write_text(text)
        args = [exe, "-c", str(self.cfg)] + (["--fast"] if fast else []) + ["sync"]
        p = subprocess.run(args, capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr[-500:])

    def shown(self):
        return {f"{self.exe} -c {self.cfg}": "talon"}

    def rank(self, sh, q):
        fast = "--fast " if self.fast else ""
        out = json.loads(sh(f"{self.exe} -c {self.cfg} {fast}search --agent -n {TOP} {A.q(q)}"))
        rows = out.get("results") or out.get("hits") or out.get("r") or []
        names = []
        for x in rows:
            p = x.get("path") or x.get("p") or x.get("title") or x.get("t") or ""
            names.append(A.stem(p))
        return list(dict.fromkeys(n for n in names if n))


class Neural(Method):
    """Reference: the embedding model talon uses (bge-small-en-v1.5) on its own, nearest by cosine,
    over the very passages talon embedded (read from talon's index, so the vectors come from the
    sidecar's cache); a note scores as its best passage. Not a command an agent runs."""
    name = "neural"
    tool = False

    def __init__(self, root, port=8000):
        super().__init__(root)
        import sqlite3
        import numpy as np
        self.np = np
        self.port = port
        db = root.parent / f".talon-{root.name}.db"
        con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
        rows = con.execute("select n.vault_path, c.embedding_text from chunks c "
                           "join notes n on n.id = c.note_id where c.embedding_text is not null").fetchall()
        self.owner = [A.stem(p) for p, _ in rows]
        texts = [t for _, t in rows]
        vecs = []
        for i in range(0, len(texts), 64):
            vecs += self.embed(texts[i:i + 64])
        m = np.asarray(vecs, dtype=np.float32)
        self.m = m / np.linalg.norm(m, axis=1, keepdims=True)

    def embed(self, texts):
        req = urllib.request.Request(f"http://127.0.0.1:{self.port}/embed",
                                     data=json.dumps({"inputs": texts}).encode(),
                                     headers={"content-type": "application/json"})
        with urllib.request.urlopen(req, timeout=3600) as r:
            return json.loads(r.read())

    def run(self, question):
        r = A.Run()
        t = time.perf_counter()
        v = self.np.asarray(self.embed([
            "Represent this sentence for searching relevant passages: " + question])[0])
        s = self.m @ (v / self.np.linalg.norm(v))
        best = {}
        for i in self.np.argsort(-s)[:TOP * 20]:
            best.setdefault(self.owner[i], s[i])
        r.answer = list(best)[:TOP]
        r.calls.append(A.Call("(in process)", "\n".join(r.answer), time.perf_counter() - t))
        return r


def recall_scores(sh, exe, q, most):
    hits = json.loads(sh(f"{A.q(exe)} recall {A.q(q)} --most {most} --json"))["hits"]
    score = {}
    for h in hits:
        score.setdefault(h["note"], h["score"])
    return score


def find_ranked(sh, exe, q):
    typed = " ".join(A.q(w) for w in re.findall(r"[^\s\"]+", q))
    out = json.loads(sh(f"{A.q(exe)} find {typed} --json"))
    names = [h.get("name") or h.get("note") for h in out.get("hits", []) + out.get("close", [])]
    return list(dict.fromkeys(n for n in names if n))


class Ensemble(Method):
    """A search, then the vault's links: the search gives the starting notes and their scores;
    `context` on the best three gives their links out and in; a linked note gains half the score
    of the best note linking it. `recall` scores are its own; `find` gives ranks only, so a note's
    score there is 1 / its place. The weight (0.5) and the three were set before any run."""
    SEEDS, WEIGHT, POOL = 3, 0.5, 30

    def __init__(self, root, exe, base="recall", find_exe=None):
        super().__init__(root)
        self.exe, self.base, self.find_exe = exe, base, find_exe or exe
        self.name = f"{base}+links"
        subprocess.run([exe, "plugins", "--on", "search-by-meaning"], cwd=root, capture_output=True)

    def shown(self):
        return {self.exe: "lorewright", self.find_exe: "lorewright"}

    def rank(self, sh, q):
        if self.base == "recall":
            score = recall_scores(sh, self.exe, q, self.POOL)
        else:
            score = {n: 1 / (i + 1) for i, n in enumerate(find_ranked(sh, self.find_exe, q)[:self.POOL])}
        seeds = sorted(score, key=score.get, reverse=True)[:self.SEEDS]
        bonus = defaultdict(float)
        for s in seeds:
            c = json.loads(sh(f"{A.q(self.exe)} context {A.q(s)} --json"))
            for n in set(c.get("links_out", [])) | set(c.get("linked_from", [])):
                if isinstance(n, dict):
                    n = n.get("name")
                bonus[n] = max(bonus[n], self.WEIGHT * score[s])
        total = {n: score.get(n, 0) + bonus.get(n, 0) for n in set(score) | set(bonus)}
        return sorted(total, key=lambda n: (-total[n], n))


class Fusion(Method):
    """Search by meaning and ranked find together, by reciprocal rank fusion (k = 60, the usual
    value, set before any run): a note scores the sum of 1 / (60 + its place) in each list."""
    name = "recall+find"
    K = 60

    def __init__(self, root, exe, find_exe):
        super().__init__(root)
        self.exe, self.find_exe = exe, find_exe
        subprocess.run([exe, "plugins", "--on", "search-by-meaning"], cwd=root, capture_output=True)

    def shown(self):
        return {self.exe: "lorewright", self.find_exe: "lorewright"}

    def rank(self, sh, q):
        a = list(recall_scores(sh, self.exe, q, 30))
        b = find_ranked(sh, self.find_exe, q)[:30]
        total = defaultdict(float)
        for lst in (a, b):
            for i, n in enumerate(lst):
                total[n] += 1 / (self.K + i + 1)
        return sorted(total, key=lambda n: (-total[n], n))


# ---------------------------------------------------------------- scoring

def scores(answer: list[str], relevant: dict[str, int], dataset: str) -> dict:
    rel = {k.lower(): v for k, v in relevant.items()}
    got = [a.lower() for a in answer[:TOP]]
    hits = [rel.get(a, 0) for a in got]
    first = next((i for i, g in enumerate(hits) if g > 0), None)
    dcg = sum((2 ** g - 1) / math.log2(i + 2) for i, g in enumerate(hits))
    ideal = sorted(rel.values(), reverse=True)[:TOP]
    idcg = sum((2 ** g - 1) / math.log2(i + 2) for i, g in enumerate(ideal))
    out = {"hit1": float(first == 0), "hit10": float(first is not None),
           "mrr": 1 / (first + 1) if first is not None else 0.0,
           "ndcg": dcg / idcg if idcg else 0.0,
           "recall10": sum(1 for g in hits if g > 0) / len(rel)}
    if dataset == "HotpotQA":
        out["both10"] = float(all(k in got for k in rel))
    return out


def make(name, root, exe, talon):
    if name == "recall":
        return Recall(root, exe)
    if name == "find":
        return Find(root, os.environ.get("LWBENCH_FIND_EXE", exe))
    if name == "grep":
        return Grep(root)
    if name == "talon":
        return Talon(root, talon)
    if name == "talon-lexical":
        return Talon(root, talon, fast=True)
    if name == "neural":
        return Neural(root)
    find_exe = os.environ.get("LWBENCH_FIND_EXE", exe)
    if name == "recall+links":
        return Ensemble(root, exe)
    if name == "find+links":
        return Ensemble(root, exe, "find", find_exe)
    if name == "recall+find":
        return Fusion(root, exe, find_exe)
    raise KeyError(name)


METHODS = ["recall", "find", "recall+find", "recall+links", "find+links", "grep", "talon", "talon-lexical", "neural"]
LINKED = {"recall+links", "find+links"}


def run(vaults: Path, out: Path, methods=None, datasets=None, log=print):
    exe, talon = A.lorewright_exe(), A.talon_exe()
    tok = Tokens()
    out.mkdir(parents=True, exist_ok=True)
    path = out / "results.jsonl"
    done = set()
    if path.exists():
        for line in path.open():
            r = json.loads(line)
            done.add((r["dataset"], r["method"], r["id"]))
    with path.open("a") as f:
        for ds in datasets or DATASETS:
            root = vaults / ds
            qs = [json.loads(l) for l in (root / "questions.jsonl").open()]
            for m in methods or METHODS:
                if m in LINKED and ds != "HotpotQA":
                    continue  # no links between documents in the BEIR sets
                todo = [q for q in qs if (ds, m, q["id"]) not in done]
                if not todo:
                    continue
                t0 = time.perf_counter()
                meth = make(m, root, exe, talon)
                setup = time.perf_counter() - t0
                log(f"{ds} {m}: set up in {setup:.1f}s, {len(todo)} questions")
                for q in todo:
                    r = meth.run(q["question"])
                    outs = [c.out for c in r.calls]
                    row = {"dataset": ds, "resample": q["resample"], "id": q["id"], "method": m,
                           "tool": meth.tool, "answer": r.answer, "failed": r.failed,
                           "calls": len(r.calls), "tokens": sum(tok.count(outs)) if outs else 0,
                           "secs": sum(c.secs for c in r.calls), "setup_secs": setup,
                           **scores(r.answer, q["relevant"], ds)}
                    f.write(json.dumps(row) + "\n")
                    f.flush()
    (out / "meta.json").write_text(json.dumps({
        "lorewright": subprocess.run([exe, "--version"], capture_output=True, text=True).stdout.strip(),
        "talon": subprocess.run([talon, "--version"], capture_output=True, text=True).stdout.strip(),
        "tokenizer": tok.name, "cap": CAP, "resamples": RESAMPLES, "per": PER, "seed": SEED,
        "datasets": json.loads((vaults / "datasets.json").read_text()),
    }, indent=1))


# ---------------------------------------------------------------- report

LABELS = {"recall": "Search by meaning", "recall+links": "Meaning + links", "find": "Ranked find",
          "recall+find": "Meaning + find", "find+links": "Find + links",
          "grep": "grep", "talon": "talon (hybrid)", "talon-lexical": "talon (lexical)",
          "neural": "bge-small (reference)"}


def load(out: Path):
    return [json.loads(l) for l in (out / "results.jsonl").open()]


def report(out: Path):
    rows = load(out)
    meta = json.loads((out / "meta.json").read_text())
    methods = [m for m in METHODS if any(r["method"] == m for r in rows)]
    L = ["# Search by meaning: public question sets", ""]
    L += [f"Lorewright {meta['lorewright']}; {meta['talon']}; tokens {meta['tokenizer']}. "
          f"Vaults capped at {meta['cap']} notes; {meta['resamples']} resamples of {meta['per']} questions.", ""]
    L += ["| Dataset | notes | questions |", "|---|---|---|"]
    for d in meta["datasets"]:
        extra = f" ({d['links']} links; {d['pairs_linked']} of the question pairs linked)" if "links" in d else ""
        n = sum(1 for r in rows if r["dataset"] == d["dataset"] and r["method"] == methods[0])
        L.append(f"| {d['dataset']}{extra} | {d['notes']} | {n} |")
    L.append("")
    for metric, title in [("ndcg", "nDCG@10"), ("hit1", "Right note first"), ("hit10", "A right note in the first ten"),
                          ("mrr", "MRR@10")]:
        L += [f"## {title}", "", "| Dataset | " + " | ".join(LABELS[m] for m in methods) + " |",
              "|---" * (len(methods) + 1) + "|"]
        for ds in DATASETS + ["All"]:
            cells = []
            for m in methods:
                xs = [r[metric] for r in rows if r["method"] == m and (ds == "All" or r["dataset"] == ds)]
                cells.append(f"{stats.mean(xs):.3f}" if xs else "n/a")
            L.append(f"| {ds} | " + " | ".join(cells) + " |")
        L.append("")
    hp = [r for r in rows if r["dataset"] == "HotpotQA"]
    if hp:
        L += ["## HotpotQA: both paragraphs in the first ten", "",
              "| Method | both in ten | first | calls | tokens (median) | seconds (median) |", "|---|---|---|---|---|---|"]
        for m in methods:
            xs = [r for r in hp if r["method"] == m]
            if xs:
                L.append(f"| {LABELS[m]} | {stats.mean([r['both10'] for r in xs]):.3f} | "
                         f"{stats.mean([r['hit1'] for r in xs]):.3f} | {stats.mean([r['calls'] for r in xs]):.1f} | "
                         f"{stats.median([r['tokens'] for r in xs]):.0f} | {stats.median([r['secs'] for r in xs]):.2f} |")
        L.append("")
        ids = next((set(d.get("linked_ids", [])) for d in meta["datasets"] if d["dataset"] == "HotpotQA"), set())
        if ids:
            yes, no = [r for r in hp if r["id"] in ids], [r for r in hp if r["id"] not in ids]
            n = lambda rs: len({r["id"] for r in rs})
            L += ["## HotpotQA: pairs with a link between them, and pairs without", "",
                  "HotpotQA's questions were made from pairs of pages joined by a hyperlink, so most pairs are linked here "
                  "too. Following links can only help where the pair is linked.", "",
                  f"| Both in the first ten | linked pairs ({n(yes)}) | unlinked pairs ({n(no)}) |", "|---|---|---|"]
            for m in methods:
                a, b = ([r["both10"] for r in rs if r["method"] == m] for rs in (yes, no))
                if a and b:
                    L.append(f"| {LABELS[m]} | {stats.mean(a):.3f} | {stats.mean(b):.3f} |")
            L.append("")
    L += ["## Cost per question", "", "| Method | calls | tokens (median) | seconds (median) | set-up seconds (total) |",
          "|---|---|---|---|---|"]
    for m in methods:
        xs = [r for r in rows if r["method"] == m]
        setup = sum({(r["dataset"]): r["setup_secs"] for r in xs}.values())
        L.append(f"| {LABELS[m]} | {stats.mean([r['calls'] for r in xs]):.1f} | {stats.median([r['tokens'] for r in xs]):.0f} | "
                 f"{stats.median([r['secs'] for r in xs]):.2f} | {setup:.0f} |")
    L.append("")
    # ranks over problems (dataset x resample), every method that ran on every dataset
    common = [m for m in methods if m not in LINKED]
    cell = defaultdict(lambda: defaultdict(list))
    for r in rows:
        cell[(r["dataset"], r["resample"])][r["method"]].append(r)
    for metric, hb, title in [("ndcg", True, "nDCG@10"), ("secs", False, "seconds per search")]:
        ms = common if metric == "ndcg" else [m for m in common if m != "neural"]
        table = [{m: (stats.mean if hb else stats.median)([x[metric] for x in c[m]]) for m in ms}
                 for c in cell.values() if all(c[m] for m in ms)]
        if len(table) < 2 or len(ms) < 2:
            continue
        avg, chi2, ff, cd, n = ranks.friedman(table, ms, hb)
        order, _ = ranks.cliques(avg, cd)
        L += [f"## Average ranks, {title} ({n} problems, CD {cd:.3f})", "",
              " ".join(f"{LABELS[m]} {avg[m]:.2f};" for m in order), "",
              f"Friedman chi2 {chi2:.1f}, Iman-Davenport F {ff:.1f}.", ""]
        (out / f"meaning-cd-{metric}.svg").write_text(svg.cd_diagram(
            f"Average rank, {title}", f"{n} problems (dataset x resample); bars join methods not significantly different",
            avg, ranks.cliques(avg, cd), cd, LABELS))
    (out / "MEANING.md").write_text("\n".join(L) + "\n")
    print("\n".join(L))


def main(argv):
    ap = argparse.ArgumentParser(prog="python3 -m lwbench meaning")
    ap.add_argument("cmd", choices=["build", "run", "report"])
    ap.add_argument("path", nargs="?")
    ap.add_argument("--cache", default=os.path.expanduser("~/.cache/lwbench-meaning"))
    ap.add_argument("--out")
    ap.add_argument("--vaults")
    ap.add_argument("--methods")
    ap.add_argument("--datasets")
    a = ap.parse_args(argv)
    if a.cmd == "build":
        build(Path(a.cache), Path(a.out))
    elif a.cmd == "run":
        run(Path(a.vaults), Path(a.out), a.methods.split(",") if a.methods else None,
            a.datasets.split(",") if a.datasets else None)
    else:
        report(Path(a.path or a.out))
