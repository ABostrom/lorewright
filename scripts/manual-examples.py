#!/usr/bin/env python3
"""Run the commands the README and the manual show, as somebody new would type them.

    python3 scripts/manual-examples.py [--cli path/to/lorewright] [--all] [<words of a page's name>...]

Each page gets a fresh copy of the example world, and its `lorewright ...` lines are run in the order
they are shown, then any Python that calls it. One that fails is printed with what it said, and the script exits 1: an example names a
note that isn't there, or a command has changed. --all prints every command as it goes.
"""

import argparse
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import textwrap
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORLD = REPO / "crates/starter/example"

# Not run: what needs a git remote or history, another program's export, a plugin to build or fetch, a
# browser for PDFs, code to document, or this repository.
SKIP = re.compile(
    r"^lorewright (package|publish|pull|sync|settle|status|versions|compare|restore|deleted|since|stale|pages"
    r"|uncovered|recall|stubs|word-count|import|export csv|export lore|types-rust|trace)\b"
    r"|^lorewright export$|search-by-meaning"
    r"|--root|<[a-z-]+>|\.\.\.|one-way-link:|fix \S+=|mark-draft|\\$"
    r"|^lorewright (handouts? (?!.*(--check|--html)).+|handouts --export)"
)
# Notes the examples speak of that the example world doesn't have, made first unless the page does it.
NOTES = {
    "Ashwick": "settlement Ashwick --from Greyfen",
    "Ashwick Ford": 'settlement "Ashwick Ford" --from Greyfen',
    "Millford": "settlement Millford --from Greyfen",
    "Aldric Vey": 'character "Aldric Vey"',
    "Tide Bell": 'item "Tide Bell"',
}


def commands(page):
    """The page's commands: the `lorewright` lines of its code blocks, then its Python scripts."""
    out = []
    # Blocks in another language are read too, or the end of one would pass for the start of the next.
    for lang, block in re.findall(r"^ *```(\S*)\n(.*?)^ *```", page, re.S | re.M):
        if lang not in ("", "sh", "bash"):
            continue
        for line in block.splitlines():
            line = line.strip()
            if re.match(r"(cat \S+ \| )?lorewright ", line):
                out.append(line)
    for block in re.findall(r"^ *```python\n(.*?)^ *```", page, re.S | re.M):
        if "lorewright(" in block:
            out.append(f"python3 -c {shlex.quote(textwrap.dedent(block))}")
    return out


def makes(command):
    """The name of the note a command makes, if it makes one: `new` a note, or `rename` one to it."""
    words = shlex.split(command, comments=True)
    return words[3] if len(words) > 3 and words[1] in ("new", "rename") else None


def setup(vault, todo, run):
    """What the page takes for granted: its notes, the files its commands read, something to undo."""
    text = "\n".join(todo)
    made = {makes(c) for c in todo}
    if "lorewright undo" in text:
        run("lorewright set Sedgeby size hamlet")
        run("lorewright add Sedgeby tags seen")
    if "lorewright fix" in text:
        # A town the region has forgotten: one of the links the checker can mend.
        region = vault / "Places/Greyfen.md"
        region.write_text(region.read_text(encoding="utf-8").replace('  - "[[Sedgeby]]"\n', ""), encoding="utf-8")
    for name, new in NOTES.items():
        if re.search(rf"\b{name}\b", text) and name not in made:
            run(f"lorewright new {new}")
    if "--view" in text or "views r" in text:
        run("lorewright views save Towns 'settlement && size >= town'")
    (vault / "body.md").write_text("What there is to say.\n")
    (vault / "plan.jsonl").write_text('{"op":"add","where":"settlement","field":"tags","items":["seen"]}\n')
    shutil.copy(WORLD / "images/maps/saltreach.jpg", vault / "plan.jpg")


def try_page(path, cli, show):
    todo = [c for c in commands(path.read_text(encoding="utf-8")) if not SKIP.search(c)]
    if not todo:
        return 0, []
    with tempfile.TemporaryDirectory() as tmp:
        vault = Path(tmp) / "world"
        shutil.copytree(WORLD, vault)
        bin_ = Path(tmp) / "bin"
        bin_.mkdir()
        (bin_ / "lorewright").symlink_to(cli)
        env = {**os.environ, "PATH": f"{bin_}{os.pathsep}{os.environ['PATH']}", "HOME": tmp,
               "LOREWRIGHT_DATA": f"{tmp}/data"}

        def run(command):
            command = re.sub(r'"C:\\Pictures\\[^"]+"', "plan.jpg", command)
            # `init` starts a vault, so it wants a folder that isn't one.
            cwd = tempfile.mkdtemp(dir=tmp) if command.startswith("lorewright init") else vault
            return subprocess.run(["bash", "-c", command], cwd=cwd, env=env, text=True,
                                  stdin=subprocess.DEVNULL, capture_output=True, timeout=120)

        setup(vault, todo, run)
        wrong = []
        for c in todo:
            r = run(c)
            said = (r.stdout + r.stderr).strip()
            # `check` answers 1 when it finds anything, and the example world has a link still to write.
            bad = r.returncode > (1 if " check" in c else 0)
            if bad or show:
                wrong.append((bad, path, c, "\n".join(said.splitlines()[:8])))
        return len(todo), wrong


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--cli", default=REPO / "target/debug/lorewright", type=Path)
    args.add_argument("--all", action="store_true")
    args.add_argument("pages", nargs="*")
    args = args.parse_args()
    if not args.cli.exists():
        sys.exit(f"no {args.cli}: build it with cargo build -p lorewright")
    pages = [REPO / "README.md", *sorted((REPO / "manual/docs").rglob("*.md"))]
    pages = [p for p in pages if all(w.lower() in p.name.lower() for w in args.pages)]
    ran, failed = 0, 0
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for n, results in pool.map(lambda p: try_page(p, args.cli.resolve(), args.all), pages):
            ran += n
            for bad, path, command, said in results:
                failed += bad
                print(f"{'FAIL' if bad else 'ok  '} {path.relative_to(REPO)}\n  $ {command}")
                print("    " + said.replace("\n", "\n    "))
    print(f"{ran} commands run, {failed} failed")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
