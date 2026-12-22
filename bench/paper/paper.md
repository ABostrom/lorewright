# The Linked Notes Archive: an experimental evaluation of search methods for LLM agents

{{author}}

## Abstract

Coding agents such as Claude Code work through a shell. To find something in a knowledge base kept as linked Markdown notes (a game world, an engineering wiki, a team handbook, research notes) they call the command-line tools that are installed: almost always `grep`, `find` and `cat`, and sometimes a vault tool added for the purpose. There is, however, no shared set of problems on which to compare such tools. We address this by introducing the Linked Notes Archive, {{n_datasets}} generated datasets drawn from five kinds of knowledge base at three sizes, each with three resamples, in which every question has an exact answer computed from the generating graph. The research question addressed is whether a tool built from the ground up for agents, one that reads the typed links in the notes, is more accurate and cheaper than the tools an agent has today. The methods are scripted: we measure what each tool returns and what that output costs to read, not how well a model uses it. We compare five command-line methods over {{n_problems_all}} problems ({{n_problems}} that every method can attempt): two forms of text search, an existing agent-oriented vault tool (talon), and two output forms of Lorewright, the tool we built. Lorewright answered every question exactly. Careful text search reached a mean F1 of {{f1_grep}}, hurried text search {{f1_naive}}, and talon {{f1_talon}} on the {{talon_cover}} of questions it has commands for, because its link graph holds only the links in the prose and not those in typed fields. Ranked over problems, Lorewright is significantly cheaper than every other method (Friedman and Nemenyi tests, alpha 0.05): careful text search read a median of {{ratio_med}} as many tokens per question ({{ratio_ci}}) and talon {{ratio_talon}}. It is not significantly more accurate than careful text search, which is exact on most problems it can finish; its failures are concentrated in questions that follow links through large vaults, where the cost of finding the answer grows with the size of the vault. Running the archive also exposed two defects in Lorewright, both since fixed. The archive, the code and all results are open.

## 1. Introduction

A linked-note knowledge base (often called an Obsidian-style vault) is a folder of Markdown files. Each note has a name, typed fields in a frontmatter block (`province: "[[Ember Peaks]]"`, `depends_on: [[ledger_core]]`) and prose that links to other notes with `[[Name]]`. The links make a graph, but on disk that graph is spread across thousands of small text files.

LLM agents now read and maintain these knowledge bases, and almost all of them use the tools a programmer would: `grep` to find a string, `find` to list files and `cat` to read one. These tools see text, not links. Questions about a single note are easy for them, but questions about relationships are not: which notes link here, how two notes are connected, what lies within two links, or which notes match two fields at once. To answer these the agent has to rebuild the graph one file at a time, and it pays for every file it reads in tokens, time and opportunities to make a mistake.

The alternative is a tool that has already read the graph. Two kinds exist. Some are added to an existing Obsidian vault for agents, such as talon, which indexes the notes for search and follows the links found in the prose. Lorewright, which we built, takes the other route: it is one package, a desktop application and a command line over the same core, designed from the start for performance and for use by agents, with typed links held in a schema and every graph question available as one command. Whether that design is worth it is an empirical question, and it is one that cannot currently be answered well, because there is no shared set of problems on which to compare methods for finding things in linked notes. Existing evaluations of agent memory and retrieval use conversation logs judged by another model, or private note collections whose answers cannot be checked. In time series classification the UCR and UEA archives made it possible to compare many algorithms on the same problems, and to say with some confidence which differences were real. We believe the same approach is needed here.

The research question addressed is whether a search tool that reads the typed links of a knowledge base returns more accurate answers to questions about it, at lower cost to read, than text search. We study the tools themselves, run by script; whether an agent driving them chooses well is a separate question that the archive is built to answer next. We make the following contributions.

- **The Linked Notes Archive.** We define {{n_datasets}} datasets of linked-note knowledge bases from five domains at three sizes, with three resamples each, in which every question has an exact, machine-checkable answer computed from the graph that generated the notes (Section 3). The datasets are rebuilt byte for byte from a seed and published with checksums.
- **Problems.** We define nine task families at three levels of difficulty, from looking up a field to finding every unlinked mention of a note in the whole vault, and generate five instances of each on every dataset resample (Section 3.4).
- **An experimental evaluation.** We compare five command-line methods, two forms of text search, an existing agent-oriented vault tool and two output forms of Lorewright, on accuracy and on cost, using average ranks over problems, the Friedman and Nemenyi tests, pairwise tests and bootstrap intervals (Sections 4 and 5).
- **An analysis of errors.** We classify every wrong answer by cause, and report the two defects in the tool that the archive exposed (Section 6).
- **Open code and data.** The generator, the methods, the evaluation and all raw results are open source.

The remainder of this paper is organised as follows. Section 2 gives the background and related work. Section 3 describes the archive and the problems. Section 4 describes the methods compared and the experimental methodology. Section 5 presents the results and Section 6 the analysis of errors. Section 7 discusses threats to validity, and Section 8 concludes and describes future work.

## 2. Background and related work

### 2.1 Linked-note knowledge bases

We define a vault as a set of notes, each a Markdown file whose name is its file name without the extension. A note may carry a frontmatter block of fields. A field whose value is a link, or a list of links, is a typed link: `parents: ["[[A]]", "[[B]]"]` links the note to A and B through the field `parents`. Links in the prose are untyped. A link target is resolved by name without regard to case, so `[[ledger core]]` and `[[Ledger Core]]` are the same link, and a link may show other words with `[[Name|words]]`. A link to a name with no note is an unwritten note, and a note that names another in its prose without a link has an unlinked mention. A schema (in Lorewright, the `.types/` folder) says which fields each kind of note has and what kind of note each field links to.

### 2.2 Issues with text search

Text search over a vault has four problems that matter for the questions studied here.

1. **Links are not strings.** A case-sensitive search for `[[Name` misses `[[name]]`, and a search for the name misses links that show other words. A careful agent can work around this, but each work-around is something it must know to do.
2. **Relationships need many reads.** Finding how two notes are connected requires a breadth-first search in which every step reads a note and searches for the notes that link back. The number of commands grows with the size of the vault.
3. **Fields need parsing.** Finding notes whose field A is x and whose list field B contains y requires reading every candidate note.
4. **Names occur inside other names.** A search for `Vel` also finds `Vel Harrow`, so lists of mentions need filtering that plain search does not do.

### 2.3 Related work

The closest work measures how much context coding agents spend finding things in source code. A study of [936 agent runs](https://dev.to/neko1313_4/how-much-does-context-cost-an-ai-coding-agent-grep-vs-graph-vs-lsp-measured-across-936-runs-33m8) compares grep, a code graph and a language server, scoring answers by set F1. A [preliminary study on language servers](https://arxiv.org/pdf/2608.13568) proposes a way of measuring whether they save agents tokens, and practitioner reports range from [large savings](https://dev.to/daynablackwell/we-measured-it-lsp-saves-ai-agents-5-34x-tokens-vs-grep-427) to [savings in tool calls that do not carry through to cost](https://dev.to/harrisonsec/i-tested-codegraph-on-hono-the-tool-call-savings-reproduce-the-cost-savings-dont-389p). Source code has a graph defined by the language; in a vault the graph is written by hand, with the inconsistencies that implies.

For agent memory over notes, the IWE project [compared grep with graph tools](https://iwe.md/blog/the-benchmark-that-built-the-tools/) on the LOCOMO conversations, with answers judged by an LLM. [Dziatkovskii (2026)](https://tonydzi.github.io/papers/graph-rag-benchmark.pdf) evaluated one-hop wikilink expansion for retrieval over a private vault of 176,000 files, with relevance judged by LLMs; the corpus is not released. A broader literature compares retrieval-augmented generation with and without graphs ([1](https://arxiv.org/abs/2502.11371), [2](https://arxiv.org/abs/2506.05690), [3](https://arxiv.org/abs/2604.09666)); those systems build their graph from text with a model, whereas here the graph is written by the vault's authors.

Several command-line tools for Obsidian vaults are aimed at agents. talon indexes a vault for lexical and semantic search, reports links and backlinks, and queries frontmatter; obsidian-cli-inspector offers backlinks, forward links and unresolved links; obsidian-graph-query runs graph algorithms through Obsidian's own command line. Others, such as qmd, offer retrieval over Markdown with local embedding models. We know of no comparison of these tools on common problems.

None of these provides a public set of linked-note knowledge bases with exact answers. The design of our evaluation follows the time series classification bake off (Bagnall et al., 2017) and the recommendations of Demšar (2006) for comparing methods over many datasets.

## 3. The Linked Notes Archive

### 3.1 Generating vaults with known answers

Real vaults leave open what the right answer is, so every dataset in the archive is generated. The generator takes a profile, a size and a resample number and builds the knowledge base as a graph first: which notes exist, of which kind, and which note links to which through which field. It then writes the graph as Markdown notes and `.types/` schema files, and computes the true answers from the graph, not from the written files. A test suite checks the other direction: an independent reader parses the written notes and must recover exactly the backlinks, unwritten notes and phrase locations in the truth.

### 3.2 Datasets

The archive has five profiles, each a different kind of knowledge base with its own kinds of note and typed fields (Table 1). Each profile is generated at 200, 1,000 and 5,000 notes, giving {{n_datasets}} datasets named by profile and size (for example `CodeDocs1000`), and each dataset has three resamples drawn with different seeds, giving {{n_vaults}} vaults.

{{table:profiles}}

*Table 1. The five profiles. Shares are of notes at 1,000 notes.*

{{table:datasets}}

*Table 2. The datasets, with notes and resolved links averaged over the three resamples.*

### 3.3 Planted problems

Real vaults are untidy in ways that defeat simple tools, so the generator writes the following on purpose, in fixed proportions. Of links in prose, 45% are plain `[[Name]]`, 15% show other words, 10% show an alias and 8% use another case. One note in ten has an alias. Of mentions in prose, 22% name a note without linking it, and in 15% of linked sentences the name is said again in plain words on the same line. Some notes have names that occur inside the names of others, about 6% of notes link to a note nobody has written, and a few notes are hubs that a large share of the vault links to. Notes whose names contain dots (`v1.2.0`) or other punctuation appear in the product-support profile.

### 3.4 Problems

A task family is a kind of question defined on the graph alone, so every family runs unchanged on every profile (Table 3). On each dataset resample we draw five instances of each family with a fixed seed (one instance of `missing`, which has a single answer per vault), giving 41 questions per resample, or 39 on the smallest research and product datasets, where too few notes qualify for two of the families, and {{n_questions}} in all. A problem is one dataset resample and one task family, giving {{n_problems_all}} problems.

{{table:families}}

*Table 3. Task families. Simple questions concern one note or one search; multi-hop questions follow links; vault-wide questions have one answer for the whole vault.*

## 4. Experimental methodology

### 4.1 Methods compared

Each method answers from the output of real shell commands run in the vault, and every command and every byte it printed is kept. The answer is then extracted from that output by code, without error. This separates what each tool lets an agent find, and what it costs to read, from how well a particular model reasons with it.

- **Careful grep.** `find`, `grep` and `cat` used as a skilled agent would use them: case-insensitive patterns where links are case-insensitive, `grep -l` when only file names are needed, links removed from a line before looking for plain mentions, and link targets and file names compared in lower case. Questions that follow links are answered by breadth-first search one note at a time, with a budget of 400 commands per question.
- **Hurried grep.** The same, with the shortcuts of a quick first attempt: exact-case patterns, and a line that links a note and also names it treated as linked.
- **Lorewright (text).** One or two Lorewright commands per question (`get`, `refs`, `chains`, `around`, `query`, `missing`, `mentions`, `find`), costed on their plain-text output. The answer is parsed from the same command's JSON output, which is not counted.
- **Lorewright (JSON).** The same commands costed on their JSON output, which is longer, as an upper bound on Lorewright's cost.
- **talon.** An open-source vault command line built for agents (talon 0.4.6, MIT licence), used as its own agent guide says: `read` for a note's links and backlinks, `related` for the notes around one, `meta` for frontmatter queries, `inspect` for broken links and full-text `search` for phrases, all with its compact `--agent` output except `read`, whose link lists are only in its `--json` output. Path questions are answered by breadth-first search over `read`, with the same budget of 400 commands as grep. Each vault is indexed once before its questions, and the indexing is not counted. talon has no command for unlinked mentions, so it is scored only on the other eight families.

**Scope.** We compare tools that an agent runs as commands on the notes as files, with nothing else running: no embedding model, model server or database service. This is how coding agents work on a desktop, and it is the setting Lorewright was built for. talon is therefore run in its lexical mode (`--fast`). Methods based on embeddings are outside the scope of this study.

We tried a second existing tool, obsidian-cli-inspector (version 1.0.3), but it resolved no links in any vault, including a three-note test vault, so it could not be compared fairly and is left out.

### 4.2 Measures

Accuracy is the precision, recall and F1 of the answer set against the true set, comparing names without regard to case; a numeric answer scores 1 if exact and 0 otherwise, and a method that fails or exhausts its budget scores 0. Cost is the number of tokens in every command and its output, counted with the o200k_base encoding, and the number of commands, since each is a round trip for an agent. We also record wall time.

### 4.3 Comparing methods over problems

We follow Demšar (2006). For each problem, a method's accuracy is its mean F1 and its cost its median tokens over that problem's questions. Methods are ranked on each problem (rank 1 is best, and tied methods share the mean of their ranks), and the average ranks are compared with the Friedman test. Where the null hypothesis of equal ranks is rejected, the Nemenyi post-hoc test finds which pairs differ: two methods are significantly different at alpha 0.05 if their average ranks differ by more than the critical difference (CD). Results are shown as critical difference diagrams, in which methods joined by a bar are not significantly different.

A method with no command for a task family (here, talon for `unlinked`) is left off that family's problems, as a classifier that cannot take a dataset's kind of data is left off that dataset, and the ranks are taken over the problems every method can attempt. Its coverage is reported beside its accuracy.

Ranks discard the size of a difference, so we also compare Lorewright (text) and careful grep directly. Each question is a pair (same vault, same question, two methods). Cost ratios are taken per question and summarised by the median with a 95% percentile bootstrap interval (2,000 resamples) and the geometric mean, and tested with a two-sided Wilcoxon signed-rank test on log tokens. We report wins, draws and losses over problems and a pairwise scatter plot of cost.

### 4.4 Further experiments

Two further experiments examine particular findings. In the first, careful grep is re-run on the path questions of the 1,000- and 5,000-note datasets (resample 1) with budgets of 100, 400 and 1,600 commands, to measure how much of its error is a matter of budget. In the second, each Lorewright command is timed as a fresh process on vaults of 200 to 20,000 notes, five runs each, with peak memory recorded.

All experiments were run on one machine ({{machine}}) with Lorewright {{lw_version}}.

## 5. Results

### 5.1 Accuracy

{{table:headline}}

*Table 4. Accuracy and cost of each method over all {{n_questions}} questions.*

Lorewright answered every question exactly in both forms. Careful grep was exact on every question in seven of the nine families; its errors are in `path`, where every miss came from exhausting its command budget on the larger vaults, and in a handful of `unlinked` questions where a short note name occurs inside a longer one. Hurried grep also loses on `refs`, `missing` and `unlinked`, the families in which the spelling of a link matters.

Ranked over problems, however, Lorewright is not significantly more accurate than careful grep (Figure 1). Both are exact on most problems, so they tie and share the mean rank; Lorewright wins on {{wdl_acc_w}} problems, draws on {{wdl_acc_d}} and loses on {{wdl_acc_l}}. Both Lorewright forms and careful grep are significantly more accurate than hurried grep.

talon is exact on the questions that its `meta` command answers (field lookups, filters and ancestors), on phrases and on unwritten notes, but not on questions about links. Its link graph is built from the links in the prose; a typed link in a field (`leadership: "[[Name]]"`) is visible to `meta` but not to `read`, `related` or its backlinks. It therefore under-reports who links to a note and what lies around it. Against Lorewright it wins on {{wdlt_acc_l}} problems, draws on {{wdlt_acc_d}} and loses on {{wdlt_acc_w}}.

![Figure 1](cd-accuracy.svg)

*Figure 1. Critical difference diagram of accuracy (mean F1) over {{n_problems}} problems.*

### 5.2 Cost

{{table:ranks}}

*Table 5. Average ranks over problems, with the Friedman statistic, the Iman-Davenport F statistic and the critical difference for the Nemenyi test.*

On cost the methods separate clearly (Figure 2). Lorewright (text) is ranked first and is significantly cheaper than every other method. Even costed on its longer JSON output, Lorewright is significantly cheaper than both forms of grep, and the two forms of grep are not significantly different from each other.

![Figure 2](cd-cost.svg)

*Figure 2. Critical difference diagram of cost (median tokens read) over {{n_problems}} problems.*

Per question, careful grep read a median of {{ratio_med}} the tokens Lorewright (text) read ({{ratio_ci}}; geometric mean {{ratio_geo}}; Wilcoxon p {{ratio_p}}; n = {{n_questions}}). Over all questions careful grep read {{tok_grep}} tokens against {{tok_lw}}, {{ratio_total}} as many, and ran {{calls_grep}} commands against {{calls_lw}}. Over problems Lorewright wins on {{wdl_cost_w}}, draws on {{wdl_cost_d}} and loses on {{wdl_cost_l}}. talon read a median of {{ratio_talon}} the tokens Lorewright (text) read per question ({{ratio_talon_ci}}), and Lorewright was cheaper on {{wdlt_cost_w}} problems, drew on {{wdlt_cost_d}} and was dearer on {{wdlt_cost_l}}. Much of talon's cost is in following links, where each step reads a whole note to get its link lists, and in `missing`, where its broken-link report comes with every other vault check. Figure 3 shows where the losses are: on simple and vault-wide problems the two methods are close, and grep is sometimes cheaper, while on multi-hop problems Lorewright reads one to three orders of magnitude less.

![Figure 3](pairwise-cost.svg)

*Figure 3. Median tokens read per problem by Lorewright (text) against careful grep. Points below the diagonal are problems on which Lorewright read less.*

### 5.3 By level and task family

{{table:levels}}

*Table 6. Median tokens per question and mean F1 by level.*

{{table:family}}

*Table 7. Median tokens per question by task family, with the per-question ratio of careful grep to Lorewright (text).*

![Figure 4](tokens-by-family.svg)

*Figure 4. Median tokens read per question by task family and method (log scale; whiskers are 95% bootstrap intervals).*

The difference in cost depends on the kind of question. It is about twofold for single-note and vault-wide questions and more than an order of magnitude for questions that follow links. Text search is cheaper on three families, `refs`, `phrase` and `missing`, in which the answer is a list of names: `grep -l` prints a bare list of files, while Lorewright prints the line or field in which each hit occurs.

### 5.4 Effect of vault size

{{table:size}}

*Table 8. Per-question cost ratio by level, and mean F1, by vault size.*

![Figure 5](ratio-by-size.svg)

*Figure 5. Per-question cost ratio of careful grep to Lorewright (text) by vault size and level.*

The cost ratio holds or grows with vault size, and careful grep's accuracy falls as vaults grow while Lorewright's does not. Lorewright's cost per question is flat across sizes for every family whose answer does not itself grow with the vault. For `path`, careful grep's median cost rises from {{path_200}} tokens at 200 notes to {{path_5000}} at 5,000 (log-log slope {{path_slope}}), and its accuracy on `path` falls from {{path_f1_200}} to {{path_f1_1000}} to {{path_f1_5000}}.

### 5.5 Effect of domain

{{table:profile}}

*Table 9. Mean F1 and per-question cost ratio by profile.*

The results are consistent across the five kinds of knowledge base.

### 5.6 Command budget

{{table:budget}}

*Table 10. Careful grep on path questions with budgets of 100, 400 and 1,600 commands ({{budget_n}} questions per row). Tokens are characters divided by four.*

![Figure 6](budget.svg)

*Figure 6. Careful grep's mean F1 on path questions against its command budget.*

Given enough commands, careful grep finds the path: at 1,000 notes every question is answered once the budget reaches 1,600. At 5,000 notes even 1,600 commands answer only {{budget_5000_1600}}. Lorewright answers every one of these questions with one command of about 100 tokens. The errors of careful grep on `path` are therefore errors of cost rather than of method, and recovering them costs two to three orders of magnitude more reading.

### 5.7 Runtime and memory

{{table:perf}}

*Table 11. Median wall time per Lorewright command as a fresh process, by vault size, with the fitted log-log scaling exponent and peak memory at 20,000 notes.*

![Figure 7](latency.svg)

*Figure 7. Lorewright command time against vault size.*

![Figure 8](memory.svg)

*Figure 8. Lorewright peak memory against vault size.*

Every command grows more slowly than the vault (all exponents are below 1), and every command except `chains` completes in under a second at 20,000 notes. The graph commands (`refs`, `around`, `chains`) take two to four times as long as the others at 20,000 notes and about four times the memory; we believe this is because the link index stores the fields of each pair of notes three times. A single `grep -r` pass is faster than any Lorewright command, but the multi-hop questions in Section 5.2 needed a median of {{grep_multihop_calls}} commands each.

## 6. Analysis of errors

Table 12 lists every wrong answer by method and family. We classified them by cause from their precision, recall and command counts, and by reading a sample of transcripts from each row.

{{table:errors}}

*Table 12. Wrong answers by method and family, with mean precision and recall of the wrong answers.*

The errors fall into five causes. Careful and hurried grep exhaust their budget on `path` in the larger vaults. Hurried grep misses links spelt in another case or with other words, which costs it recall on `refs` and precision on `missing`, where `[[name]]` and `[[Name#Section]]` are listed as unwritten notes. Hurried grep also discards mentions on lines that also hold a link and counts a short name found inside a longer one, which costs it on `unlinked`. Careful grep's few errors outside `path` are on `unlinked` questions where the note's name is a word inside other notes' names. talon's errors are of one cause: typed links in fields are missing from its link graph, so its `refs` and `neighbourhood` answers have low recall, and the notes it finds around a note include prose neighbours that the question excludes. Its `path` answers are often wrong for the same reason: without the links in fields, the shortest route through the prose is longer than the true one, or the search runs out of budget, as it did on 48 of 225 questions, since each step reads a whole note. The errors of the hurried method are not random: they are the problems planted by the generator, and they match those found when the methods were first tried on a real vault.

The archive also exposed two defects in Lorewright. On the first run, its `mentions` command counted a name said inside a longer note's name (`Vel` inside `Vel Harrow`) as a mention. When the product-support profile was added, Lorewright failed to resolve links to notes whose names contain a dot (`[[v1.2.0]]`), treating the part after the last dot as a file extension. Both were fixed before the results reported here, and each now has a regression test. A defect in the careful grep method was found the same way: it located notes with a case-sensitive `find`, so a link written in lower case ended its search. This was corrected, and every result in this paper comes from the corrected method.

## 7. Threats to validity

**No model in the loop.** The methods are scripted, and answers are extracted from tool output by code. The results measure what each tool lets an agent find and what it must read to find it, not what a particular LLM would do. A live agent may choose worse commands, read more than it needs, or misread long output.

**The baselines are ours.** We wrote both text search methods, as well as Lorewright, and the scripts that drive every method. We have tried to make careful grep as good as a skilled agent would be, and corrected it when the archive showed a flaw, but a better text search method is possible: one could, for example, write an `awk` program that builds the link graph in one pass. Such a program would be a graph tool written in `awk`, which is in a sense the point. talon is not ours; we used it as its own agent guide directs, and a different use of its commands might do better on some families, though none can reach the typed links its graph leaves out.

**talon ran in its lexical mode.** talon was run without its embedding search, reranking or query expansion, which need a model server. Its scores are therefore not its full capability on questions about wording. They would not change on questions about links: its link graph, which embedding search does not alter, leaves out typed links.

**Every question has an exact answer.** The archive asks only questions with one correct set of names or one number, which favours exact tools. It has no fuzzy or paraphrased questions ("which notes are about the war in the north?"), where embedding search should do best.

**Generated data.** Generated notes are more regular than real ones, and the prose is plainer. This probably makes `unlinked` and `phrase` easier for text search than they would be in practice. The planted problems were chosen from those seen in a real vault, and the proportions were set by hand.

**The tool was built by the authors.** Lorewright and the archive come from the same authors. To limit the effect of this, the archive's truth is computed from the generator's graph and never from Lorewright, and the archive is open for others to add methods.

**Statistics.** Questions within a vault are not independent. The rank-based comparison treats problems, not questions, as the unit of comparison, which is more conservative, and both analyses agree in direction.

**Hardware.** Times and memory come from one machine and include process start-up.

## 8. Conclusions and future work

We have introduced the Linked Notes Archive, {{n_datasets}} datasets of generated linked-note knowledge bases with exact answers, and used it to compare five command-line methods an agent might use. Over {{n_problems}} problems, Lorewright, a tool built from the ground up for agents, was significantly cheaper than text search and than an existing agent-oriented vault tool, and was exact on every question. The existing tool's weakness was structural rather than one of speed: by building its graph from prose links only, it cannot see the typed links that carry most of a vault's structure. It was not significantly more accurate than careful text search when ranked over problems, because careful text search is exact on most problems it can finish. The difference lies in what it costs to finish: on questions that follow links, careful text search reads one to three orders of magnitude more, and its cost grows with the size of the vault until it runs out of budget. Text search remains the cheaper choice when only a list of names is wanted.

The most important piece of future work is to put an LLM in the loop: to give agents the same questions with and without the graph-aware tool, let them choose their own commands, and score their answers against the archive. The archive was built for this, and its questions are already worded in plain English. We also intend to add a second version of the archive with fuzzy and paraphrased questions, scored against hand-checked answers, on which methods with embedding search can be compared fairly; to add further command-line tools as they appear; to add further profiles and larger sizes to the archive; to include real vaults with hand-checked answers; and to add question families about time and about what different notes claim. Finally, the results suggest two improvements to Lorewright itself: an output that lists only names, and a smaller link index.

## Appendix A. Using the archive and reproducing the results

The generator, the methods, the evaluation and the raw results are in the Lorewright repository under [bench/](https://github.com/ABostrom/lorewright/tree/main/bench). The datasets are rebuilt from the generator, and `bench/archive/MANIFEST.tsv` records a checksum of every dataset resample so that a copy can be checked.

```
cd bench
python3 -m lwbench archive --out archive-data      # the 45 dataset resamples, with questions and answers
npm install                                        # optional: exact o200k token counts
python3 -m lwbench run  --out results/mine         # Sections 5.1 to 5.5
python3 experiments/budget.py results/mine/budget.jsonl    # Section 5.6
python3 -m lwbench perf --out results/mine         # Section 5.7
python3 -m lwbench report results/mine             # tables and figures
```

Each dataset resample holds the vault, `truth.json` and `questions.jsonl`, in which every line has the question's family, level, arguments, a plain-English wording and the answer. A new method needs only to answer the questions; its answers can then be scored and ranked with the others.

## References

- Bagnall, A., Lines, J., Bostrom, A., Large, J. and Keogh, E. (2017). The great time series classification bake off: a review and experimental evaluation of recent algorithmic advances. *Data Mining and Knowledge Discovery*, 31(3), 606–660.
- Demšar, J. (2006). Statistical comparisons of classifiers over multiple data sets. *Journal of Machine Learning Research*, 7, 1–30.
- Dau, H. A., Bagnall, A., Kamgar, K., Yeh, C.-C. M., Zhu, Y., Gharghabi, S., Ratanamahatana, C. A. and Keogh, E. (2019). The UCR time series archive. *IEEE/CAA Journal of Automatica Sinica*, 6(6), 1293–1305.
- Dziatkovskii, A. (2026). When does graph expansion help personal-corpus retrieval? A query-class-stratified evaluation over human-curated wikilink graphs.
