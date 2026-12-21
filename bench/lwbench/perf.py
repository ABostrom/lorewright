"""Speed and memory: how long Lorewright's commands take, and how much memory they hold at peak,
as the vault grows. Every command is a fresh process, so each time includes reading the vault:
what an agent or a script pays per call.

Writes perf.jsonl under --out: one row per (profile, size, command) with the median, min and max
wall time over --repeat runs and the peak resident memory (max RSS) of the slowest-memory run.
A `grep -r` over the same vault is timed beside them as the floor for one pass over the text.
"""
from __future__ import annotations

import json
import os
import shlex
import shutil
import subprocess
import time
from pathlib import Path

from . import arms, stats, tasks, worldgen
from .profiles import PROFILES


# A child forked from Python starts with Python's memory counted as its own (ru_maxrss keeps the
# high-water mark across exec), which hides anything smaller. So the run goes through a tiny C
# launcher, built once with the system's C compiler, whose own footprint is a few hundred KiB.
LAUNCHER = r"""
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int argc, char **argv) {
  pid_t pid = fork();
  if (pid == 0) { execvp(argv[1], argv + 1); _exit(127); }
  int status; struct rusage ru;
  wait4(pid, &status, 0, &ru);
  fprintf(stderr, "%ld %d\n", ru.ru_maxrss, WIFEXITED(status) ? WEXITSTATUS(status) : 128);
  return 0;
}
"""
_launcher: str | None = None


def launcher(work: Path) -> str | None:
    global _launcher
    if _launcher is None:
        src, exe = work / "lwbench-maxrss.c", work / "lwbench-maxrss"
        src.write_text(LAUNCHER)
        cc = next((c for c in ("cc", "gcc", "clang") if shutil.which(c)), None)
        ok = cc and subprocess.run([cc, "-O2", "-o", str(exe), str(src)], capture_output=True).returncode == 0
        _launcher = str(exe) if ok else ""
    return _launcher or None


def measure(cmd: list[str], cwd: Path) -> tuple[float, int | None, int]:
    """(seconds, peak RSS in KiB or None without a C compiler, exit code) for one run of `cmd`."""
    wrap = launcher(cwd.parent)
    t = time.perf_counter()
    if wrap:
        p = subprocess.run([wrap, *cmd], cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        secs = time.perf_counter() - t
        rss, code = p.stderr.strip().split("\n")[-1].split()
        return secs, int(rss), int(code)
    p = subprocess.run(cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return time.perf_counter() - t, None, p.returncode


def commands(t: dict, exe: str) -> dict[str, list[str]]:
    """The commands to time, picked from the vault's truth so every profile gets the same shape."""
    notes = t["notes"]
    hub = max(t["refs"], key=lambda n: (len(t["refs"][n]), n))
    lk, lf, lt, _ = t["spec"]["leaders"]
    leader = sorted(n for n, d in notes.items() if d["kind"] == lk)[0]
    fk, f1, _ = t["spec"]["filter"]
    some = sorted(n for n, d in notes.items() if d["kind"] == fk and d["fields"].get(f1))[0]
    x = notes[some]["fields"][f1]
    x = x[0] if isinstance(x, list) else x
    names = sorted(notes)
    a, b = names[0], names[len(names) // 2]
    phrase = sorted(t["phrases"])[0] if t["phrases"] else "the"
    mention = sorted(t["unlinked"], key=lambda n: (-len(t["unlinked"][n]), n))[0]
    lw = lambda *args: [exe, *args]
    return {
        "stats": lw("stats"),
        "check": lw("check"),
        "query": lw("query", f"{fk} && {f1} == [[{x}]]", "--limit", "1000000"),
        "get": lw("get", leader),
        "refs": lw("refs", hub, "--limit", "1000000"),
        "around": lw("around", leader, "--depth", "2", "--limit", "1000000"),
        "chains": lw("chains", a, b, "--max", "3"),
        "find": lw("find", phrase, "--limit", "1000000"),
        "missing": lw("missing", "--limit", "1000000"),
        "mentions": lw("mentions", mention, "--limit", "1000000"),
        "grep -r (floor)": ["bash", "-c", f"grep -rliF --include='*.md' {shlex.quote(phrase)} docs"],
    }


def run(profiles, sizes, repeat, out: Path, exe: str, work: Path, log=print) -> list[dict]:
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    with open(out / "perf.jsonl", "w") as f:
        for prof in profiles:
            for size in sizes:
                vault = work / f"perf-{prof}-{size}"
                t0 = time.perf_counter()
                t = worldgen.write(worldgen.build(prof, 1, size), vault)
                gen = time.perf_counter() - t0
                files = sum(1 for _ in (vault / "docs").rglob("*.md"))
                mb = sum(p.stat().st_size for p in (vault / "docs").rglob("*.md")) / 1e6
                for name, cmd in commands(t, exe).items():
                    measure(cmd, vault)  # warm the file cache, as a working vault would be
                    runs = [measure(cmd, vault) for _ in range(repeat)]
                    secs = [r[0] for r in runs]
                    row = {"profile": prof, "size": size, "notes": files, "mb": round(mb, 2),
                           "command": name, "median": stats.median(secs), "min": min(secs),
                           "max": max(secs), "rss_kib": max(r[1] for r in runs) if runs[0][1] is not None else None,
                           "exit": max(r[2] for r in runs), "repeat": repeat,
                           "argv": " ".join(shlex.quote(c) for c in cmd[1:])}
                    rows.append(row)
                    f.write(json.dumps(row) + "\n")
                f.flush()
                log(f"perf {prof} {size}: {files} notes, {mb:.1f} MB, generated in {gen:.1f}s; " + ", ".join(
                    f"{r['command']} {r['median'] * 1000:.0f} ms" for r in rows if r["profile"] == prof and r["size"] == size))
    return rows


def main(argv=None):
    import argparse
    import tempfile
    ap = argparse.ArgumentParser(prog="python3 -m lwbench.perf", description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--profiles", default=",".join(PROFILES))
    ap.add_argument("--sizes", default="200,1000,5000,20000")
    ap.add_argument("--repeat", type=int, default=5)
    ap.add_argument("--out", default="bench/results/latest")
    ap.add_argument("--work")
    a = ap.parse_args(argv)
    exe = arms.lorewright_exe()
    if not exe:
        raise SystemExit("no lorewright CLI: build it (cargo build --release -p lorewright) or set $LOREWRIGHT")
    work = Path(a.work) if a.work else Path(tempfile.mkdtemp(prefix="lwbench-perf-"))
    run(a.profiles.split(","), [int(x) for x in a.sizes.split(",")], a.repeat, Path(a.out), exe, work)


if __name__ == "__main__":
    main()
