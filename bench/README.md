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
(`code-docs`), a company wiki of people, teams, projects, meetings and documents
(`team-wiki`), a research group's notes on papers, authors, venues, concepts and datasets
(`research-notes`), and a product and support knowledge base of features, releases, issues and
customers (`product-support`). Tasks are defined on the link graph, so every task runs on every
profile.

## The Linked Notes Archive

The datasets are fixed and named, so any method can be
compared on the same problems: 5 profiles x 3 sizes (200, 1,000 and 5,000 notes) = 15 datasets
(`FantasyWiki200` ... `ProductSupport5000`), each with 3 resamples, 41 questions per resample.
`python3 -m lwbench archive --out <dir>` builds them byte for byte; [archive/MANIFEST.tsv](archive/MANIFEST.tsv)
holds each one's checksum. Each resample has the vault, `truth.json` and `questions.jsonl` (family,
level, arguments, a plain-English question and the exact answer). Methods are compared over
problems (a dataset resample x a task family) by average rank, the Friedman and Nemenyi tests and
critical difference diagrams.

The archive has two more parts, built by the same command: the **hard set** (30 vaults, 2,940 questions, nearly
all with a trap: odd ways to write a link, links inside code, names that collide, loops, questions
whose answer is none) and **cases** written by hand. [archive/README.md](archive/README.md) says how to run your
own tool on any of it and how to add a case.

The write-up is [paper/paper.md](paper/paper.md); `python3 paper/build.py results/<date>` fills its
numbers from a results folder and writes the site in `paper/site/`.

## Search by meaning on public question sets

`python3 -m lwbench meaning` (lwbench/meaning.py) turns six public question sets (SciFact, NFCorpus,
ArguAna, SciDocs and FiQA from BEIR, and HotpotQA with its paragraph links kept) into vaults and
compares search by meaning, ranked `find`, their fusion, search followed by links, grep, talon
(hybrid, on a local model server: `python3 -m lwbench.sidecar`) and a bge-small reference. Results:
[results/2026-12-22-meaning/MEANING.md](results/2026-12-22-meaning/MEANING.md); paper Section 7.
The sets are fetched from Hugging Face, not kept here (see each set's licence).

A second suite times Lorewright's commands and measures their peak memory as vaults grow.

## Latest results

[results/2026-12-23](results/2026-12-23/REPORT.md), Lorewright 2.0.10-pre.156; the two outside tools are in
[2026-12-23-gaps](results/2026-12-23-gaps/README.md):

| method | standard set: mean F1 | median tokens per question | hard set: exactly right |
|---|---|---|---|
| Lorewright (text) | 1.000 | 85 | 83% |
| saved script (written once, 1,100 tokens) | 1.000 | 28 | 64% |
| one-off script | 1.000 | 103 | 66% |
| link-aware grep | 0.953 | 346 | 69% |
| literal grep | 0.898 | 358 | 62% |
| talon | 0.810 | 388 | 55% |
| obsidiantools (8 of 9 families) | 0.644 | 113 | 39% |

On tidy notes a correct script is as accurate as Lorewright, and one that is kept costs less to read.
On the hard set nothing is close to perfect: Lorewright gets 9 of the 57 traps wrong every time
([HARD.md](results/2026-12-23/HARD.md)), and almost no wrong answer from any method came with a warning.

Those scripts were written before the set was run. Revised with the results in hand, the saved script
reaches 81% (only its reading of links changed, 6 more lines) and 96% (93 lines, with PyYAML):
[HARD-revised.md](results/2026-12-23/HARD-revised.md), paper Section 6.3.

Lorewright 2.0.17-pre.163, repaired with the list of faults in hand, answers all 2,940, and all of 30 fresh
vaults with the same kinds of trap. That is a repair check, not a fresh score:
[2026-12-23-repair](results/2026-12-23-repair/README.md), paper Section 6.4. Its shorter answers since then are in
[2026-12-23-short](results/2026-12-23-short/README.md).

On "what links here" in six public vaults of real notes, that build is right for every note asked about in five and
for 93% in the sixth, where it met three faults the hard set had missed. The scripts and grep range from 0% to 100%, by
vault: [2026-12-23-gaps](results/2026-12-23-gaps/README.md), paper Section 6.5.

## Running it

Needs Python 3.10+ (standard library only) and a Lorewright CLI: this workspace's build
(`cargo build --release -p lorewright`), or any `lorewright` named by `$LOREWRIGHT`.

```sh
cd bench
python3 -m lwbench quick                       # small check, ~10 s; fails if Lorewright is wrong
python3 -m lwbench run  --out results/mine     # accuracy and cost: 5 profiles x 200/1000/5000 x 3 seeds
python3 -m lwbench perf --out results/mine     # speed and memory at 200/1000/5000/20000 notes
python3 -m lwbench report results/mine         # REPORT.md and SVG charts
python3 -m lwbench archive --out data          # every vault of the archive, with questions and answers
python3 -m lwbench try --data data --only Hard --methods lorewright-text,one-off,grep   # the hard set
python3 experiments/speed.py speed.jsonl       # seconds and memory of every method
python3 experiments/real_vaults.py out.json "Name=/path/to/notes"   # your own vault: counts only, nothing of its text
python3 -m unittest discover -s tests -t .     # the suite's own tests (CI runs these; needs PyYAML)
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
| `lwbench/arms.py` | the ways of answering: `lorewright`, link-aware `grep`, literal `naive-grep`, `one-off` scripts, a `saved-script` (`vault_helper.py`), `talon`, `obsidiantools`, a script that calls Lorewright |
| `lwbench/hard.py`, `reference.py` | the hard set, and a second reader that checks its answers (needs PyYAML) |
| `lwbench/archive.py`, `trial.py` | builds the archive; runs methods, or your own tool, on it and scores answers |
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

- `grep` (link-aware grep in the paper): find, grep and cat, allowing for the ways a link can be
  written: links in any case, link targets and file names compared in lower case, links cut out of
  a line before looking for plain mentions. At most 400 commands per task (an agent with no graph
  tool walks links one note at a time).
- `naive-grep` (literal grep): the same without those three allowances. It differs only on `refs`,
  `missing` and `unlinked`; on the other six families it runs the same commands.
- `one-off`: one script per question, paid for each time: a single pipeline where that will do, else a Python
  program that reads every link in one pass.
- `saved-script`: one helper file that answers every family, written once; its text is a one-time cost.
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
