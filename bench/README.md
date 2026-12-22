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

The datasets are fixed and named, like the UCR/UEA time series archives, so any method can be
compared on the same problems: 5 profiles x 3 sizes (200, 1,000 and 5,000 notes) = 15 datasets
(`FantasyWiki200` ... `ProductSupport5000`), each with 3 resamples, 41 questions per resample.
`python3 -m lwbench archive --out <dir>` builds them byte for byte; [archive/MANIFEST.tsv](archive/MANIFEST.tsv)
holds each one's checksum. Each resample has the vault, `truth.json` and `questions.jsonl` (family,
level, arguments, a plain-English question and the exact answer). Methods are compared over
problems (a dataset resample x a task family) by average rank, the Friedman and Nemenyi tests and
critical difference diagrams.

The write-up is [paper/paper.md](paper/paper.md); `python3 paper/build.py results/<date>` fills its
numbers from a results folder and writes the site in `paper/site/`.

## Search by meaning on public question sets

`python3 -m lwbench meaning` (lwbench/meaning.py) turns six public question sets (SciFact, NFCorpus,
ArguAna, SciDocs and FiQA from BEIR, and HotpotQA with its paragraph links kept) into vaults and
compares search by meaning, ranked `find`, their fusion, search followed by links, grep, talon
(hybrid, on a local model server: `python3 -m lwbench.sidecar`) and a bge-small reference. Results:
[results/2026-12-22-meaning/MEANING.md](results/2026-12-22-meaning/MEANING.md); paper Section 6.
The sets are fetched from Hugging Face, not kept here (see each set's licence).

A second suite times Lorewright's commands and measures their peak memory as vaults grow.

## Latest results (22 Dec 2026)

Full report: [results/2026-12-22/REPORT.md](results/2026-12-22/REPORT.md); write-up:
[paper/paper.md](paper/paper.md). 15 datasets x 3 resamples = 45 vaults, 405 problems, 1,833
questions per method, tokens counted with o200k_base.

- **Accuracy.** Lorewright answered every question exactly. Link-aware grep: mean F1 0.953, all of
  its misses but three from running out of its 400-command budget on `path` in bigger vaults.
  Literal grep: 0.898 (it also loses links written in another case, and mentions on a line that
  links the note). Ranked
  over problems, Lorewright and link-aware grep are not significantly different on accuracy; both
  beat literal grep (Friedman, Nemenyi, alpha 0.05).
- **Cost.** Lorewright (text) ranks first, significantly cheaper than every other method. Per
  question link-aware grep read a median 3.8x the tokens (95% CI 3.6x to 4.0x, Wilcoxon p < 0.0001),
  24x in total, with 30x the commands. Multi-hop questions about 20x, paths 178x, two-field
  filters 72x; grep is cheaper when only names are wanted (`refs`, `phrase`, `missing`, #192).
- **Budget.** Given 1,600 commands link-aware grep finds every path at 1,000 notes but only 16 of 25
  at 5,000, after about 93k tokens; Lorewright answers each in one command of about 90 tokens.
- **Speed.** Every command grows more slowly than the vault; all but `chains` (1.1 s) answer in
  under a second at 20,000 notes. Graph commands use about four times the memory (#193).
- **Defects found by the archive:** `mentions` counted names inside longer names (#191), and links
  to names with a dot (`[[v1.2.0]]`) did not resolve (#247).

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
| `lwbench/arms.py` | the ways of answering: `lorewright`, link-aware `grep`, literal `naive-grep` |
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
