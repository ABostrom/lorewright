# lwbench: how well, and how cheaply, tools answer questions about a knowledge base

A benchmark for linked-notes knowledge bases (an Obsidian-style vault of Markdown notes with typed
frontmatter). It asks the questions an agent or a person asks of such a vault (what does this
note say, who links here, how are these two connected, what is near this, which notes match,
what is still unwritten, where is this named without a link, where is this phrase) and measures
two things for each way of answering:

- **accuracy**: precision, recall and F1 against answers known in advance;
- **cost**: the commands run and the tokens an agent would have to read, plus wall time.

It is not about any one kind of knowledge. Vaults are generated from profiles: a game world
(`fantasy-wiki`), an engineering wiki of areas, modules, services, APIs and decisions
(`code-docs`), and a company wiki of people, teams, projects, meetings and documents
(`team-wiki`). Tasks are defined on the link graph, so every task runs on every profile.

A second suite times Lorewright's commands and measures their peak memory as vaults grow.

## Latest results (21 Dec 2026)

Full report with charts and tables: [results/2026-12-21/REPORT.md](results/2026-12-21/REPORT.md).
27 generated vaults (3 kinds x 200, 1,000 and 5,000 notes x 3 seeds), 1,107 tasks per arm,
tokens counted with o200k_base.

- **Accuracy.** Lorewright answered all 1,107 tasks exactly. Careful grep: mean F1 0.955 (it
  runs out of its 400-command budget finding how two notes connect on bigger vaults). Hurried
  grep: 0.897 (link case, a link and a plain mention on one line, unwritten-note lists).
- **Cost.** Per task, careful grep read a median 3.8x the tokens (95% CI 3.5x to 4.1x, Wilcoxon
  p < 0.0001) and, in total, 22x the tokens and 31x the commands. Multi-hop questions: 16x per
  task; two-field filters 71x; paths between two notes 221x. The gap holds from 200 to 5,000 notes
  and across all three kinds of knowledge base (3.7x to 4.0x).
- **Budget (E5).** Given 1,600 commands, careful grep finds every path at 1,000 notes but only 9
  of 15 at 5,000, after about 72k tokens; Lorewright answers each in one command of about 90
  tokens (`experiments/budget.py`, results in `budget.jsonl`).
- **Where grep is cheaper.** When only names are needed (`refs`, `find`, `missing`), `grep -l`
  prints less than Lorewright, which shows the sentence, line or sources with each hit (#192).
- **Speed.** Most commands answer in under 0.1 s at 5,000 notes and about 0.3 s at 20,000, each a
  fresh process that reads the whole vault. The graph commands (`refs`, `around`, `chains`) take
  about 2.5x as long and 3.7x the memory at 20,000 notes (#193).
- **Bug found and fixed:** `mentions` counted a short name inside a longer note's name ("Vel" in
  "Vel Harrow"); fixed in #191 before the final run.

## Running it

Needs Python 3.10+ (standard library only) and a Lorewright CLI: this workspace's build
(`cargo build --release -p lorewright`), or any `lorewright` named by `$LOREWRIGHT`.

```sh
cd bench
python3 -m lwbench quick                       # small check, ~10 s; fails if Lorewright is wrong
python3 -m lwbench run  --out results/mine     # accuracy and cost: 3 profiles x 200/1000/5000 x 3 seeds
python3 -m lwbench perf --out results/mine     # speed and memory at 200/1000/5000/20000 notes
python3 -m lwbench report results/mine         # REPORT.md and SVG charts
python3 -m unittest discover -s tests -t .     # the suite's own tests (CI runs these)
```

`run` takes `--profiles`, `--sizes`, `--seeds`, `--per-family` and `--arms`; `perf` takes
`--profiles`, `--sizes` and `--repeat`.

Tokens are counted with the `o200k_base` encoding: Python's `tiktoken` if it can load the
encoding, else Node's `gpt-tokenizer` (`npm install` in this folder), else characters / 4. The
report says which. Peak memory needs a C compiler (a 20-line launcher is built on the fly, because
a process forked from Python counts Python's own memory as its high-water mark).

## How it works

| Module | What it does |
|---|---|
| `lwbench/profiles.py` | the kinds of knowledge base: note kinds, link fields (with inverses), names and sentences |
| `lwbench/worldgen.py` | builds a seeded vault as a graph, writes it as notes and `.types/`, and writes `truth.json` from the graph |
| `lwbench/tasks.py` | nine task families in three levels, each instance carrying its true answer |
| `lwbench/arms.py` | the ways of answering: `lorewright`, careful `grep`, hurried `naive-grep` |
| `lwbench/score.py` | precision / recall / F1, and token counting |
| `lwbench/stats.py` | medians, bootstrap CIs, Wilcoxon signed-rank, log-log slopes (no dependencies) |
| `lwbench/run.py`, `perf.py`, `report.py`, `svg.py` | the runs, the report and its charts |

**The truth is never read back from the vault.** The generator decides the graph first and writes
the answers from it, so no tool under test marks its own homework. The tests check that the truth
and the written notes agree, with an independent reader.

**Traps real vaults have are planted on purpose:** links in another case (`[[ledger core]]`),
links with display text or an alias (`[[Name|alias]]`), names inside longer names, names said in
prose without a link (sometimes on a line that also links them), links to notes nobody has
written, and hub notes much of the vault links to. A bare `[[Alias]]` is an unwritten note in
Obsidian and in Lorewright (Obsidian writes `[[Name|Alias]]`), and the generator follows that.

**Task families:**

| Level | Family | The question |
|---|---|---|
| simple | lookup | the values of one field on one note |
| simple | refs | every note that links to this one |
| simple | filter | notes of a kind whose field A is x and whose list field B holds y |
| simple | phrase | every note holding a phrase |
| multi-hop | path | how many links apart two notes are (either direction) |
| multi-hop | neighbourhood | every note of a kind within two field links |
| multi-hop | ancestors | parents and grandparents along one field |
| vault-wide | missing | every link target with no note |
| vault-wide | unlinked | every note naming this one in prose without linking it |

**Arms answer from tool output alone, with perfect reasoning.** The benchmark measures what each
tool lets an agent find and what it costs to read, not how well a model reasons. Each arm keeps
every command and its full output; that transcript is what gets counted. `examples.md` in a
results folder shows one transcript per family per arm.

- `grep`: find, grep and cat used well: case-insensitive where links are, `-l` where only names
  are needed, links cut out before looking for plain mentions, at most 400 commands per task
  (an agent with no graph tool walks links one note at a time).
- `naive-grep`: the same with a hurried first try's shortcuts (exact case; a line that links a
  note and also names it counts as linked).
- `lorewright`: the CLI with `--json` (wordier than its text output, so its cost is, if anything,
  overstated).

**Statistics:** each task is a pair (same vault, same question, two arms). Cost ratios are per
task, summarised by the median with a 95% percentile bootstrap CI, and tested with a two-sided
Wilcoxon signed-rank test on log tokens. F1 is reported as a mean with a bootstrap CI.

## Limits, and what comes next

- No live model in the loop. The next layer gives fresh agents the same tasks, with and without
  Lorewright, and scores their answers and token use.
- Generated prose is plainer than real writing, so `unlinked` and `phrase` are easier here than in
  a real vault.
- One machine per run; times include process start-up (that is what an agent pays per call).

Prior work this borrows from: set-F1 scoring and paired tests from grep-vs-graph-vs-LSP agent
studies on code, and token counting with a fixed tokenizer from token-consumption benchmarks.
