#!/usr/bin/env python3
"""Run the same commands with the plugins built in and as packages, and say where they differ.

    python scripts/compare-packages.py <vault> [--cli target/release/lorewright]
        [--packages target/packages] [--commands file] [--only word] [--git]

Each command is one line, as typed after `lorewright`. Without a file they are those in
scripts/compare-packages.txt. A line starting with `!` may change the vault: it gets a fresh copy, and
the copies must end the same. With --git the copies keep their history, for the commands that read it.
scripts/check-packages.sh builds the packages and runs this on the example world, as CI does.
"""
import argparse, filecmp, os, re, shlex, shutil, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

here = Path(__file__).parent
a = argparse.ArgumentParser()
a.add_argument("vault", type=Path)
a.add_argument("--cli", type=Path, default=here.parent / "target/release/lorewright")
a.add_argument("--packages", type=Path, default=here.parent / "target/packages")
a.add_argument("--commands", type=Path, default=here / "compare-packages.txt")
a.add_argument("--only", default="")
a.add_argument("--jobs", type=int, default=3)
a.add_argument("--git", action="store_true")
a = a.parse_args()

# Without its packages Lorewright runs what is built in, so both sides would be the same thing.
if not list(a.packages.glob("*/plugin.toml")):
    sys.exit(f"no packages in {a.packages}: scripts/check-packages.sh builds them")


def plain(said):
    """What is printed, without what is meant to differ: the plugins only a package brings and how many
    run as packages (`plugins`), and the number a system gives an error, which the sandbox has its own of."""
    said = re.sub(rb"\(os error \d+\)", b"(os error)", said)
    return re.sub(rb"(?m)^(off  map-ink |note: \d+ run as packages).*\n", b"", said)


def run(vault, line, packages):
    env = {**os.environ, "LOREWRIGHT_PACKAGES": str(packages)}
    start = time.time()
    r = subprocess.run([str(a.cli.resolve()), "--root", str(vault), *shlex.split(line)], capture_output=True, env=env, cwd=vault, stdin=subprocess.DEVNULL)
    return (r.returncode, r.stdout, r.stderr), time.time() - start


def copy(vault, to):
    # Hidden folders that aren't Lorewright's, git's or an agent's belong to other apps.
    ours = {".types", ".lorewright", ".github", ".claude", ".agents", *([".git"] if a.git else [])}
    others = lambda folder, names: [n for n in names if n.startswith(".") and n not in ours and (Path(folder) / n).is_dir()]
    shutil.copytree(vault, to, ignore=others)
    return to


def files(root):
    return {p.relative_to(root) for p in root.rglob("*") if p.is_file() and ".git" not in p.parts}


def compare(line, tmp, shared):
    """What to print for one command, and whether the two differ."""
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
    wrong = [n for n, x, y in zip(["exit", "output", "errors"], one, two) if (plain(x) if n != "exit" else x) != (plain(y) if n != "exit" else y)]
    if writes:
        f1, f2 = files(v1), files(v2)
        wrong += [f"file {f}" for f in f1 ^ f2]
        wrong += [f"file {f}" for f in f1 & f2 if not filecmp.cmp(v1 / f, v2 / f, shallow=False)]
        shutil.rmtree(tmp / "end0"), shutil.rmtree(tmp / "end1")
    text = [f"{'DIFF' if wrong else 'same'}  {t1:5.2f}s {t2:5.2f}s  exit {one[0]}  {line}"]
    if wrong:
        text.append("       " + ", ".join(wrong[:8]))
        for x, y in zip(one[1:], two[1:]):
            if plain(x) != plain(y):
                text.append("   built in: " + x[-600:].decode(errors="replace"))
                text.append("   package:  " + y[-600:].decode(errors="replace"))
    return "\n".join(text), bool(wrong)


with tempfile.TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    shared = copy(a.vault, tmp / "same" / "vault")
    lines = [l.strip() for l in a.commands.read_text().splitlines()]
    lines = [l for l in lines if l and not l.startswith("#") and a.only in l]
    dirs = [tmp / str(i) for i in range(len(lines))]
    for d in dirs:
        d.mkdir()
    bad = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for text, wrong in pool.map(compare, lines, dirs, [shared] * len(lines)):
            print(text, flush=True)
            bad += wrong
print(f"{len(lines) - bad} of {len(lines)} the same")
sys.exit(bool(bad))
