---
layout: default
title: "The Linked Notes Archive: do command-line tools give the right answer about linked notes?"
---

# The Linked Notes Archive: do command-line tools give the right answer about linked notes?

Aaron Bostrom

## Abstract

Notes kept as linked Markdown files are searched with whatever command-line tools are installed, by people and by coding agents alike. Those tools see text, not links, and when they get a question about links wrong they usually say nothing. We introduce the Linked Notes Archive, an open set of generated vaults with questions whose answers are exact and known in advance, so that anyone can check a tool, a script or a model against them. It has a standard set (45 vaults, 1,833 questions on tidily written notes), a hard set (30 vaults, 2,940 questions, almost all with a trap taken from the many ways that Obsidian and Markdown allow a note to be written) and a format for adding cases by hand. We compare two scripted uses of `grep`, two ways of scripting a graph search, an existing vault tool (talon) and Lorewright, the tool we built. On the standard set, a short script that reads every link in one pass is as accurate as Lorewright: both are exact on every question. Walking the links with `grep` one note at a time is not (mean F1 0.953), nor is talon (0.846 on the 88% of questions it has commands for), which does not see links held in fields. The one-off scripts cost about as much to read as Lorewright (it prints less in 6 of 9 kinds of question, and more in total), and a script saved once and reused is cheaper than Lorewright. On the hard set none of the methods, all written before it was run, is close to perfect. Lorewright answers 83% of the questions exactly and gets 9 of the 57 kinds of trap wrong every time; the scripts answer 64% and 66%, and the two uses of `grep` 69% and 62%. That lead does not survive a revision of the script. With the results in hand, changing how the saved script reads a link brought it to 81%, and a fuller revision of 93 lines to 96%, above Lorewright. Lorewright, repaired in its turn with its list of faults in hand, answers all 2,940, which checks the repair and is not a fresh score. Nothing we tried was right first time, and the archive showed which rules each method lacked. No language model was tested: we measure what each command returns, not what an agent would do with it. The archive, the code and all results are open.

## 1. Introduction

One small vault in the archive has a note called Harbour Bell, and thirteen other notes link to it. Asked which, the obvious command is `grep -rlF '[[Harbour Bell' docs`. It returns sixteen notes. Eleven of them are right. Five hold only an example of a link, in a code block or a comment. Two notes that do link to it are missing, one because the link is written in lower case and one because it is a Markdown link. The command prints no warning, and nothing in its output suggests that anything is wrong.

A linked-note knowledge base (often called an Obsidian-style vault) is a folder of Markdown files. Each note has a name, typed fields in a frontmatter block (`owner: "[[Team Quen]]"`) and prose that links to other notes with `[[Name]]`. The links make a graph, but on disk that graph is spread over many small text files, and there are many ways to write each link. People search such folders with `grep`. Coding agents, which work through a shell, do the same, or write a short script, or call a tool made for vaults if one is installed.

The question we address is which of these give the right answer to questions about linked notes, and how much output has to be read to get it. It cannot be answered well at present, because there is no shared set of vaults and questions on which to compare them. In time series classification the UCR and UEA archives made it possible to compare many algorithms on the same problems, and to say with some confidence which differences were real. We follow that example, and make the following contributions.

- **The Linked Notes Archive.** A standard set of 15 datasets from five domains at three sizes, and a hard set of vaults written to break every method, our own tool included (Section 3). Every answer is computed from the graph that generated the notes, or follows from a stated rule, and a second program that shares no code with the generator reads the written files and must agree.
- **A way to test your own tool and to add cases.** One command runs any program over the archive and reports what it got right, by kind of question and by trap. A new case is one file (Section 3.6).
- **A comparison.** Seven methods on the standard set and five on the hard set, including the two we would expect a sceptic to propose: a script written for the question, and a script written once and kept (Sections 4 to 6). Three revised scripts, written once the results were known, show how much of each difference a few more lines remove (Section 6.3).
- **An account of what fails,** ours first: the traps that Lorewright gets wrong at the version tested (Sections 6.2 and 8).

The remainder of this paper is organised as follows. Section 2 gives the background and related work. Section 3 describes the archive. Section 4 describes the methods and measures. Section 5 presents the results on the standard set and Section 6 those on the hard set. Section 7 looks at search followed by links on a public question set. Section 8 lists the faults the archive has exposed, Section 9 discusses threats to validity, and Section 10 concludes.

## 2. Background and related work

### 2.1 Linked notes

We define a vault as a set of notes, each a Markdown file whose name is its file name without the extension. A note may carry a frontmatter block of fields written in YAML. A field whose value is a link, or a list of links, is a typed link: `parents: ["[[A]]", "[[B]]"]` links the note to A and B through the field `parents`. Links in the prose are untyped. We follow Obsidian's documented behaviour wherever it settles a question. A target is resolved by name without regard to case, so `[[ledger core]]` and `[[Ledger Core]]` are the same link; a link may show other words (`[[Name|words]]`), point at a heading, give a folder, or be written as a Markdown link. A link to a name with no note is an unwritten note, and a note that names another in its prose without a link has an unlinked mention.

### 2.2 Related work

The closest work measures how much context coding agents spend finding things in source code. A study of [936 agent runs](https://dev.to/neko1313_4/how-much-does-context-cost-an-ai-coding-agent-grep-vs-graph-vs-lsp-measured-across-936-runs-33m8) compares grep, a code graph and a language server with live models, scoring answers by set F1. A [preliminary study on language servers](https://arxiv.org/pdf/2608.13568) proposes a way of measuring whether they save agents tokens. Practitioner reports range from [large savings](https://dev.to/daynablackwell/we-measured-it-lsp-saves-ai-agents-5-34x-tokens-vs-grep-427) to [savings in tool calls that do not carry through to cost](https://dev.to/harrisonsec/i-tested-codegraph-on-hono-the-tool-call-savings-reproduce-the-cost-savings-dont-389p), because what a command prints is read again on every later turn. We measure only what is printed once, and say so wherever we report it.

For notes, the IWE project [compared grep with graph tools](https://iwe.md/blog/the-benchmark-that-built-the-tools/) on the LOCOMO conversations, with answers judged by a language model. [Dziatkovskii (2026)](https://tonydzi.github.io/papers/graph-rag-benchmark.pdf) evaluated one-hop link expansion for retrieval over a private vault of 176,000 files, with relevance judged by language models; the corpus is not released. Following links to find a second document is well established for questions over Wikipedia: Asai et al. (2020) retrieved paths over its hyperlink graph for HotpotQA (Yang et al., 2018), whose questions were themselves made from pairs of linked pages. Retrieval with graphs built from text by a model ([1](https://arxiv.org/abs/2502.11371), [2](https://arxiv.org/abs/2506.05690), [3](https://arxiv.org/abs/2604.09666)) is a different problem, since here the graph is written by the vault's authors.

Several command-line tools for Obsidian vaults exist, among them talon, obsidian-cli-inspector, obsidian-graph-query and qmd. We know of no comparison of them on common problems, and of no public set of linked notes with exact answers. Our comparison over many problems follows the time series classification bake off (Bagnall et al., 2017) and the recommendations of Demšar (2006).

## 3. The Linked Notes Archive

### 3.1 Generating vaults with known answers

Real vaults leave open what the right answer is, so every dataset in the archive is generated. The generator takes a profile, a size and a resample number and builds the knowledge base as a graph first: which notes exist, of which kind, and which note links to which through which field. It then writes the graph as Markdown notes and `.types/` schema files, and computes the true answers from the graph, not from the written files. A test suite checks the other direction: an independent reader parses the written notes and must recover exactly the backlinks, unwritten notes and phrase locations in the truth.

### 3.2 The standard set

The standard set asks what each kind of question costs when notes are written one tidy way. It has five profiles, each a different kind of knowledge base with its own kinds of note and typed fields (Table 1), at 200, 1,000 and 5,000 notes, giving 15 datasets named by profile and size (for example `CodeDocs1000`). Each has three resamples drawn with different seeds, giving 45 vaults.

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

Real vaults are untidy in ways that defeat simple tools, so the generator writes the following on purpose, in fixed proportions. Of links in prose, 45% are plain `[[Name]]`, 15% show other words, 10% show an alias and 8% use another case. One note in ten has an alias. Of mentions in prose, 22% name a note without linking it, and in 15% of linked sentences the name is said again in plain words on the same line. Some notes have names that occur inside the names of others, about 6% of notes link to a note nobody has written, and a few notes are hubs that a large share of the vault links to. Notes whose names contain dots (`v1.2.0`) or other punctuation appear in the product-support profile.

### 3.3 Questions

A family is a kind of question defined on the graph alone, so every family runs unchanged on every profile (Table 3). On each resample we draw five questions of each family with a fixed seed (one of `missing`, which has a single answer per vault), giving 1,833 in all. A problem is one resample and one family, giving 405 problems. How often each kind is asked in practice is not known, so an average over the families is an average over our choice of questions; we therefore report results by family beside every total.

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

The hard set asks who still gets the answer right when the notes are not tidy. It uses the same five profiles at about 300 and 2,000 notes with three resamples each: 30 vaults with 98 questions each, 2,940 in all. The vault is again made as a graph first. Each link, field and mention is then written in a form chosen on purpose, and each question is labelled with the trap it turns on and the rule that settles its answer, with a reference to Obsidian's manual or the YAML specification where one of those decides it. The 57 traps fall into nine groups:

- **Ways to write a link:** another case, other words shown, a heading or a block, a folder, `.md`, an embedded note, a Markdown link, a link in a table, a callout, a heading or a comment.
- **Things that only look like a link:** links in inline, fenced and indented code, escaped brackets, web addresses, comments in YAML.
- **Names:** pairs a letter or a mark apart (`Vel Harrow` and `Vel-Harrow`), names that hold marks a shell or a pattern gives meaning to (`C++ Vel`, `Q&A (Vel)`), and two notes with one name in different folders.
- **Ways to write a field:** a list on one line or several, single quotes, a byte order mark, Windows line ends, the five ways of leaving a field empty, prose that contradicts the field, and text in the body that looks like a second set of fields.
- **Loops, long routes and several steps:** links that go round in a circle, the farthest pair found in the vault, routes made of unusual links, and questions that need three fields followed in turn.
- **Names said without a link:** beside a link on the same line, by alias, across a line end, and inside a longer name.
- **Phrases** that are partly bold, partly a link, or broken over two lines.
- **Tags** beside longer tags and tags in code.
- **Questions whose answer is none:** no route, no match, an empty field, a note that does not exist but nearly does.

It adds five families to the nine: following three named fields in turn, notes that link to both of two others, notes that nothing links to, notes with an empty field, and notes with a tag. Forms whose meaning we could not settle are left out: links in HTML comments and maths, accents stored two ways, and a bare `[[Name]]` when two notes share that name. One trap rests on thinner evidence than the rest: that links in `%%` comments count follows a bug report on Obsidian's forum, not its manual.

### 3.5 Checking the answers

An archive that compares our own tool with others must not take its answers from that tool. Answers come from the graph, before any file is written. For the hard set a second program, which parses the finished files with a standard YAML library and the stated rules and shares no code with the generator, answers every question again; the two agree on all 2,940. This also shows that every question can be answered from the files by a program that knows all the rules.

### 3.6 Using it and adding to it

The vaults are rebuilt byte for byte from a seed, with published checksums. One command runs any program over the archive, passing each question as a line of JSON and scoring the answer; answers made elsewhere, by a language model for example, can be scored from a file. A case written by hand is one JSON file holding the notes, the questions, the answers and the rule behind each, and the second program must agree with it before it is accepted. Each hard vault also has four questions that no search can settle alone (a fact that a later note replaces, a denial, something no note says, and a note that gives the reader orders). These are published for runs with a model and are not scored here. Everything is invented and released under the MIT licence. Appendix A gives the commands.

## 4. Methods and measures

### 4.1 Methods compared

Each method answers from the output of real shell commands run in the vault. The answer is taken from that output by code, without error, so what is measured is what the commands return and not how well anyone reads it.

- **Literal grep.** A script of `find`, `grep` and `cat` that searches for links in the exact case of the note's name, compares link targets and file names as written, and discards any line that links the note when looking for plain mentions.
- **Link-aware grep.** The same script with three allowances for the ways a link can be written: case is ignored when searching for links, targets and file names are compared in lower case, and links are cut out of a line before deciding whether it also names the note. Both follow links one note at a time, by breadth-first search with a budget of 400 commands per question.
- **One-off script.** One script per question, as someone who writes code would do it: a single pipeline where that is enough and otherwise a Python program of about twelve lines that reads every link in the vault once and searches the graph in memory. The whole script is counted as part of the cost, every time.
- **Saved script.** The same idea written once as a file of 82 lines that answers every family and is kept, so that each question is one short command. Its text (1,100 tokens) is a one-time cost, reported apart.
- **talon.** An open-source vault command line (talon 0.4.6, MIT licence), used as its own agent guide says, in its lexical mode. It has no command for unlinked mentions and is scored on the other eight families. It was not available to us when the hard set was run.
- **Lorewright.** One or a few Lorewright commands per question, costed on their plain-text output, and separately on their longer JSON output. The version is 2.0.10-pre.156, a published build.

We wrote the scripts and Lorewright. The scripts were written with the notes' format in hand, and each is exact on small tidy vaults of every profile (a test checks this), but they are first attempts and not the best that could be written: the one-off script, for example, will take a field from the body of a note. Section 6.3 reports revised versions. Appendix B lists what each runs.

**What was fixed when.** The scripts and the way Lorewright is called were written before any method was run on the hard set, though they entered the repository in the same commit as the set, so its history cannot show the order. We then looked at the first results and corrected faults in our own harness, for every method alike: an answer was marked wrong when it gave a note's folder with its name, and when a walk round a loop listed its own start. We also corrected a quoting fault in the one-off script. Lorewright itself was not changed, and the results below are those of the published build. The revised scripts of Section 6.3 were written after all of this, with the traps and the results known, and are never mixed with the others.

### 4.2 Measures

Accuracy is the precision, recall and F1 of the answer set against the true set; a number scores 1 if exact and 0 otherwise. On the hard set we report the share of questions answered exactly right, since a list with one wrong name in it is not a right answer. A wrong answer is *silent* when the method gave it with no sign of trouble: no command printed an error, and no budget ran out.

Cost is the number of tokens in every command and its output, counted once with the o200k_base encoding. It is not what an agent pays. It leaves out the instructions an agent needs to use a tool, the reading of earlier output again on later turns, and any mistakes a model makes on the way. Lorewright's own instructions for agents are 5,315 tokens long, although they cover much more than search.

### 4.3 Comparing methods over problems

On the standard set we follow Demšar (2006): methods are ranked on each problem by mean F1 and by median tokens, and average ranks are compared with the Friedman test and the Nemenyi post-hoc test at alpha 0.05, shown as critical difference diagrams. With this many problems almost any steady difference is significant, and the vaults repeat the same nine kinds of question, so we give the size of each difference and the number of families it holds in before any test. We do no significance test on the hard set, whose traps we chose.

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

Lorewright and both scripts answered every question exactly (Table 4). Reading all the links once is enough: on tidy notes there is no accuracy to be gained from a dedicated tool over a correct script. Link-aware grep failed where it had to follow links. It answered 1.00 of path questions at 200 notes, 0.67 at 1,000 and 0.21 at 5,000, each time because it ran out of commands. This is a fault of walking one note at a time, not of text search. Literal grep also lost links written in another case and mentions on a line that links the note. talon was exact on fields, phrases and unwritten notes but not on links: its graph is built from the prose alone, so links held in fields are missing from its backlinks and its routes.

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

How much Lorewright saves depends almost wholly on what it is compared with (Table 5). Against link-aware grep the total is 24.0x as large, but that figure is made by the few families in which `grep` has to walk the graph. Against a one-off script the median is 1.3x and the total 0.76x: Lorewright has the lower median in 6 of 9 families, and saves a median of 13 tokens a question. The one-off script is also ahead on average rank (Table 7), though not significantly. Neither is clearly cheaper: Lorewright prints less on the typical question, the script less in total. Against the saved script Lorewright loses. The script's median output is 0.38x of Lorewright's, its total 0.38x, and Lorewright has the lower median in 0 of 9 families. The saved script is, in effect, a small graph tool that prints only names, and its 1,100 tokens are fewer than the 5,315 of Lorewright's instructions.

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

Lorewright prints most where the answer is a list (Table 6). For `refs`, `phrase` and `missing` it prints the line or field in which each hit stands, which is useful to a reader and wasted on a program that wants the names.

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

Lorewright reads the vault afresh on every command and keeps no index. Every command grows no faster than the vault (Table 9). A single `grep -r` pass is faster than any of them. `find` is the slowest by far. In the build we timed a day earlier it took 424 ms at 20,000 notes, a tenth of the time here; since then it has ranked its results. We count that as a fault to be put right, not as the price of ranking.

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

No method does well (Table 10). Lorewright answers 83% of the questions exactly, the best of the five, and the others lie between 62% and 69%. The scripts that were exact on tidy notes are no longer better than `grep`: their graph search is sound, but it runs on links read by one simple pattern. These figures depend on how many questions we wrote about each trap. Counting every trap equally gives 81% for Lorewright, 54% and 57% for the scripts and 58% and 47% for the two uses of `grep`. Nor are the traps separate faults, since a few missing rules can fail many of them: a revision of link reading alone clears 15 of the 24 traps that the saved script always failed (Section 6.3).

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

The largest gaps are in loops, long routes and several steps, and in how links are written (Table 11). The first is partly the second: when only its reading of links is revised, the saved script goes from 37% to 60% on loops and routes, and answers every question about routes. What is left there comes from how it reads fields. A pattern that looks for `[[Name` misses a link that gives a folder, a Markdown link, and a link in a table that ends in `\|`, and it counts every link inside code. These are a handful of rules, and Section 6.3 shows how little it takes to add them once one knows they are needed.

Lorewright is not best throughout. Link-aware grep answers 182 questions exactly that Lorewright gets wrong. It is more reliable at reading one field of one note (100% against 92%) and at finding a tag (100% against 0%), and both scripts are better at finding a name said without a link. Table C2 gives every family.

Nearly all the wrong answers are silent. Lorewright gave 498 of its 502 wrong answers with no error or warning, and it is the method best placed to warn: it parses each file, and could say that a name is shared by two notes or that a file's fields could not be read. The scripts only print names, so that all their wrong answers are silent follows from how they are built. For the reader the effect is the same. A plausible list of names comes back, and only someone who already knows the answer can tell.

### 6.2 Where Lorewright fails

Lorewright never failed 38 of the 57 traps, failed 10 some of the time, and failed 9 every time. The full table is in Appendix C. These are its faults at the version tested:

- it counts a link in an indented code block, although it rightly ignores inline and fenced code;
- it reads a YAML comment as part of the field above it, so a link in the comment counts, and a note whose `components` line is followed by one is no longer found by its kind;
- when two notes share a name, a Markdown link that gives the folder is taken to mean the first of them, although a `[[Folder/Name]]` link is followed correctly;
- it does not read the fields of a file that starts with a byte order mark;
- it keeps both apostrophes of a name written in single quotes (`'[[What''s Vel]]'`), so the link is lost and the name is reported as unwritten;
- `mentions` never finds a name that begins or ends in a mark, such as `Q&A (Vel)`, nor a name broken over two lines;
- `find` misses a phrase that is broken over two lines, partly bold or partly a link;
- a search for one tag also returns longer tags that contain it (`salt` finds `#salted`);
- `get` and `mentions` take a note name that starts with a dash for an option, and stop with an error unless `--` is put before it; `refs` takes the name as it stands and fails with the `--`.

The scripts beat it on several of these. A pattern that knows nothing about word boundaries finds `Q&A (Vel)`, and one that ignores the structure of the file is not troubled by a byte order mark.

### 6.3 The scripts, revised

The scripts above were first attempts. The archive is public, and anyone may read what a script got wrong and mend it, so we did the same. An adversarial review of this paper, which we ran with a language model, revised the saved script twice, and we revised the one-off script. **All three were written with the traps and the results in hand.** They are tuned to this set, and they show what can be reached, not what someone would write unprompted. Section 6.4 does the same for Lorewright.

- **Links fixed.** Only the reading of a link is changed: folders, `.md`, Markdown links, links in tables, code, YAML comments and the byte order mark. Code is cut out before anything is read, which mends the tag trap too.
- **Links, fields and phrases fixed.** The same, with fields read by a YAML library (PyYAML, which has to be installed), and phrases, aliases and tags handled.
- **One-off, fields fixed.** A field is looked for in the frontmatter only, and a list need not be indented. Its reading of links is not changed.

| method | written | lines | tokens to write | exactly right | traps counted equally | traps always failed | median tokens per question |
|---|---|---|---|---|---|---|---|
| Lorewright (text) | before |  |  | 83% | 81% | 9 | 75 |
| saved script | before | 82 | 1,100 | 64% | 54% | 24 | 24 |
| saved script, links fixed | afterwards | 88 | 1,265 | 81% | 80% | 9 | 24 |
| saved script, links, fields and phrases fixed | afterwards | 93 | 1,472 | 96% | 96% | 2 | 26 |
| one-off script | before |  |  | 66% | 57% | 23 | 81 |
| one-off script, fields fixed | afterwards |  |  | 70% | 59% | 22 | 82 |

*Table 12. The hard set: first attempts and scripts revised afterwards. Tokens to write are the text of a saved script, paid once; a one-off script's text is in its cost per question.*

Six more lines take the saved script from 64% to 81%, within a few points of Lorewright, at a third of its output. The fuller revision, at 93 lines, reaches 96% and is ahead of Lorewright by a wide margin. All three are still exact on all 1,833 questions of the standard set. Lorewright's lead on the hard set is therefore a lead over scripts whose authors had not yet met these traps, and no more than that. What it saves is the work of finding out which rules are needed, and on the evidence of Section 6.2 it had not found them all either.

### 6.4 Lorewright, repaired

The faults in Section 6.2 were then mended, in version 2.0.17-pre.163, working from that list and with the hard set to run against. The same version added `--names`, which prints only the names in an answer, and its instructions now tell an agent to use it whenever names are all that is wanted. **This is a repair check and not a fresh score.** It stands beside the first result and does not replace it. We also made 30 new vaults, with seeds not used before, and ran the first build, the repaired build and the scripts on them. They hold the same kinds of trap, so they show whether a repair fits more than the vaults it was tested on, and not how a method would meet a trap of a new kind.

| method | hard set | 30 fresh vaults | standard set | median tokens, standard set | total tokens, standard set |
|---|---|---|---|---|---|
| Lorewright (text), first build | 83% | 83% | 100% | 85 | 397,701 |
| Lorewright (text), repaired | 100% | 100% | 100% | 85 | 397,701 |
| Lorewright (names only), repaired | 100% | 100% | 100% | 45 | 178,914 |
| saved script, first version | 64% | 64% | 100% | 28 | 150,307 |
| saved script, links, fields and phrases fixed | 96% | 96% | 100% | 28 | 150,307 |
| one-off script, first version | 66% | 66% | 100% | 103 | 304,021 |

*Table 13. Share of questions answered exactly right before and after repair, and the output on the standard set. Lorewright's `chains`, used for routes, has no names-only form and is counted as text.*

The repaired Lorewright answers every question on both sets of vaults, and the scripts score on the fresh vaults what they scored on the first. We take little from a perfect score on a test one has repaired against, beyond that the listed faults are gone. A build made during the repair already answered all 2,940 while it read `score: -5` as 5 and wrote numbers back into notes as quoted text. No question here caught either; separate tests did, and both were mended before the version reported. The archive tests reading, and only what its questions ask about. It says nothing on whether a tool changes notes safely. A set that every rule-following program can pass, as our checking program does, now separates the methods less than new cases would.

The change in cost is the more useful result. Asked for names only, Lorewright's median on the standard set falls from 85 tokens to 45. It is then below the one-off script in 9 of 9 families, and below the saved script in 0: a script that is kept still prints less (28). Most of the gap we reported in Section 5.2 was the text that Lorewright printed around each name. Its instructions have also been cut, from 5,315 tokens to 1,617 for the file an agent always reads. The reference beside it, read when needed, grew from 13,742 to 14,717. On the hard set, names-only output has a median of 32 tokens and a total of 221,748, and the fuller saved script 26 and 180,733, so the script is cheaper there too. Lastly, `find` at 20,000 notes takes 452 ms where it took 4,422.

## 7. Search, then links

The archive's questions name the note they are about. People more often ask in words of their own. In a separate study we compared Lorewright's search by meaning, ranked word search, talon with an embedding model and others on six public question sets; the results are in the repository ([MEANING.md](https://github.com/ABostrom/lorewright/blob/main/bench/results/2026-12-22-meaning/MEANING.md)). Its short summary is that a neural embedding model was the most accurate, and that Lorewright's search by meaning was about as good as ranked word search and no better. One part of it concerns links and belongs here.

HotpotQA's bridge questions each need two Wikipedia paragraphs. We made its paragraphs into a vault of 2,500 notes, writing a link wherever one paragraph names the title of another, and compared a search alone with the same search followed by a step along the links of the best three notes. Over all 200 questions, following links raised the share with both paragraphs in the first ten from 73.0% to 95.5% for ranked word search. That figure flatters the method. The questions were made by sampling pairs of pages joined by a hyperlink, so most pairs are linked in our vault as well. Table 14 separates them.

| Both in the first ten | linked pairs (169) | unlinked pairs (31) |
|---|---|---|
| Search by meaning | 0.680 | 0.710 |
| Ranked find | 0.710 | 0.839 |
| Meaning + links | 0.893 | 0.742 |
| Find + links | 0.988 | 0.774 |
| grep | 0.533 | 0.548 |
| bge-small (reference) | 0.740 | 0.677 |

*Table 14. HotpotQA: share of questions with both paragraphs in the first ten, by whether the two paragraphs are linked in the vault.*

The whole gain comes from the linked pairs. On the 31 pairs with no link between them, following links did slightly worse than ranked search alone, since notes brought in by links push others out, although 31 questions are too few to be sure. The finding is therefore narrow: when the second note is one link away from the first, following links finds it for three more short commands. When it is not, there is nothing to gain. This agrees with earlier work on the same questions (Asai et al., 2020).

## 8. Faults the archive has exposed

The archive has been most useful to us as a test of Lorewright. While the standard set was being built it exposed two faults: `mentions` counted a name said inside a longer name, and links to notes whose names hold a dot (`[[v1.2.0]]`) did not resolve. Both were fixed before the standard results reported here, which is one reason those results are exact. The hard set has now exposed those listed in Section 6.2, and a run for speed the slow `find` of Section 5.3. They stand in the results as found, and the figures after repair are given beside them (Section 6.4).

It also exposed faults in our own scripts. Link-aware grep at first located notes with a case-sensitive `find`, and ran two commands it did not need. Both were corrected and the methods run again. An earlier version of this comparison had no scripted methods other than `grep`, and reported that Lorewright read a small fraction of the tokens that text search did. That was true of the methods compared and misleading about the choice a reader has. Adding the scripts removed most of the difference in cost, and revising them removed the difference in accuracy.

## 9. Threats to validity

**No model in the loop.** Nothing here shows what an agent would do. A live agent may write a worse script than ours, or a better one; may notice that an answer looks wrong; and pays for output again on later turns.

**We wrote almost everything.** Lorewright, the archive and all the scripts are ours; only talon is not. We chose the traps, and we know what Lorewright handles, so the hard set may favour it without our meaning it to. The hand-written case came from an adversarial review, run with a language model whose task was to break the comparison. The overall percentages on the hard set describe our choice of traps and should not be read as rates in real vaults. Cases from others are the remedy, and the reason the format is simple.

**The questions match Lorewright's commands.** Most families were chosen because a vault tool ought to answer them, and Lorewright has a command for each. That it is exact on tidy notes is close to being true by construction.

**The scripts know the format.** They were written with the generator known, and the revised ones with the traps known as well. A script written from a glance at a few notes would probably do worse, which we have not measured.

**Only reading is tested.** No question asks a tool to change a note, so a perfect score is no evidence that a tool writes, renames or moves notes safely.

**Traps share causes.** The number of traps a method always fails is not a number of separate faults, and should not be read as one.

**Generated notes.** The prose is plainer and the structure more regular than in real vaults. The traps come from Obsidian's manual, the YAML and Markdown rules, and faults seen in real use, but how often each occurs in practice is not known. We have one example, which does not settle it. In a private vault of 686 notes with 3,738 linked pairs we asked of every note what links to it, with our checking program (Section 3.5) as the judge. The first build of Lorewright was exact on all 686 notes, the saved script and link-aware `grep` on 557 and literal `grep` on 540. The saved script with its link reading revised, written after the hard set's results were known but before it was run on this vault, was also exact on all 686. Real trouble here was rare and clumped, not spread out as on the hard set: 123 of the saved script's 144 wrong pairs came from a single generated note whose links stand in a code block, and without that note it is exact on 680 and literal `grep` on 663. This is one vault and one kind of question, and Lorewright was in use on that vault while it was being developed, so its own score is not independent evidence. The vault cannot be shared, so this is the one result here that a reader cannot repeat.

**talon's results are from an earlier run.** Its answers on the standard set were recorded with the same version on the same vaults, whose checksums match, and were not run again. It has not been run on the hard set.

**Statistics.** Questions within a vault are not independent, and all the vaults ask the same nine kinds of question. The rank tests treat a vault and a kind of question as one problem, which overstates how many independent problems there are.

## 10. Conclusions and future work

We have introduced the Linked Notes Archive, an open set of linked-note vaults with exact answers, and used it to test command-line tools and scripts, including our own. On tidily written notes a correct script that reads every link in one pass is as accurate as a dedicated tool, and if it is kept and reused it is cheaper. On notes written to be difficult, every method written in advance failed often and almost always silently. Lorewright failed least, a script revised with the results in hand did better, and Lorewright repaired in the same way answered every question, which checks the repair and is not a fresh score.

The finding we would build on does not depend on who is ahead. Nothing here was right first time: not `grep`, not the scripts, not our own tool. The archive showed which rules each was missing. It took a script from 64% to 96% and found faults in Lorewright that its own tests had not. That is the use we hope others will make of it. How often real vaults hold such notes is a separate question, which generated notes cannot answer.

For anyone who searches linked notes with an agent today, the practical advice is to have it read every link in one pass rather than walk from note to note, to keep the script, and to check it against the hard set or a list of the forms in Section 3.4. A vault tool gives the same without the writing, if its rules are right. For anyone who builds one, the advice is to read the links held in fields, to test every way a link can be written, to warn when a file or a name is in doubt, and to offer output that is only names.

The next step is to give the same questions to live models, with and without each tool, and to score their answers. The archive's questions are already worded in plain English, and those that need a reader are set apart for it. We would also like cases from other people, above all ones that every method here gets wrong. The repaired methods now pass most of what we thought of, so the next hard set has to come from elsewhere.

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
- Bagnall, A., Lines, J., Bostrom, A., Large, J. and Keogh, E. (2017). The great time series classification bake off: a review and experimental evaluation of recent algorithmic advances. *Data Mining and Knowledge Discovery*, 31(3), 606–660.
- Dau, H. A., Bagnall, A., Kamgar, K., Yeh, C.-C. M., Zhu, Y., Gharghabi, S., Ratanamahatana, C. A. and Keogh, E. (2019). The UCR time series archive. *IEEE/CAA Journal of Automatica Sinica*, 6(6), 1293–1305.
- Demšar, J. (2006). Statistical comparisons of classifiers over multiple data sets. *Journal of Machine Learning Research*, 7, 1–30.
- Dziatkovskii, A. (2026). When does graph expansion help personal-corpus retrieval? A query-class-stratified evaluation over human-curated wikilink graphs.
- Thakur, N., Reimers, N., Rücklé, A., Srivastava, A. and Gurevych, I. (2021). BEIR: a heterogeneous benchmark for zero-shot evaluation of information retrieval models. In *NeurIPS Datasets and Benchmarks*.
- Yang, Z., Qi, P., Zhang, S., Bengio, Y., Cohen, W. W., Salakhutdinov, R. and Manning, C. D. (2018). HotpotQA: a dataset for diverse, explainable multi-hop question answering. In *EMNLP*, 2369–2380.