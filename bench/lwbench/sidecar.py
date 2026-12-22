"""A small local model server for the search-by-meaning comparison: embeddings and a reranker,
on the routes talon's TEI adapter calls (`/embed`, `/embed-chunked`, `/rerank`), so talon can
run in its full hybrid mode, and the neural reference method can use the same model.

    python3 -m lwbench.sidecar [--port 8000] [--cache <file>]

Models (fastembed, ONNX, CPU): BAAI/bge-small-en-v1.5 for embeddings, Xenova/ms-marco-MiniLM-L-6-v2
for reranking. There is no chat model, so talon's LLM query expansion is off: `/chat/completions`
answers 503 and talon falls back to the query as typed. Texts are cut to their first 1,200 characters
(about 256 tokens) before embedding, to keep CPU time in bounds. Embeddings are cached on disk by text, so
a second run (or a second method) pays nothing for a text already seen.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sqlite3
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import numpy as np

EMBED_MODEL = "BAAI/bge-small-en-v1.5"
RERANK_MODEL = "Xenova/ms-marco-MiniLM-L-6-v2"
MAX_CHARS = 1200  # about 256 tokens: what a CPU can embed for 15,000 notes in reasonable time
QUERY_PREFIX = "Represent this sentence for searching relevant passages: "


class Models:
    def __init__(self, cache: str):
        os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
        from fastembed import TextEmbedding
        from fastembed.rerank.cross_encoder import TextCrossEncoder
        self.embedder = TextEmbedding(EMBED_MODEL)
        self.reranker = TextCrossEncoder(RERANK_MODEL)
        self.lock = threading.Lock()
        self.db = sqlite3.connect(cache, check_same_thread=False)
        self.db.execute("create table if not exists e (h text primary key, v blob)")

    def embed(self, texts: list[str]) -> list[list[float]]:
        texts = [t[:MAX_CHARS] for t in texts]
        keys = [hashlib.sha1(t.encode()).hexdigest() for t in texts]
        with self.lock:
            got = {}
            for i in range(0, len(keys), 500):
                part = keys[i:i + 500]
                q = "select h, v from e where h in (%s)" % ",".join("?" * len(part))
                got.update({h: v for h, v in self.db.execute(q, part)})
            todo = [i for i, k in enumerate(keys) if k not in got]
            if todo:
                vecs = list(self.embedder.embed([texts[i] for i in todo], batch_size=16))
                rows = [(keys[i], np.asarray(v, dtype=np.float32).tobytes()) for i, v in zip(todo, vecs)]
                self.db.executemany("insert or replace into e values (?, ?)", rows)
                self.db.commit()
                got.update(dict(rows))
        return [np.frombuffer(got[k], dtype=np.float32).tolist() for k in keys]

    def rerank(self, query: str, texts: list[str]) -> list[float]:
        with self.lock:
            return [float(s) for s in self.reranker.rerank(query, texts)]


def serve(port: int, cache: str):
    models = Models(cache)

    class H(BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def reply(self, code, body):
            data = json.dumps(body).encode()
            self.send_response(code)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            self.reply(200, {"ok": True})

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers.get("content-length", 0))) or b"{}")
            path = self.path.rstrip("/")
            if path == "/embed":
                inputs = body.get("inputs")
                inputs = [inputs] if isinstance(inputs, str) else inputs
                self.reply(200, models.embed(inputs))
            elif path in ("/embed-chunked", "/embed_chunked"):
                groups = body.get("input") or body.get("inputs") or []
                flat = [t for g in groups for t in g]
                vecs = models.embed(flat) if flat else []
                data, k = [], 0
                for i, g in enumerate(groups):
                    data.append({"embeddings": vecs[k:k + len(g)], "index": i})
                    k += len(g)
                self.reply(200, {"data": data, "model": EMBED_MODEL})
            elif path == "/rerank":
                scores = models.rerank(body["query"], body.get("texts") or body.get("documents") or [])
                # talon's "minimal" adapter wants one normalised relevance score per text
                norm = [1 / (1 + np.exp(-s)) for s in scores]
                self.reply(200, [{"index": i, "score": float(s)} for i, s in enumerate(norm)])
            else:
                self.reply(503, {"error": "no chat model here"})

    ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()


def main(argv=None):
    ap = argparse.ArgumentParser(prog="python3 -m lwbench.sidecar")
    ap.add_argument("--port", type=int, default=8000)
    ap.add_argument("--cache", default=os.path.expanduser("~/.cache/lwbench-embed.sqlite"))
    a = ap.parse_args(argv)
    serve(a.port, a.cache)


if __name__ == "__main__":
    main()
