"""Time and peak memory of every method, question by question, as the vault grows.

    python3 experiments/speed.py OUT.jsonl [--sizes 200,1000,5000] [--profiles code-docs,fantasy-wiki]

Each question is put to each method --repeat times with nothing else running, after one run that is not
counted (it warms the file cache). A question's time is that of all its commands together, each a fresh process;
its memory is that of the largest. A question that takes over ten seconds is asked once. A method that keeps something between questions (talon's index) also gets a row
of the family `set-up`. obsidiantools reads the vault anew for each question here, as a script would.
"""
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from lwbench import arms, perf, score, stats, tasks, worldgen  # noqa: E402

METHODS = "lorewright-text,lorewright-names,lorewright-script,saved-script,saved-script-full,one-off,grep,naive-grep,talon,obsidiantools"


class Timed(arms.Shell):
    """A Shell that also notes each command's peak memory (see perf.LAUNCHER)."""
    launcher, seen = None, []

    def __call__(self, cmd):
        t = time.perf_counter()
        p = subprocess.run([self.launcher, "bash", "-c", cmd], cwd=self.root, capture_output=True, text=True,
                           encoding="utf-8", errors="replace")
        secs = time.perf_counter() - t
        err, _, last = p.stderr.rstrip("\n").rpartition("\n")
        self.seen.append(int(last.split()[0]))
        self.run.calls.append(arms.Call(cmd, p.stdout + err, secs))
        return p.stdout + err


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out")
    ap.add_argument("--sizes", default="200,1000,5000")
    ap.add_argument("--profiles", default="code-docs,fantasy-wiki")
    ap.add_argument("--methods", default=METHODS)
    ap.add_argument("--questions", type=int, default=1, help="of each family")
    ap.add_argument("--repeat", type=int, default=3)
    a = ap.parse_args()
    work = Path(tempfile.mkdtemp(prefix="speed-"))
    Timed.launcher = perf.launcher(work)
    arms.Shell = Timed
    with open(a.out, "w") as f:
        for prof in a.profiles.split(","):
            for size in map(int, a.sizes.split(",")):
                root = work / f"{prof}-{size}"
                truth = worldgen.write(worldgen.build(prof, 1, size), root)
                asked = tasks.make(truth, a.questions, 1)
                for m in a.methods.split(","):
                    t = time.perf_counter()
                    arm = arms.ObsidianTools(root, arms.obsidiantools_python(), alone=True) if m == "obsidiantools" \
                        else arms.make(m, root, arms.lorewright_exe())
                    head = {"profile": prof, "size": size, "method": m}
                    rows = [{**head, "family": "set-up", "secs": time.perf_counter() - t}] if m == "talon" else []
                    for task in asked:
                        got, peak = [], 0
                        for i in range(a.repeat + 1):
                            Timed.seen.clear()
                            if hasattr(arm, "seen"):
                                arm.seen = {}
                            r = arm.run(task)
                            got.append(sum(c.secs for c in r.calls))
                            peak = max([peak, *Timed.seen])
                            if (r.failed or "").startswith("NotImplementedError"):
                                break
                            if i == 0 and got[0] > 10:
                                got *= 2
                                break
                        if len(got) > 1:
                            rows.append({**head, "family": task.family, "secs": stats.median(got[1:]), "min": min(got[1:]),
                                         "max": max(got[1:]), "runs": len(got) - 1, "rss_kib": peak, "calls": len(r.calls), "right": score.prf(r.answer, task.answer)[2] == 1})
                    f.writelines(json.dumps(x) + "\n" for x in rows)
                    f.flush()
                    print(prof, size, m, f"{stats.median([x['secs'] for x in rows if x['family'] != 'set-up']):.3f} s", flush=True)
                shutil.rmtree(root)


if __name__ == "__main__":
    main()
