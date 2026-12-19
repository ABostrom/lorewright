#!/usr/bin/env python3
"""Make a large test vault from a real one, for timing: copies every note N times, renaming each
copy (`Name 3`) and pointing its links at the same copy, so the link graph keeps its shape.

    python scripts/big-vault.py <vault> <out> [copies]   # 15 copies of a 685-note vault = ~10k
"""
import re, shutil, sys
from pathlib import Path

src, out = Path(sys.argv[1]), Path(sys.argv[2])
copies = int(sys.argv[3]) if len(sys.argv) > 3 else 15
docs = src / "docs" if (src / "docs").is_dir() else src
if out.exists():
    shutil.rmtree(out)
for d in (".types", ".lorewright", "maps"):
    if (src / d).is_dir():
        shutil.copytree(src / d, out / d)
notes = [p for p in docs.rglob("*.md") if not any(part.startswith(".") for part in p.relative_to(docs).parts)]
names = {p.stem.lower() for p in notes}
link = re.compile(r"\[\[([^\]|#\\]+)")
for k in range(copies):
    def ren(m):
        t = m.group(1).strip()
        return f"[[{t} {k}" if t.lower() in names else m.group(0)
    for p in notes:
        rel = p.relative_to(docs)
        dest = out / "docs" / f"copy{k}" / rel.parent / f"{p.stem} {k}.md"
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(link.sub(ren, p.read_text(encoding="utf-8", errors="replace")), encoding="utf-8")
print(f"{len(notes) * copies} notes in {out}")
