#!/usr/bin/env python3
"""Run the same commands with the plugins built in and as packages, and say where they differ.

    python scripts/compare-packages.py <vault> [--cli target/release/lorewright]
        [--packages target/packages] [--commands file] [--only word]

Each command is one line, as typed after `lorewright`. Without a file they are those in
scripts/compare-packages.txt. A line starting with `!` may change the vault: it gets a fresh copy, and
the copies must end the same.
"""
import argparse, filecmp, os, shlex, shutil, subprocess, sys, tempfile, time
from pathlib import Path

here = Path(__file__).parent
a = argparse.ArgumentParser()
a.add_argument("vault", type=Path)
a.add_argument("--cli", type=Path, default=here.parent / "target/release/lorewright")
a.add_argument("--packages", type=Path, default=here.parent / "target/packages")
a.add_argument("--commands", type=Path, default=here / "compare-packages.txt")
a.add_argument("--only", default="")
a = a.parse_args()


def run(vault, line, packages):
    env = {**os.environ, "LOREWRIGHT_PACKAGES": str(packages)}
    start = time.time()
    r = subprocess.run([str(a.cli.resolve()), "--root", str(vault), *shlex.split(line)], capture_output=True, env=env)
    return (r.returncode, r.stdout, r.stderr), time.time() - start


def copy(vault, to):
    shutil.copytree(vault, to, ignore=shutil.ignore_patterns(".git", ".obsidian"))
    return to


def files(root):
    return {p.relative_to(root) for p in root.rglob("*") if p.is_file()}


bad = 0
with tempfile.TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    shared = copy(a.vault, tmp / "same" / "vault")
    for line in a.commands.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#") or a.only not in line:
            continue
        writes, line = line.startswith("!"), line.lstrip("! ")
        # The copies have the same path, one after the other, as output can name it.
        ends = []
        for i, packages in enumerate(["", a.packages.resolve()]):
            at = copy(a.vault, tmp / "work" / "vault") if writes else shared
            out, took = run(at, line, packages)
            if writes:
                at = (tmp / "work").rename(tmp / f"end{i}") / "vault"
            ends.append((out, took, at))
        (one, t1, v1), (two, t2, v2) = ends
        wrong = [n for n, x, y in zip(["exit", "output", "errors"], one, two) if x != y]
        if writes:
            f1, f2 = files(v1), files(v2)
            wrong += [f"file {f}" for f in f1 ^ f2]
            wrong += [f"file {f}" for f in f1 & f2 if not filecmp.cmp(v1 / f, v2 / f, shallow=False)]
            shutil.rmtree(tmp / "end0"), shutil.rmtree(tmp / "end1")
        print(f"{'DIFF' if wrong else 'same'}  {t1:5.2f}s {t2:5.2f}s  exit {one[0]}  {line}")
        if wrong:
            bad += 1
            print("      ", ", ".join(wrong[:8]))
            for x, y in zip(one[1:], two[1:]):
                if x != y:
                    print("   built in:", x[-600:].decode(errors="replace"))
                    print("   package: ", y[-600:].decode(errors="replace"))
sys.exit(bool(bad))
