---
layout: default
title: "The Linked Notes Archive: do command-line tools give the right answer about linked notes?"
---

# The Linked Notes Archive: do command-line tools give the right answer about linked notes?

Aaron Bostrom

## Abstract

Linked notes are Markdown files that refer to each other by name. Questions about them, such as which notes link to a given note, are commonly answered with general text search tools such as `grep`, which have no notion of a link. There is no common set of problems on which to compare the alternatives. We introduce the Linked Notes Archive, an open collection of generated vaults and questions for which the exact answers are known. The archive has a standard set (45 vaults and 1,833 questions on tidily written notes), a hard set (30 vaults and 2,940 questions, almost all of which contain a trap taken from the many ways that Obsidian and Markdown allow a note to be written) and a format for adding cases by hand. We use it to compare two scripted uses of `grep`, two ways of scripting a graph search, an existing vault tool (talon) and Lorewright, a tool we have developed. On the standard set we find that Lorewright is no more accurate than a short script that reads every link in one pass, since both answer every question exactly. Following links with `grep` one note at a time is less accurate (mean F1 0.953), as is talon (0.846 on the 88% of questions it has commands for), which does not read links held in fields. The one-off scripts cost about as much to read as Lorewright (Lorewright prints less in 6 of 9 kinds of question, but more in total), and a script that is saved and reused is cheaper than Lorewright. On the hard set, no method written before the set was run is close to perfect. Lorewright is the most accurate and answers 83% of the questions exactly, although it fails 9 of the 57 kinds of trap every time. The scripts answer 64% and 66%, and the two uses of `grep` 69% and 62%. However, this lead does not survive a revision of the scripts. Once the results were known, changing how the saved script reads a link raised it to 81%, and a fuller revision of 93 lines raised it to 96%, which is better than Lorewright. After we repaired Lorewright using its own list of faults, it answers all 2,940 questions, but this is a check on the repair and should not be read as a fresh score. We did not test a language model. We measure what each command returns, and not what an agent would do with it. The archive, the code and all of our results are freely available.

## 1. Introduction

A linked-note knowledge base, often called an Obsidian-style vault, is a folder of Markdown files. Each note has a name, a set of typed fields in a frontmatter block (`owner: "[[Team Quen]]"`) and prose that links to other notes with `[[Name]]`. Taken together the links form a graph. However, on disk that graph is spread over many small text files, and there are many ways to write each link. People commonly search these folders with `grep`. Coding agents, which work through a shell, can do the same, write a short script, or call a tool made for vaults if one is installed.

It is tempting to assume that text search is sufficient for this task, since a link is only a piece of text. We do not believe this is necessarily true. Consider a note called Harbour Bell, taken from one of the small vaults in the archive, which thirteen other notes link to. The obvious way to find them is `grep -rlF '[[Harbour Bell' docs`, which returns sixteen notes. Of these, eleven are correct and five contain only an example of a link, inside a code block or a comment. Two of the notes that do link to it are missed, one because the link is written in lower case and the other because it is written as a Markdown link. The command prints no warning, so a user has no way of telling from the output that the answer is wrong.

The aim of this work is to find out which methods give the right answer to questions about linked notes, and how much output has to be read to get it. This is difficult to assess at present, because there is no common set of vaults and questions on which the methods can be compared. We make the following contributions.

- **The Linked Notes Archive.** We provide a standard set of 15 datasets, covering five domains at three sizes, and a hard set of vaults designed to break every method, including our own (Section 3). Every answer is either computed from the graph that generated the notes or follows from a stated rule. A second program, which shares no code with the generator, reads the written files and must agree.
- **A way to test other tools and to add cases.** One command runs any program over the archive and reports what it got right, by kind of question and by trap. A new case is a single file (Section 3.6).
- **An experimental comparison.** We compare seven methods on the standard set and five on the hard set. These include the two alternatives that we would expect a sceptic to propose, namely a script written for the question and a script written once and kept (Sections 4 to 6). We also evaluate three revised scripts, written once the results were known, to show how much of each difference can be removed with a few more lines (Section 6.3).
- **An account of what fails.** We describe the traps that each method gets wrong, beginning with those that Lorewright fails at the version tested (Sections 6.2 and 8).

The remainder of this paper is organised as follows. In Section 2 we give the background and related work. In Section 3 we describe the archive, and in Section 4 the methods and measures. We present our results on the standard set in Section 5 and on the hard set in Section 6. In Section 7 we look at search followed by links on a public question set. In Section 8 we list the faults the archive has exposed, in Section 9 we discuss threats to validity, and in Section 10 we conclude.

## 2. Background and related work

### 2.1 Linked notes

We define a vault as a set of notes, where each note is a Markdown file and its name is the file name without the extension. A note may have a frontmatter block of fields written in YAML. If the value of a field is a link, or a list of links, we call it a typed link. For example, `parents: ["[[A]]", "[[B]]"]` links the note to A and B through the field `parents`. Links in the prose are untyped. Wherever Obsidian's documented behaviour settles a question, we follow it. A target is resolved by name without regard to case, so `[[ledger core]]` and `[[Ledger Core]]` are the same link. A link may also show other words (`[[Name|words]]`), point at a heading, give a folder, or be written as a Markdown link. We call a link to a name that has no note an unwritten note, and we say that a note has an unlinked mention if it names another note in its prose without linking to it.

### 2.2 Related work

The most closely related work measures how much context coding agents use when finding things in source code. A study of [936 agent runs](https://dev.to/neko1313_4/how-much-does-context-cost-an-ai-coding-agent-grep-vs-graph-vs-lsp-measured-across-936-runs-33m8) compares grep, a code graph and a language server using live models, and scores the answers by set F1. A [preliminary study on language servers](https://arxiv.org/pdf/2608.13568) proposes a method of measuring whether they save agents tokens. Reports from practitioners range from [large savings](https://dev.to/daynablackwell/we-measured-it-lsp-saves-ai-agents-5-34x-tokens-vs-grep-427) to [savings in tool calls that do not carry through to cost](https://dev.to/harrisonsec/i-tested-codegraph-on-hono-the-tool-call-savings-reproduce-the-cost-savings-dont-389p), because the output of a command is read again on every later turn. We measure only what is printed once, and we say so wherever we report it.

There has been some work on notes. The IWE project [compared grep with graph tools](https://iwe.md/blog/the-benchmark-that-built-the-tools/) on the LOCOMO conversations, where the answers were judged by a language model. [Dziatkovskii (2026)](https://tonydzi.github.io/papers/graph-rag-benchmark.pdf) evaluated one-hop link expansion for retrieval over a private vault of 176,000 files, with relevance also judged by language models. However, the corpus is not released. Following links to find a second document is well established for questions over Wikipedia. Asai et al. (2020) retrieved paths over its hyperlink graph for HotpotQA (Yang et al., 2018), whose questions were themselves made from pairs of linked pages. Retrieval with graphs that a model has built from text ([1](https://arxiv.org/abs/2502.11371), [2](https://arxiv.org/abs/2506.05690), [3](https://arxiv.org/abs/2604.09666)) is a different problem, since in our case the graph is written by the authors of the vault.

Several command-line tools have been proposed for Obsidian vaults, including talon, obsidian-cli-inspector, obsidian-graph-query and qmd. To the best of our knowledge they have not been compared on common problems, and there is no public set of linked notes with exact answers. To compare the methods over many problems we follow the recommendations of Demšar (2006).

## 3. The Linked Notes Archive

### 3.1 Generating vaults with known answers

The problem with using real vaults is that the correct answer to a question is often open to interpretation. Hence, every dataset in the archive is generated. The generator takes a profile, a size and a resample number, and first builds the knowledge base as a graph, which determines the notes that exist, the kind of each note, and which note links to which through which field. It then writes the graph as Markdown notes and `.types/` schema files. The true answers are computed from the graph and not from the written files. The test suite checks the opposite direction, where an independent reader parses the written notes and must recover exactly the backlinks, unwritten notes and phrase locations in the truth.

### 3.2 The standard set

The motivation for the standard set is to measure what each kind of question costs when notes are written in one tidy way. It has five profiles, each of which is a different kind of knowledge base with its own kinds of note and typed fields (Table 1). Each profile is generated with 200, 1,000 and 5,000 notes, giving 15 datasets that we name by profile and size (for example `CodeDocs1000`). Each dataset has three resamples drawn with different seeds, giving 45 vaults in total.

| profile | what it is | kinds of note | typed fields (first five) |
|---|---|---|---|
| `FantasyWiki` | a game world: lands, places, powers and people | character 72%, settlement 14%, faction 6%, event 5%, ... | `continent`, `province`, `controlled_by`, `seats_of_power`, `allied_factions` |
| `CodeDocs` | an engineering wiki: areas, modules, services, APIs, decisions and owners | module 45%, person 22%, api 12%, service 8%, ... | `area`, `depends_on`, `owner`, `built_from`, `served_by` |
| `TeamWiki` | a company wiki: people, teams, projects, meetings and documents | meeting 39%, person 30%, document 20%, project 8%, ... | `team`, `manager`, `owner`, `contributors`, `project` |
| `ResearchNotes` | a research group's notes: papers, authors, labs, venues, concepts and datasets | paper 55%, author 25%, concept 12%, dataset 5%, ... | `affiliation`, `supervisor`, `authors`, `venue`, `cites` |
| `ProductSupport` | a product and support knowledge base: products, features, releases, issues and customers | issue 45%, customer 17%, feature 15%, person 15%, ... | `product`, `requires`, `owner`, `ships`, `affects` |

*Table 1. The five profiles. Shares are of notes at 1,000 notes.*

| dataset | notes | links | links per note | resamples | questions |
|---|---|---|---|---|---|
| `FantasyWiki200` | 201 | 1,062 | 5.3 | 3 | 123 |
| `FantasyWiki1000` | 1,006 | 5,433 | 5.4 | 3 | 123 |
| `FantasyWiki5000` | 5,029 | 27,315 | 5.4 | 3 | 123 |
| `CodeDocs200` | 204 | 1,228 | 6.0 | 3 | 123 |
| `CodeDocs1000` | 1,021 | 6,245 | 6.1 | 3 | 123 |
| `CodeDocs5000` | 5,108 | 31,546 | 6.2 | 3 | 123 |
| `TeamWiki200` | 203 | 1,240 | 6.1 | 3 | 123 |
| `TeamWiki1000` | 1,018 | 6,360 | 6.2 | 3 | 123 |
| `TeamWiki5000` | 5,082 | 31,895 | 6.3 | 3 | 123 |
| `ResearchNotes200` | 205 | 1,846 | 9.0 | 3 | 117 |
| `ResearchNotes1000` | 1,027 | 9,298 | 9.1 | 3 | 123 |
| `ResearchNotes5000` | 5,137 | 46,962 | 9.1 | 3 | 123 |
| `ProductSupport200` | 204 | 1,024 | 5.0 | 3 | 117 |
| `ProductSupport1000` | 1,022 | 5,191 | 5.1 | 3 | 123 |
| `ProductSupport5000` | 5,112 | 26,178 | 5.1 | 3 | 123 |

*Table 2. The standard datasets, with notes and resolved links averaged over the three resamples.*

Real vaults are untidy in ways that defeat simple tools, and so the generator introduces a number of these deliberately, in fixed proportions. Of the links in prose, 45% are plain `[[Name]]`, 15% show other words, 10% show an alias and 8% use another case. One note in ten has an alias. Of the mentions in prose, 22% name a note without linking it, and in 15% of linked sentences the name is repeated in plain words on the same line. Some notes have names that occur inside the names of others, about 6% of notes link to a note that has not been written, and a few notes are hubs that a large share of the vault links to. The product-support profile also contains notes whose names include dots (`v1.2.0`) or other punctuation.

### 3.3 Questions

We define a family as a kind of question that depends on the graph alone, so that every family can be run unchanged on every profile (Table 3). On each resample we draw five questions of each family with a fixed seed (one for `missing`, which has a single answer per vault), giving 1,833 questions in all. A problem is one resample and one family, giving 405 problems. We do not know how often each kind of question is asked in practice, and an average over the families is therefore an average over our choice of questions. For this reason we report results by family alongside every total.

| level | family | the question | answer |
|---|---|---|---|
| simple | `lookup` | the notes one field of one note links to | a set of names |
| simple | `refs` | every note that links to a note | a set of names |
| simple | `filter` | notes of a kind with field A = x and list field B holding y | a set of names |
| simple | `phrase` | every note containing a phrase | a set of names |
| multi-hop | `path` | how many links apart two notes are | a number |
| multi-hop | `neighbourhood` | every note of a kind within two field links | a set of names |
| multi-hop | `ancestors` | the notes reached by following one field twice | a set of names |
| vault-wide | `missing` | every link target with no note | a set of names |
| vault-wide | `unlinked` | every note naming a note in prose without a link | a set of names |

*Table 3. The nine families of the standard set. Simple questions concern one note or one search; multi-hop questions follow links; vault-wide questions have one answer for the whole vault.*

### 3.4 The hard set

The motivation for the hard set is to find out which methods still give the right answer when the notes are not tidy. It uses the same five profiles at about 300 and 2,000 notes, with three resamples of each. This gives 30 vaults with 98 questions each, and 2,940 questions in all. As before, the vault is first built as a graph. Each link, field and mention is then written in a form that we chose deliberately. Each question is labelled with the trap it depends on and the rule that settles its answer, with a reference to Obsidian's manual or the YAML specification where one of those decides it. The 57 traps fall into nine groups:

- **Ways to write a link:** another case, other words shown, a heading or a block, a folder, `.md`, an embedded note, a Markdown link, and a link in a table, a callout, a heading or a comment.
- **Things that only look like a link:** links in inline, fenced and indented code, escaped brackets, web addresses, and comments in YAML.
- **Names:** pairs that differ by a letter or a mark (`Vel Harrow` and `Vel-Harrow`), names containing marks that have a meaning in a shell or a pattern (`C++ Vel`, `Q&A (Vel)`), and two notes with the same name in different folders.
- **Ways to write a field:** a list on one line or several, single quotes, a byte order mark, Windows line ends, the five ways of leaving a field empty, prose that contradicts the field, and text in the body that looks like a second set of fields.
- **Loops, long routes and several steps:** links that form a circle, the farthest pair found in the vault, routes made of unusual links, and questions that need three fields to be followed in turn.
- **Names said without a link:** beside a link on the same line, by alias, across a line end, and inside a longer name.
- **Phrases** that are partly bold, partly a link, or broken over two lines.
- **Tags** beside longer tags and tags in code.
- **Questions whose answer is none:** no route, no match, an empty field, and a note that does not exist but whose name is close to one that does.

The hard set adds five families to the original nine. These are following three named fields in turn, notes that link to both of two others, notes that nothing links to, notes with an empty field, and notes with a tag. We have left out any form whose meaning we could not settle, namely links in HTML comments and maths, accents stored in two ways, and a bare `[[Name]]` when two notes share that name. We note that the evidence for one trap is weaker than for the others. The rule that links in `%%` comments count follows a bug report on Obsidian's forum, and not its manual.

### 3.5 Checking the answers

Since the archive is used to compare our own tool with others, it is important that the answers are not taken from that tool. They come from the graph, before any file is written. For the hard set we also wrote a second program, which parses the finished files with a standard YAML library and the stated rules, and shares no code with the generator. It answers every question again, and the two agree on all 2,940. This also demonstrates that every question can be answered from the files by a program that knows all of the rules.

### 3.6 Using it and adding to it

The vaults can be rebuilt byte for byte from a seed, and we publish their checksums. One command runs any program over the archive by passing each question as a line of JSON and scoring the answer. Answers that were made elsewhere, by a language model for example, can be scored from a file. A case written by hand is one JSON file that contains the notes, the questions, the answers and the rule behind each, and the second program must agree with it before it is accepted. Each hard vault also has four questions that cannot be settled by search alone (a fact that a later note replaces, a denial, something that no note says, and a note that gives the reader orders). We publish these for runs with a model, and do not score them here. All of the content is invented and is released under the MIT licence. The commands are given in Appendix A.

## 4. Methods and measures

### 4.1 Methods compared

Each method answers from the output of real shell commands run in the vault. The answer is extracted from that output by code, without error. As such, we measure what the commands return, and not how well anyone reads it.

- **Literal grep.** A script of `find`, `grep` and `cat` that searches for links in the exact case of the note's name, compares link targets and file names as written, and discards any line that links the note when looking for plain mentions.
- **Link-aware grep.** The same script with three allowances for the ways a link can be written. Case is ignored when searching for links, targets and file names are compared in lower case, and links are cut out of a line before deciding whether it also names the note. Both uses of `grep` follow links one note at a time, by breadth-first search with a budget of 400 commands per question.
- **One-off script.** One script per question, written as a programmer might write it. We use a single pipeline where that is sufficient, and otherwise a Python program of about twelve lines that reads every link in the vault once and searches the graph in memory. The whole script is counted as part of the cost every time.
- **Saved script.** The same approach written once, as a file of 82 lines that answers every family and is kept, so that each question is one short command. The text of the script (1,100 tokens) is a one-time cost, and we report it separately.
- **talon.** An open-source vault command line (talon 0.4.6, MIT licence), used in its lexical mode as its own agent guide recommends. It has no command for unlinked mentions, and so we score it on the other eight families. It was not available to us when the hard set was run.
- **Lorewright.** One or a few Lorewright commands per question. We cost these on their plain-text output, and separately on their longer JSON output. The version is 2.0.10-pre.156, a published build.

We wrote both the scripts and Lorewright. The scripts were written with knowledge of the notes' format, and each is exact on small tidy vaults of every profile (a test checks this). However, they are first attempts, and we do not claim that they are the best that could be written. For example, the one-off script will take a field from the body of a note. We report revised versions in Section 6.3, and list what each method runs in Appendix B.

**What was fixed when.** The scripts and the way Lorewright is called were written before any method was run on the hard set. However, they entered the repository in the same commit as the set, and so its history cannot show the order. We then inspected the first results and corrected faults in our own harness, for every method alike. An answer had been marked wrong when it gave a note's folder with its name, and when a walk round a loop listed its own start. We also corrected a quoting fault in the one-off script. We did not change Lorewright, and the results below are those of the published build. The revised scripts of Section 6.3 were written after all of this, when the traps and the results were known, and we never mix them with the others.

### 4.2 Measures

We measure accuracy by the precision, recall and F1 of the answer set against the true set. If the answer is a number, it scores 1 if exact and 0 otherwise. On the hard set we report the share of questions answered exactly right, since we do not consider a list with one wrong name in it to be a correct answer. We say that a wrong answer is *silent* if the method gave it with no sign of trouble, meaning that no command printed an error and no budget ran out.

We measure cost by the number of tokens in every command and its output, counted once with the o200k_base encoding. This is not the same as what an agent pays. It does not include the instructions an agent needs to use a tool, the cost of reading earlier output again on later turns, or any mistakes that a model makes on the way. Lorewright's own instructions for agents are 5,315 tokens long, although they cover much more than search.

### 4.3 Comparing methods over problems

On the standard set we follow Demšar (2006). We rank the methods on each problem by mean F1 and by median tokens, and compare the average ranks with the Friedman test and the Nemenyi post-hoc test at alpha 0.05. We present the results as critical difference diagrams. With this many problems almost any consistent difference is significant, and the vaults repeat the same nine kinds of question. We therefore give the size of each difference, and the number of families it holds in, before any test. We do not perform a significance test on the hard set, because we chose its traps ourselves.

## 5. Results on the standard set

### 5.1 Accuracy

| method | questions it has commands for | mean F1 (95% CI) | exactly right | median tokens per question | tokens, total | commands, total |
|---|---|---|---|---|---|---|
| Lorewright (text) | 100% | 1.000 (1.000 to 1.000) | 100.0% | 85 | 397,701 | 2,158 |
| Lorewright (JSON) | 100% | 1.000 (1.000 to 1.000) | 100.0% | 134 | 791,665 | 2,158 |
| saved script | 100% | 1.000 (1.000 to 1.000) | 100.0% | 28 | 150,307 | 1,833 |
| one-off script | 100% | 1.000 (1.000 to 1.000) | 100.0% | 103 | 304,021 | 1,833 |
| link-aware grep | 100% | 0.953 (0.944 to 0.963) | 95.3% | 346 | 9,536,018 | 64,698 |
| literal grep | 100% | 0.898 (0.886 to 0.911) | 84.9% | 358 | 9,715,208 | 64,923 |
| talon | 88% | 0.846 (0.831 to 0.861) | 72.9% | 323 | 33,663,382 | 37,343 |

*Table 4. Accuracy and output over the 1,833 questions of the standard set.*

Table 4 shows that Lorewright and both scripts answered every question exactly. Based on these results, we conclude that reading all of the links once is sufficient, and that on tidy notes a dedicated tool offers no gain in accuracy over a correct script. Link-aware grep failed where it had to follow links. It answered 1.00 of path questions at 200 notes, 0.67 at 1,000 and 0.21 at 5,000, and in each case it failed because it ran out of commands. We attribute this to walking one note at a time, and not to text search itself. Literal grep also missed links written in another case, and mentions on a line that links the note. talon was exact on fields, phrases and unwritten notes, but not on links. The reason for this is that its graph is built from the prose alone, and hence links held in fields are missing from its backlinks and its routes.

![Figure 1](cd-accuracy.svg)

*Figure 1. Critical difference diagram of accuracy (mean F1) over the 360 problems that every method can attempt. Methods joined by a bar are not significantly different.*

### 5.2 Output to read

| method | median ratio (95% CI) | ratio of totals | families where Lorewright's median is lower | median tokens Lorewright saves per question | Wilcoxon p |
|---|---|---|---|---|---|
| saved script | 0.38x (0.37x to 0.40x) | 0.38x | 0 of 9 | -58 | < 0.0001 |
| one-off script | 1.3x (1.2x to 1.3x) | 0.76x | 6 of 9 | 13 | < 0.0001 |
| link-aware grep | 3.8x (3.6x to 4.0x) | 24.0x | 6 of 9 | 124 | < 0.0001 |
| literal grep | 3.8x (3.6x to 4.0x) | 24.4x | 7 of 9 | 222 | < 0.0001 |
| talon | 3.4x (3.2x to 3.5x) | 87.6x | 8 of 8 | 207 | < 0.0001 |

*Table 5. Tokens each method printed against Lorewright (text) on the same questions. Above 1x, Lorewright printed less.*

Table 5 shows that the saving from Lorewright depends almost entirely on what it is compared with. Against link-aware grep the total is 24.0x as large, but most of this comes from the few families in which `grep` has to walk the graph. Against a one-off script the median is 1.3x and the total 0.76x. Lorewright has the lower median in 6 of 9 families, and saves a median of 13 tokens a question. The one-off script is ahead on average rank (Table 7), although not significantly. We therefore do not believe that either is clearly cheaper, since Lorewright prints less on the typical question and the script prints less in total. Against the saved script, Lorewright is worse. The median output of the script is 0.38x of Lorewright's and its total 0.38x, and Lorewright has the lower median in 0 of 9 families. The saved script is in effect a small graph tool that prints only names, and its 1,100 tokens are fewer than the 5,315 of Lorewright's instructions.

| family | Lorewright (text) | Lorewright (JSON) | saved script | one-off script | link-aware grep | literal grep | talon |
|---|---|---|---|---|---|---|---|
| `lookup` | 41 | 56 | 22 | 52 | 138 | 138 | 80 |
| `refs` | 125 | 203 | 43 | 78 | 86 | 93 (0.939) | 340 (0.741) |
| `path` | 90 | 165 | 21 | 156 | 17,278 (0.627) | 17,278 (0.627) | 29,495 (0.636) |
| `neighbourhood` | 331 | 1,027 | 169 | 344 | 7,451 | 7,451 | 22,486 (0.511) |
| `filter` | 41 | 62 | 29 | 79 | 2,978 | 2,978 | 120 |
| `ancestors` | 87 | 118 | 28 | 90 | 377 | 377 | 165 |
| `missing` | 1,131 | 1,407 | 395 | 454 | 479 | 2,658 (0.307) | 77,720 |
| `unlinked` | 53 | 82 | 22 | 120 | 130 (0.993) | 104 (0.741) | n/a |
| `phrase` | 216 | 446 | 59 | 101 | 107 | 107 | 894 |

*Table 6. Median tokens per question by family. A mean F1 below 1 is given in brackets.*

![Figure 2](tokens-by-family.svg)

*Figure 2. Median tokens read per question by family and method (log scale; whiskers are 95% bootstrap intervals).*

Lorewright prints most when the answer is a list (Table 6). For `refs`, `phrase` and `missing` it prints the line or field in which each hit was found. This may be useful to a person reading the output, but it is wasted on a program that only needs the names.

| measure | Lorewright (text) | Lorewright (JSON) | saved script | one-off script | link-aware grep | literal grep | talon | Friedman chi2 | F(F) | CD |
|---|---|---|---|---|---|---|---|---|---|---|
| accuracy (mean F1) | 3.64 | 3.64 | 3.64 | 3.64 | 3.92 | 4.67 | 4.86 | 132.5 | 23.5 | 0.475 |
| cost (median tokens) | 3.08 | 4.46 | 1.00 | 2.70 | 5.07 | 5.53 | 6.17 | 1537.5 | 886.7 | 0.475 |

*Table 7. Average ranks over problems, with the Friedman statistic, the Iman-Davenport F statistic and the critical difference for the Nemenyi test.*

![Figure 3](cd-cost.svg)

*Figure 3. Critical difference diagram of cost (median tokens read) over 360 problems.*

| notes | F1, Lorewright (text) | F1, Lorewright (JSON) | F1, saved script | F1, one-off script | F1, link-aware grep | F1, literal grep | F1, talon | ratio, saved script | ratio, one-off script | ratio, link-aware grep |
|---|---|---|---|---|---|---|---|---|---|---|
| 200 | 1.000 | 1.000 | 1.000 | 1.000 | 0.998 | 0.939 | 0.890 | 0.38x | 1.3x | 3.8x |
| 1,000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.959 | 0.908 | 0.842 | 0.39x | 1.3x | 3.7x |
| 5,000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.904 | 0.848 | 0.808 | 0.38x | 1.2x | 3.8x |

*Table 8. Mean F1 by vault size, and the median ratio of each method's tokens to Lorewright's.*

### 5.3 Time

| command | 200 notes | 1,000 notes | 5,000 notes | 20,000 notes | exponent | peak memory at 20,000 |
|---|---|---|---|---|---|---|
| `stats` | 22 ms | 50 ms | 190 ms | 686 ms | 0.75 | 153 MB |
| `check` | 21 ms | 54 ms | 186 ms | 914 ms | 0.81 | 299 MB |
| `query` | 12 ms | 27 ms | 81 ms | 289 ms | 0.69 | 71 MB |
| `get` | 11 ms | 18 ms | 49 ms | 159 ms | 0.58 | 57 MB |
| `refs` | 17 ms | 44 ms | 161 ms | 697 ms | 0.80 | 222 MB |
| `around` | 17 ms | 43 ms | 152 ms | 846 ms | 0.83 | 223 MB |
| `chains` | 16 ms | 50 ms | 199 ms | 1,004 ms | 0.89 | 224 MB |
| `find` | 57 ms | 231 ms | 1,186 ms | 4,422 ms | 0.95 | 136 MB |
| `missing` | 11 ms | 22 ms | 82 ms | 238 ms | 0.68 | 58 MB |
| `mentions` | 11 ms | 20 ms | 63 ms | 191 ms | 0.63 | 61 MB |
| `grep -r (floor)` | 5 ms | 8 ms | 21 ms | 73 ms | 0.59 | 6 MB |

*Table 9. Median wall time per Lorewright command as a fresh process, by vault size, with the fitted log-log scaling exponent and peak memory at 20,000 notes.*

Lorewright does not keep an index, and reads the vault afresh on every command. The run time of every command grows no faster than the size of the vault (Table 9). However, a single `grep -r` pass is faster than any of them. The slowest command by some distance is `find`. In the build that we timed a day earlier it took 424 ms at 20,000 notes, which is a tenth of the time reported here, and since then it has been changed to rank its results. We consider this to be a fault that should be corrected, and not an unavoidable cost of ranking.

## 6. Results on the hard set

### 6.1 Overall

| method | exactly right | mean F1 | traps never failed | traps failed sometimes | traps always failed | wrong answers | of them, with no sign of trouble | median tokens |
|---|---|---|---|---|---|---|---|---|
| Lorewright (text) | 83% | 0.907 | 38 | 10 | 9 | 502 | 498 | 75 |
| saved script | 64% | 0.817 | 22 | 11 | 24 | 1,046 | 1,046 | 24 |
| one-off script | 66% | 0.836 | 24 | 10 | 23 | 998 | 998 | 81 |
| link-aware grep | 69% | 0.840 | 25 | 10 | 22 | 924 | 906 | 118 |
| literal grep | 62% | 0.809 | 19 | 10 | 28 | 1,119 | 1,101 | 111 |

*Table 10. The hard set: 2,940 questions a method over 30 vaults. The three middle columns count the 57 traps.*

Table 10 shows that none of the methods perform well on the hard set. Lorewright is the best of the five and answers 83% of the questions exactly, whilst the others are between 62% and 69%. The scripts were exact on tidy notes, but here they are no better than link-aware `grep`. Their graph search is sound, but the links it runs on are read by one simple pattern. These figures depend on how many questions we wrote about each trap. If every trap is counted equally, Lorewright scores 81%, the scripts 54% and 57%, and the two uses of `grep` 58% and 47%. It should also be noted that the traps are not separate faults, since a few missing rules can cause a method to fail many of them. For example, revising only how the saved script reads links clears 15 of the 24 traps that it always failed (Section 6.3).

| the trap is in | questions | Lorewright (text) | saved script | one-off script | link-aware grep | literal grep |
|---|---|---|---|---|---|---|
| ways to write a link | 420 | 100% | 64% | 64% | 64% | 36% |
| things that only look like a link | 240 | 75% | 37% | 37% | 37% | 37% |
| names that collide or hold odd marks | 570 | 84% | 84% | 84% | 84% | 84% |
| ways to write a field | 420 | 90% | 66% | 62% | 83% | 83% |
| loops, long routes and several steps | 450 | 91% | 37% | 43% | 52% | 48% |
| names said without a link | 480 | 69% | 87% | 87% | 75% | 62% |
| phrases | 120 | 25% | 25% | 25% | 25% | 25% |
| tags | 30 | 0% | 0% | 100% | 100% | 100% |
| the answer is none | 210 | 100% | 81% | 85% | 85% | 85% |
| **all** | 2,940 | **83%** | **64%** | **66%** | **69%** | **62%** |

*Table 11. Share of questions answered exactly right, by where the trap is.*

![Figure 4](hard-by-group.svg)

*Figure 4. Share of questions answered exactly right on the hard set, by where the trap is.*

The largest differences are in loops, long routes and several steps, and in how links are written (Table 11). The first of these is partly caused by the second. When only its reading of links is revised, the saved script improves from 37% to 60% on loops and routes, and answers every question about routes. The remaining errors in that group come from how it reads fields. A pattern that looks for `[[Name` will miss a link that gives a folder, a Markdown link, and a link in a table that ends in `\|`. It will also count every link inside code. These cases are covered by a small number of rules, and in Section 6.3 we show how little is required to add them once it is known that they are needed.

Lorewright is not the best method on every kind of question. Link-aware grep answers 182 questions exactly that Lorewright gets wrong. It is more accurate at reading one field of one note (100% against 92%) and at finding a tag (100% against 0%), and both scripts are better at finding a name said without a link. The results for every family are given in Table C2.

Nearly all of the wrong answers are silent. Lorewright gave 498 of its 502 wrong answers with no error or warning. We believe that Lorewright is the method best placed to give a warning, since it parses each file and could report that a name is shared by two notes, or that the fields of a file could not be read. The scripts only print names, and so the fact that all of their wrong answers are silent follows from how they are built. However, the effect on the user is the same in both cases. The method returns a plausible list of names, and a user who does not already know the answer cannot tell that it is wrong.

### 6.2 Where Lorewright fails

Lorewright never failed 38 of the 57 traps, failed 10 some of the time, and failed 9 every time. The full table is given in Appendix C. We found the following faults at the version tested:

- it counts a link in an indented code block, although it correctly ignores inline and fenced code;
- it reads a YAML comment as part of the field above it, so that a link in the comment counts, and a note whose `components` line is followed by one is no longer found by its kind;
- when two notes share a name, a Markdown link that gives the folder is taken to mean the first of them, although a `[[Folder/Name]]` link is followed correctly;
- it does not read the fields of a file that starts with a byte order mark;
- it keeps both apostrophes of a name written in single quotes (`'[[What''s Vel]]'`), so that the link is lost and the name is reported as unwritten;
- `mentions` never finds a name that begins or ends in a mark, such as `Q&A (Vel)`, nor a name broken over two lines;
- `find` misses a phrase that is broken over two lines, partly bold or partly a link;
- a search for one tag also returns longer tags that contain it (`salt` finds `#salted`);
- `get` and `mentions` take a note name that starts with a dash for an option, and stop with an error unless `--` is put before it, whereas `refs` takes the name as it stands and fails with the `--`.

The scripts are better than Lorewright on several of these. A pattern that has no concept of a word boundary will find `Q&A (Vel)`, and one that ignores the structure of the file is not affected by a byte order mark.

### 6.3 The scripts, revised

The scripts evaluated above were first attempts. The archive is public, so anyone can look at what a script got wrong and correct it, and we have done the same. The saved script was revised twice as part of an adversarial review of this paper, which we ran with a language model, and we revised the one-off script ourselves. **All three were written with the traps and the results in hand.** They are tuned to this set, and hence they show what can be achieved, and not what someone would write unprompted. In Section 6.4 we do the same for Lorewright.

- **Links fixed.** Only the reading of a link is changed, to handle folders, `.md`, Markdown links, links in tables, code, YAML comments and the byte order mark. Code is cut out before anything is read, which also corrects the tag trap.
- **Links, fields and phrases fixed.** The same, with fields read by a YAML library (PyYAML, which has to be installed), and with phrases, aliases and tags handled.
- **One-off, fields fixed.** A field is looked for in the frontmatter only, and a list does not need to be indented. The reading of links is not changed.

| method | written | lines | tokens to write | exactly right | traps counted equally | traps always failed | median tokens per question |
|---|---|---|---|---|---|---|---|
| Lorewright (text) | before |  |  | 83% | 81% | 9 | 75 |
| saved script | before | 82 | 1,100 | 64% | 54% | 24 | 24 |
| saved script, links fixed | afterwards | 88 | 1,265 | 81% | 80% | 9 | 24 |
| saved script, links, fields and phrases fixed | afterwards | 93 | 1,472 | 96% | 96% | 2 | 26 |
| one-off script | before |  |  | 66% | 57% | 23 | 81 |
| one-off script, fields fixed | afterwards |  |  | 70% | 59% | 22 | 82 |

*Table 12. The hard set: first attempts and scripts revised afterwards. Tokens to write are the text of a saved script, paid once; a one-off script's text is in its cost per question.*

Table 12 shows that six more lines improve the saved script from 64% to 81%, which is within a few points of Lorewright at a third of its output. The fuller revision has 93 lines and reaches 96%, which is considerably better than Lorewright. All three are still exact on all 1,833 questions of the standard set. Based on these findings, we do not believe that the advantage of Lorewright on the hard set is anything more than an advantage over scripts whose authors had not yet met these traps. What a dedicated tool can save is the work of finding out which rules are needed, and the results in Section 6.2 show that Lorewright had not found them all either.

### 6.4 Lorewright, repaired

We then corrected the faults in Section 6.2, in version 2.0.17-pre.163, working from that list and with the hard set to run against. The same version added the option `--names`, which prints only the names in an answer, and its instructions now tell an agent to use this option whenever names are all that is wanted. **This is a repair check and not a fresh score.** We report it beside the first result, and it does not replace it. We also generated 30 new vaults, using seeds that had not been used before, and ran the first build, the repaired build and the scripts on them. The new vaults contain the same kinds of trap. They therefore show whether a repair fits more than the vaults it was tested on, but not how a method would perform on a new kind of trap.

| method | hard set | 30 fresh vaults | standard set | median tokens, standard set | total tokens, standard set |
|---|---|---|---|---|---|
| Lorewright (text), first build | 83% | 83% | 100% | 85 | 397,701 |
| Lorewright (text), repaired | 100% | 100% | 100% | 85 | 397,701 |
| Lorewright (names only), repaired | 100% | 100% | 100% | 45 | 178,914 |
| saved script, first version | 64% | 64% | 100% | 28 | 150,307 |
| saved script, links, fields and phrases fixed | 96% | 96% | 100% | 28 | 150,307 |
| one-off script, first version | 66% | 66% | 100% | 103 | 304,021 |

*Table 13. Share of questions answered exactly right before and after repair, and the output on the standard set. Lorewright's `chains`, used for routes, has no names-only form and is counted as text.*

The repaired Lorewright answers every question on both sets of vaults, and the scripts score the same on the fresh vaults as they did on the first. We are cautious in how we interpret a perfect score on a test that was used to guide the repair, and we conclude only that the listed faults have been removed. A build made during the repair had already answered all 2,940 questions whilst it read `score: -5` as 5 and wrote numbers back into notes as quoted text. Neither fault was caught by a question in the archive. Both were found by separate tests, and were corrected before the version we report. The archive only tests reading, and only what its questions ask about, so it cannot tell us whether a tool changes notes safely. Finally, any program that follows all of the rules can pass this set, as our checking program does, and so it is now less useful for separating the methods than new cases would be.

We believe that the change in cost is the more useful result. When Lorewright is asked for names only, its median on the standard set falls from 85 tokens to 45. This is below the one-off script in 9 of 9 families, and below the saved script in 0. A script that is kept still prints less (28). Most of the difference that we reported in Section 5.2 was therefore the text that Lorewright printed around each name. We have also shortened its instructions, from 5,315 tokens to 1,617 for the file that an agent always reads, whilst the reference beside it, which is read when needed, grew from 13,742 to 14,717. On the hard set, the names-only output has a median of 32 tokens and a total of 221,748, compared with 26 and 180,733 for the fuller saved script, so the script is also cheaper there. Lastly, `find` at 20,000 notes now takes 452 ms, compared with 4,422 before the repair.

## 7. Search, then links

Each question in the archive names the note that it is about. In practice, we would expect people to ask in words of their own. In a separate study we compared Lorewright's search by meaning, ranked word search, talon with an embedding model and others on six public question sets, and the results are in the repository ([MEANING.md](https://github.com/ABostrom/lorewright/blob/main/bench/results/2026-12-22-meaning/MEANING.md)). In summary, we found that a neural embedding model was the most accurate, and that Lorewright's search by meaning was about as good as ranked word search and no better. One part of that study concerns links, and we include it here.

Each of the bridge questions in HotpotQA needs two Wikipedia paragraphs. We made its paragraphs into a vault of 2,500 notes, writing a link wherever one paragraph names the title of another. We then compared a search alone with the same search followed by a step along the links of the best three notes. Over all 200 questions, following links raised the share with both paragraphs in the first ten from 73.0% to 95.5% for ranked word search. However, this figure flatters the method. The questions were made by sampling pairs of pages joined by a hyperlink, and so most of the pairs are linked in our vault as well. We separate the two cases in Table 14.

| Both in the first ten | linked pairs (169) | unlinked pairs (31) |
|---|---|---|
| Search by meaning | 0.680 | 0.710 |
| Ranked find | 0.710 | 0.839 |
| Meaning + links | 0.893 | 0.742 |
| Find + links | 0.988 | 0.774 |
| grep | 0.533 | 0.548 |
| bge-small (reference) | 0.740 | 0.677 |

*Table 14. HotpotQA: share of questions with both paragraphs in the first ten, by whether the two paragraphs are linked in the vault.*

Table 14 shows that all of the improvement comes from the linked pairs. On the 31 pairs with no link between them, following links did slightly worse than ranked search alone, because the notes brought in by links push others out, although 31 questions are too few to be certain. Our conclusion is therefore a narrow one. If the second note is one link away from the first, following links will find it for three more short commands. If it is not, there is nothing to gain. This agrees with earlier work on the same questions (Asai et al., 2020).

## 8. Faults the archive has exposed

So far, the archive has been most useful to us as a test of Lorewright. Whilst building the standard set we found two faults. The `mentions` command counted a name said inside a longer name, and links to notes whose names contain a dot (`[[v1.2.0]]`) did not resolve. Both were fixed before we ran the standard results reported here, which is one reason that those results are exact. The hard set has since exposed the faults listed in Section 6.2, and a run for speed exposed the slow `find` of Section 5.3. We have left these in the results as we found them, and give the figures after repair beside them (Section 6.4).

The archive also exposed faults in our own scripts. Link-aware grep initially located notes with a case-sensitive `find`, and ran two commands that it did not need. We corrected both and ran the methods again. An earlier version of this comparison had no scripted methods other than `grep`, and reported that Lorewright read a small fraction of the tokens that text search did. This was true of the methods we compared, but it was misleading about the choice that a user actually has. Adding the scripts removed most of the difference in cost, and revising them removed the difference in accuracy.

## 9. Threats to validity

**No model in the loop.** Our results do not show what an agent would do. A live agent may write a worse script than ours, or a better one. It may notice that an answer looks wrong, and it pays for output again on later turns.

**We wrote almost everything.** Lorewright, the archive and all of the scripts are our own work, and only talon is not. We chose the traps and we know what Lorewright handles, so the hard set may favour it without our intending it to. The hand-written case came from an adversarial review, run with a language model whose task was to break the comparison. The overall percentages on the hard set describe our choice of traps, and should not be read as rates in real vaults. We believe the best remedy is for others to contribute cases, and this is the reason we have kept the format simple.

**The questions match Lorewright's commands.** We chose most of the families because we believe a vault tool ought to answer them, and Lorewright has a command for each. As such, the fact that it is exact on tidy notes is close to being true by construction.

**The scripts know the format.** The scripts were written with knowledge of the generator, and the revised ones with knowledge of the traps as well. A script written after a brief look at a few notes would probably do worse, but we have not measured this.

**Only reading is tested.** None of the questions ask a tool to change a note. A perfect score is therefore no evidence that a tool writes, renames or moves notes safely.

**Traps share causes.** The number of traps that a method always fails is not the number of separate faults it has, and should not be read as such.

**Generated notes.** The prose is plainer and the structure more regular than in real vaults. The traps come from Obsidian's manual, the YAML and Markdown rules, and faults seen in real use, but we do not know how often each occurs in practice. We have one example, which does not settle the question. In a private vault of 686 notes with 3,738 linked pairs we asked of every note what links to it, using our checking program (Section 3.5) as the judge. The first build of Lorewright was exact on all 686 notes, the saved script and link-aware `grep` on 557, and literal `grep` on 540. The saved script with its link reading revised, which was written after the results on the hard set were known but before it was run on this vault, was also exact on all 686. Unlike on the hard set, the errors here were rare and concentrated in a few places. Of the saved script's 144 wrong pairs, 123 came from a single generated note whose links are in a code block. Without that note the saved script is exact on 680 and literal `grep` on 663. This is one vault and one kind of question, and Lorewright was in use on that vault whilst it was being developed, so its own score is not independent evidence. We are not able to share the vault, and so this is the one result in this paper that a reader cannot repeat.

**talon's results are from an earlier run.** We recorded its answers on the standard set with the same version on the same vaults, whose checksums match, and did not run it again. It has not been run on the hard set.

**Statistics.** Questions within a vault are not independent, and all of the vaults ask the same nine kinds of question. The rank tests treat a vault and a kind of question as one problem, which overstates the number of independent problems.

## 10. Conclusions and future work

In this paper we have introduced the Linked Notes Archive, an open set of linked-note vaults with exact answers, and used it to evaluate command-line tools and scripts, including our own. On tidily written notes, we have shown that a correct script that reads every link in one pass is as accurate as a dedicated tool, and that it is cheaper if it is kept and reused. On notes written to be difficult, every method that was written in advance failed often, and almost always silently. Lorewright failed the least of these. However, a script revised with the results in hand did better, and Lorewright repaired in the same way answered every question, which checks the repair and is not a fresh score.

We believe that the main finding does not depend on which method is ahead. None of the methods we evaluated, including our own tool, was right first time, and the archive showed which rules each of them was missing. It allowed us to improve a script from 64% to 96%, and to find faults in Lorewright that its own tests had not. We hope that others will use it in the same way. How often real vaults contain such notes is a separate question, and one that generated notes cannot answer.

For those who search linked notes with an agent, we recommend having it read every link in one pass instead of walking from note to note, keeping the script, and checking it against the hard set or against the list of forms in Section 3.4. A vault tool provides the same without the need to write a script, provided that its rules are correct. For those who develop such tools, we recommend reading the links held in fields, testing every way that a link can be written, giving a warning when a file or a name is in doubt, and offering output that contains only names.

In future work we hope to give the same questions to live models, with and without each tool, and to score their answers. The questions in the archive are already worded in plain English, and those that need a reader have been set apart for this purpose. We would also like to include cases from other people, particularly ones that every method here gets wrong. The repaired methods now pass most of the cases that we thought of, and so we believe that the next hard set has to come from elsewhere.

## Appendix A. Using the archive

Everything is in the Lorewright repository under [bench/](https://github.com/ABostrom/lorewright/tree/main/bench), and [bench/archive/README.md](https://github.com/ABostrom/lorewright/blob/main/bench/archive/README.md) explains how to run a tool and add a case.

```
cd bench
python3 -m lwbench archive --out data              # every vault, with questions and answers
python3 -m lwbench try --data data --only Hard --name mytool --cmd "python3 mytool.py"
python3 -m lwbench score --data data --answers mine.jsonl     # answers made elsewhere

npm install                                        # exact o200k token counts
python3 -m lwbench run  --out results/mine         # Section 5
python3 -m lwbench perf --out results/mine         # Section 5.3
python3 -m lwbench report results/mine
python3 -m lwbench try --data data --only Hard --methods lorewright-text,saved-script,one-off,grep,naive-grep
```

## Appendix B. What the methods run

The code is in `bench/lwbench/arms.py` and `bench/lwbench/vault_helper.py`, and `examples.md` in the results folder shows a full transcript of one question per family. Table B1 sets out where the two uses of `grep` differ, and Table B2 what the one-off scripts do.

| family | link-aware grep | literal grep |
|---|---|---|
| `lookup` | find the note's file, then print the field and the 20 lines after it | the same |
| `refs` | list the files that hold a link to the note, in any case | the same search in exact case, once for `[[Name]]` and once for `[[Name` followed by display text |
| `filter` | list the files whose field A is x, then print their `components` and field B | the same |
| `phrase` | list the files that hold the phrase, in any case | the same |
| `path` | breadth-first search from one note until the other is reached: for each note, find its file, read it, and list the files that link to it | the same |
| `neighbourhood` | the same search to two steps, following field links only, then keep the files of the kind asked for | the same |
| `ancestors` | find and read the note, then find and read each note its field names | the same |
| `missing` | list every link target and every file name in lower case, and print the targets with no file | the same lists as written, without lowering the case |
| `unlinked` | print the lines that name the note, cut out every link, and keep the lines that still name it | print the lines that name the note, and drop those that link it |

*Table B1. What link-aware and literal grep run for each task family. Searches for links and phrases ignore case unless stated; `filter` matches its field in the exact case, as typed fields are always written that way.*

| family | one-off script |
|---|---|
| `lookup` | find the note's file and print the lines of the field |
| `refs` | list the files that hold a link to the note, in any case |
| `filter` | three searches in a pipeline, each over the files the last one kept |
| `phrase` | list the files that hold the phrase, in any case |
| `path`, `neighbourhood` | Python: read every link in the vault, then search breadth-first from the note |
| `ancestors`, three fields in turn | a shell function that prints the names in a field, applied to its own output |
| `missing`, notes nothing links to | compare the list of link targets with the list of files, both in lower case |
| `unlinked` | one pattern that skips links and every longer name that holds this one |

*Table B2. What the one-off script runs for each family.*

The revised scripts are `vault_helper_links.py`, `vault_helper_full.py` and `OneOffRevised` in the same folder.

## Appendix C. The hard set by trap

| trap | questions | Lorewright (text) | saved script | one-off script | link-aware grep | literal grep |
|---|---|---|---|---|---|---|
| link: other case | 30 | 100% | 100% | 100% | 100% | 0% |
| link: other case, not English | 30 | 100% | 100% | 100% | 100% | 0% |
| link: other words shown | 30 | 100% | 100% | 100% | 100% | 100% |
| link: to a heading | 30 | 100% | 100% | 100% | 100% | 0% |
| link: to a block | 30 | 100% | 100% | 100% | 100% | 0% |
| link: with its folder | 30 | 100% | 0% | 0% | 0% | 0% |
| link: with .md | 30 | 100% | 0% | 0% | 0% | 0% |
| link: embedded note | 30 | 100% | 100% | 100% | 100% | 100% |
| link: Markdown | 30 | 100% | 0% | 0% | 0% | 0% |
| link: Markdown, angle brackets | 30 | 100% | 0% | 0% | 0% | 0% |
| link: in a table | 30 | 100% | 0% | 0% | 0% | 0% |
| link: in a callout | 30 | 100% | 100% | 100% | 100% | 100% |
| link: in a heading | 30 | 100% | 100% | 100% | 100% | 100% |
| link: in a %% comment | 30 | 100% | 100% | 100% | 100% | 100% |
| not a link: inline code | 30 | 100% | 0% | 0% | 0% | 0% |
| not a link: fenced code | 30 | 100% | 0% | 0% | 0% | 0% |
| not a link: ~~~ code | 30 | 100% | 0% | 0% | 0% | 0% |
| not a link: indented code | 30 | 0% | 0% | 0% | 0% | 0% |
| not a link: escaped | 30 | 100% | 100% | 100% | 100% | 100% |
| not a link: web address | 30 | 100% | 100% | 100% | 100% | 100% |
| not a link: YAML comment | 30 | 0% | 0% | 0% | 0% | 0% |
| links to itself | 30 | 100% | 97% | 97% | 97% | 97% |
| two notes, one name | 60 | 0% | 0% | 0% | 0% | 0% |
| near-identical names | 150 | 92% | 92% | 92% | 92% | 92% |
| awkward name | 360 | 94% | 94% | 94% | 94% | 94% |
| field: contradicted by the text | 30 | 100% | 100% | 100% | 100% | 100% |
| field: looks repeated in the body | 60 | 98% | 100% | 0% | 98% | 98% |
| field: written another way | 240 | 100% | 65% | 70% | 81% | 81% |
| field: Windows line ends | 30 | 100% | 100% | 100% | 100% | 100% |
| field: byte order mark | 30 | 0% | 0% | 100% | 100% | 100% |
| empty in many ways | 30 | 73% | 0% | 0% | 20% | 20% |
| loop | 60 | 95% | 30% | 52% | 95% | 95% |
| shorter through the text | 30 | 100% | 100% | 100% | 100% | 100% |
| far apart | 30 | 100% | 97% | 97% | 40% | 40% |
| route of mixed links | 60 | 100% | 0% | 0% | 0% | 0% |
| many steps | 60 | 77% | 0% | 0% | 0% | 0% |
| three fields in turn | 90 | 99% | 50% | 66% | 100% | 100% |
| both of two | 60 | 100% | 73% | 73% | 73% | 48% |
| nothing links here | 30 | 100% | 0% | 0% | 0% | 0% |
| unwritten notes | 30 | 27% | 0% | 0% | 0% | 0% |
| mention: beside a link | 30 | 100% | 100% | 100% | 100% | 0% |
| mention: inside a longer name | 60 | 100% | 93% | 93% | 0% | 0% |
| mention: by alias | 30 | 100% | 0% | 0% | 0% | 0% |
| mention: across a line end | 30 | 0% | 0% | 0% | 0% | 0% |
| mention: only as another link's words | 30 | 100% | 100% | 100% | 100% | 0% |
| mention: awkward name | 300 | 60% | 100% | 100% | 100% | 100% |
| phrase: other case | 30 | 100% | 100% | 100% | 100% | 100% |
| phrase: across a line end | 30 | 0% | 0% | 0% | 0% | 0% |
| phrase: partly bold | 30 | 0% | 0% | 0% | 0% | 0% |
| phrase: partly a link | 30 | 0% | 0% | 0% | 0% | 0% |
| tag: nested, longer, in code | 30 | 0% | 0% | 100% | 100% | 100% |
| nothing to find | 60 | 100% | 98% | 98% | 97% | 97% |
| no such note | 30 | 100% | 100% | 100% | 100% | 100% |
| field: empty | 30 | 100% | 70% | 100% | 100% | 100% |
| no route | 30 | 100% | 0% | 0% | 0% | 0% |
| no match | 30 | 100% | 100% | 100% | 100% | 100% |
| phrase: the words, apart | 30 | 100% | 100% | 100% | 100% | 100% |

*Table C1. Share of questions answered exactly right, by trap. The rule behind each is in `bench/lwbench/hard.py` and with each question.*

| family | questions | Lorewright (text) | saved script | one-off script | link-aware grep | literal grep | saved script, links fixed | saved script, links, fields and phrases fixed | one-off script, fields fixed |
|---|---|---|---|---|---|---|---|---|---|
| `refs` | 1,260 | 88% | 69% | 69% | 69% | 59% | 93% | 95% | 69% |
| `lookup` | 390 | 92% | 75% | 77% | 100% | 100% | 82% | 100% | 100% |
| `ancestors` | 60 | 95% | 30% | 52% | 95% | 95% | 28% | 100% | 73% |
| `path` | 150 | 100% | 39% | 39% | 28% | 28% | 100% | 100% | 39% |
| `unlinked` | 510 | 71% | 87% | 87% | 76% | 65% | 87% | 98% | 87% |
| `phrase` | 150 | 40% | 40% | 40% | 40% | 40% | 39% | 97% | 40% |
| `tagged` | 30 | 0% | 0% | 100% | 100% | 100% | 100% | 100% | 100% |
| `missing` | 30 | 27% | 0% | 0% | 0% | 0% | 0% | 0% | 0% |
| `neighbourhood` | 60 | 77% | 0% | 0% | 0% | 0% | 0% | 100% | 0% |
| `filter` | 90 | 99% | 74% | 54% | 50% | 50% | 81% | 100% | 57% |
| `chain` | 90 | 99% | 50% | 66% | 100% | 100% | 54% | 100% | 84% |
| `common` | 60 | 100% | 73% | 73% | 73% | 48% | 98% | 98% | 73% |
| `orphans` | 30 | 100% | 0% | 0% | 0% | 0% | 83% | 83% | 0% |
| `unset` | 30 | 73% | 0% | 0% | 20% | 20% | 0% | 100% | 0% |

*Table C2. Share of questions answered exactly right, by family. The last three columns are the scripts revised afterwards (Section 6.3).*

## References

- Asai, A., Hashimoto, K., Hajishirzi, H., Socher, R. and Xiong, C. (2020). Learning to retrieve reasoning paths over Wikipedia graph for question answering. In *ICLR*.
- Demšar, J. (2006). Statistical comparisons of classifiers over multiple data sets. *Journal of Machine Learning Research*, 7, 1–30.
- Dziatkovskii, A. (2026). When does graph expansion help personal-corpus retrieval? A query-class-stratified evaluation over human-curated wikilink graphs.
- Yang, Z., Qi, P., Zhang, S., Bengio, Y., Cohen, W. W., Salakhutdinov, R. and Manning, C. D. (2018). HotpotQA: a dataset for diverse, explainable multi-hop question answering. In *EMNLP*, 2369–2380.