# The gaps filled, 23 Dec 2026

What was missing from the comparison: methods that had not been run on every set, the time and memory of all of them, and
vaults of real notes. No answer here replaces one in [2026-12-23](../2026-12-23/HARD.md), except talon's (see below).

| File | What it is |
|---|---|
| `hard.jsonl`, `fresh.jsonl`, `standard.jsonl` | talon, obsidiantools and a script that calls Lorewright on the hard set, the 30 fresh vaults (seeds 4 to 6) and the standard set; literal grep on the fresh vaults too |
| `speed.jsonl` | seconds and peak memory of every method, by question (`experiments/speed.py`), with nothing else running |
| `public-vaults.json` | six public vaults: how often each form in the hard set occurs, and how many notes each method got right on "what links here" (`experiments/real_vaults.py`). Counts only, no text. `meta.json` names the commits |
| `cd-*.svg`, `hard-by-group.svg` | the paper's figures, drawn by `paper/build.py` |

**talon.** Its rows in 2026-12-22 and 2026-12-23 came from a harness with a fault: it said talon had no command for unlinked
mentions, and `talon inspect graph` lists them. It also asked some questions in a way that hid right answers (names shown as
`Name|words`, names that hold a pattern's marks). The paper uses the rows here.

**The ranking test.** `REPORT.md` in 2026-12-23 ranks Lorewright twice, treats each resample as a problem of its own, and leaves
the Friedman statistic uncorrected for ties. `lwbench/ranks.py` now corrects all three, and the paper uses the corrected test.

**The judge of the public vaults** is `lwbench/reference.py`'s reader, with a CommonMark parser to find code. It first got
Markdown links with `../` in them wrong, which its disagreement with Lorewright on one vault brought to light; it was corrected and
every vault run again. On KaaS we read each of the 39 disagreements in a sample of 700 notes, and each time the judge was right.
They come from three faults in Lorewright, listed in the paper (Section 6.5).
