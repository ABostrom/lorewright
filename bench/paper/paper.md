# The Linked Notes Archive: do command-line tools give the right answer about linked notes?

{{author}}

## Abstract

Notes kept as linked Markdown files are searched with whatever command-line tools are installed, by people and by coding agents alike. Those tools see text, not links, and when they get a question about links wrong they usually say nothing. We introduce the Linked Notes Archive, an open set of generated vaults with questions whose answers are exact and known in advance, so that anyone can check a tool, a script or a model against them. It has a standard set ({{n_vaults}} vaults, {{n_questions}} questions on tidily written notes), a hard set ({{n_hard_vaults}} vaults, {{n_hard}} questions, almost all with a trap taken from the many ways that Obsidian and Markdown allow a note to be written) and a format for adding cases by hand. We compare two scripted uses of `grep`, two ways of scripting a graph search, an existing vault tool (talon) and Lorewright, the tool we built. On the standard set, a short script that reads every link in one pass is as accurate as Lorewright: both are exact on every question. Walking the links with `grep` one note at a time is not (mean F1 {{f1_grep}}), nor is talon ({{f1_talon}} on the {{talon_cover}} of questions it has commands for), which does not see links held in fields. The one-off scripts cost about as much to read as Lorewright (it prints less in {{fam_one}} of {{fams_one}} kinds of question, and more in total), and a script saved once and reused is cheaper than Lorewright. On the hard set no method is close to perfect. Lorewright answers {{hard_lw}} of the questions exactly, the scripts {{hard_saved}} and {{hard_one}}, and the two uses of `grep` {{hard_grep}} and {{hard_naive}}. Lorewright gets {{never_lw}} of the {{n_traps}} kinds of trap wrong every time. Of all the wrong answers, nearly every one came with no error or warning. No language model was tested: we measure what each command returns, not what an agent would do with it. The archive, the code and all results are open.

## 1. Introduction

One small vault in the archive has a note called Harbour Bell, and thirteen other notes link to it. Asked which, the obvious command is `grep -rlF '[[Harbour Bell' docs`. It returns sixteen notes. Eleven of them are right. Five hold only an example of a link, in a code block or a comment. Two notes that do link to it are missing, one because the link is written in lower case and one because it is a Markdown link. The command prints no warning, and nothing in its output suggests that anything is wrong.

A linked-note knowledge base (often called an Obsidian-style vault) is a folder of Markdown files. Each note has a name, typed fields in a frontmatter block (`owner: "[[Team Quen]]"`) and prose that links to other notes with `[[Name]]`. The links make a graph, but on disk that graph is spread over many small text files, and there are many ways to write each link. People search such folders with `grep`. Coding agents, which work through a shell, do the same, or write a short script, or call a tool made for vaults if one is installed.

The question we address is which of these give the right answer to questions about linked notes, and how much output has to be read to get it. It cannot be answered well at present, because there is no shared set of vaults and questions on which to compare them. In time series classification the UCR and UEA archives made it possible to compare many algorithms on the same problems, and to say with some confidence which differences were real. We follow that example, and make the following contributions.

- **The Linked Notes Archive.** A standard set of {{n_datasets}} datasets from five domains at three sizes, and a hard set of vaults written to break every method, our own tool included (Section 3). Every answer is computed from the graph that generated the notes, or follows from a stated rule, and a second program that shares no code with the generator reads the written files and must agree.
- **A way to test your own tool and to add cases.** One command runs any program over the archive and reports what it got right, by kind of question and by trap. A new case is one file (Section 3.6).
- **A comparison.** Seven methods on the standard set and five on the hard set, including the two we would expect a sceptic to propose: a script written for the question, and a script written once and kept (Sections 4 to 6).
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

The standard set asks what each kind of question costs when notes are written one tidy way. It has five profiles, each a different kind of knowledge base with its own kinds of note and typed fields (Table 1), at 200, 1,000 and 5,000 notes, giving {{n_datasets}} datasets named by profile and size (for example `CodeDocs1000`). Each has three resamples drawn with different seeds, giving {{n_vaults}} vaults.

{{table:profiles}}

*Table 1. The five profiles. Shares are of notes at 1,000 notes.*

{{table:datasets}}

*Table 2. The standard datasets, with notes and resolved links averaged over the three resamples.*

Real vaults are untidy in ways that defeat simple tools, so the generator writes the following on purpose, in fixed proportions. Of links in prose, 45% are plain `[[Name]]`, 15% show other words, 10% show an alias and 8% use another case. One note in ten has an alias. Of mentions in prose, 22% name a note without linking it, and in 15% of linked sentences the name is said again in plain words on the same line. Some notes have names that occur inside the names of others, about 6% of notes link to a note nobody has written, and a few notes are hubs that a large share of the vault links to. Notes whose names contain dots (`v1.2.0`) or other punctuation appear in the product-support profile.

### 3.3 Questions

A family is a kind of question defined on the graph alone, so every family runs unchanged on every profile (Table 3). On each resample we draw five questions of each family with a fixed seed (one of `missing`, which has a single answer per vault), giving {{n_questions}} in all. A problem is one resample and one family, giving {{n_problems_all}} problems. How often each kind is asked in practice is not known, so an average over the families is an average over our choice of questions; we therefore report results by family beside every total.

{{table:families}}

*Table 3. The nine families of the standard set. Simple questions concern one note or one search; multi-hop questions follow links; vault-wide questions have one answer for the whole vault.*

### 3.4 The hard set

The hard set asks who still gets the answer right when the notes are not tidy. It uses the same five profiles at about 300 and 2,000 notes with three resamples each: {{n_hard_vaults}} vaults with 98 questions each, {{n_hard}} in all. The vault is again made as a graph first. Each link, field and mention is then written in a form chosen on purpose, and each question is labelled with the trap it turns on and the rule that settles its answer, with a reference to Obsidian's manual or the YAML specification where one of those decides it. The {{n_traps}} traps fall into nine groups:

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

An archive that compares our own tool with others must not take its answers from that tool. Answers come from the graph, before any file is written. For the hard set a second program, which parses the finished files with a standard YAML library and the stated rules and shares no code with the generator, answers every question again; the two agree on all {{n_hard}}. This also shows that every question can be answered from the files by a program that knows all the rules.

### 3.6 Using it and adding to it

The vaults are rebuilt byte for byte from a seed, with published checksums. One command runs any program over the archive, passing each question as a line of JSON and scoring the answer; answers made elsewhere, by a language model for example, can be scored from a file. A case written by hand is one JSON file holding the notes, the questions, the answers and the rule behind each, and the second program must agree with it before it is accepted. Each hard vault also has four questions that no search can settle alone (a fact that a later note replaces, a denial, something no note says, and a note that gives the reader orders). These are published for runs with a model and are not scored here. Everything is invented and released under the MIT licence. Appendix A gives the commands.

## 4. Methods and measures

### 4.1 Methods compared

Each method answers from the output of real shell commands run in the vault. The answer is taken from that output by code, without error, so what is measured is what the commands return and not how well anyone reads it.

- **Literal grep.** A script of `find`, `grep` and `cat` that searches for links in the exact case of the note's name, compares link targets and file names as written, and discards any line that links the note when looking for plain mentions.
- **Link-aware grep.** The same script with three allowances for the ways a link can be written: case is ignored when searching for links, targets and file names are compared in lower case, and links are cut out of a line before deciding whether it also names the note. Both follow links one note at a time, by breadth-first search with a budget of 400 commands per question.
- **One-off script.** One script per question, as someone who writes code would do it: a single pipeline where that is enough and otherwise a Python program of about twelve lines that reads every link in the vault once and searches the graph in memory. The whole script is counted as part of the cost, every time.
- **Saved script.** The same idea written once as a file of {{helper_lines}} lines that answers every family and is kept, so that each question is one short command. Its text ({{tok_helper}} tokens) is a one-time cost, reported apart.
- **talon.** An open-source vault command line (talon 0.4.6, MIT licence), used as its own agent guide says, in its lexical mode. It has no command for unlinked mentions and is scored on the other eight families. It was not available to us when the hard set was run.
- **Lorewright.** One or a few Lorewright commands per question, costed on their plain-text output, and separately on their longer JSON output. The version is {{lw_version}}, a published build.

We wrote the scripts and Lorewright. The scripts were written with the notes' format in hand, and each is exact on small tidy vaults of every profile (a test checks this), so they are what a person who knows the format would write on a good day. Appendix B lists what each runs.

**What was fixed when.** The scripts and the way Lorewright is called were written and committed before any method was run on the hard set. We then looked at the first results and corrected faults in our own harness, for every method alike: an answer was marked wrong when it gave a note's folder with its name, and when a walk round a loop listed its own start. We also corrected a quoting fault in the one-off script. Lorewright itself was not changed, and the results below are those of the published build.

### 4.2 Measures

Accuracy is the precision, recall and F1 of the answer set against the true set; a number scores 1 if exact and 0 otherwise. On the hard set we report the share of questions answered exactly right, since a list with one wrong name in it is not a right answer. A wrong answer is *silent* when the method gave it with no sign of trouble: no command printed an error, and no budget ran out.

Cost is the number of tokens in every command and its output, counted once with the o200k_base encoding. It is not what an agent pays. It leaves out the instructions an agent needs to use a tool, the reading of earlier output again on later turns, and any mistakes a model makes on the way. Lorewright's own instructions for agents are {{tok_skill}} tokens long, although they cover much more than search.

### 4.3 Comparing methods over problems

On the standard set we follow Demšar (2006): methods are ranked on each problem by mean F1 and by median tokens, and average ranks are compared with the Friedman test and the Nemenyi post-hoc test at alpha 0.05, shown as critical difference diagrams. With this many problems almost any steady difference is significant, and the vaults repeat the same nine kinds of question, so we give the size of each difference and the number of families it holds in before any test. We do no significance test on the hard set, whose traps we chose.

## 5. Results on the standard set

### 5.1 Accuracy

{{table:headline}}

*Table 4. Accuracy and output over the {{n_questions}} questions of the standard set.*

Lorewright and both scripts answered every question exactly (Table 4). Reading all the links once is enough: on tidy notes there is no accuracy to be gained from a dedicated tool over a correct script. Link-aware grep failed where it had to follow links. It answered {{path_f1_200}} of path questions at 200 notes, {{path_f1_1000}} at 1,000 and {{path_f1_5000}} at 5,000, each time because it ran out of commands. This is a fault of walking one note at a time, not of text search. Literal grep also lost links written in another case and mentions on a line that links the note. talon was exact on fields, phrases and unwritten notes but not on links: its graph is built from the prose alone, so links held in fields are missing from its backlinks and its routes.

![Figure 1](cd-accuracy.svg)

*Figure 1. Critical difference diagram of accuracy (mean F1) over the {{n_problems}} problems that every method can attempt. Methods joined by a bar are not significantly different.*

### 5.2 Output to read

{{table:ratios}}

*Table 5. Tokens each method printed against Lorewright (text) on the same questions. Above 1x, Lorewright printed less.*

How much Lorewright saves depends almost wholly on what it is compared with (Table 5). Against link-aware grep the total is {{total_grep}} as large, but that figure is made by the few families in which `grep` has to walk the graph. Against a one-off script the median is {{ratio_one}} and the total {{total_one}}: Lorewright has the lower median in {{fam_one}} of {{fams_one}} families, and saves a median of {{saves_one}} tokens a question. On the total and on average rank (Table 7) the one-off script is ahead, the second not by a significant margin. We call it even. Against the saved script Lorewright loses. The script's median output is {{ratio_saved}} of Lorewright's, its total {{total_saved}}, and Lorewright has the lower median in {{fam_saved}} of {{fams_saved}} families. The saved script is, in effect, a small graph tool that prints only names, and its {{tok_helper}} tokens are fewer than the {{tok_skill}} of Lorewright's instructions.

{{table:family}}

*Table 6. Median tokens per question by family. A mean F1 below 1 is given in brackets.*

![Figure 2](tokens-by-family.svg)

*Figure 2. Median tokens read per question by family and method (log scale; whiskers are 95% bootstrap intervals).*

Lorewright prints most where the answer is a list (Table 6). For `refs`, `phrase` and `missing` it prints the line or field in which each hit stands, which is useful to a reader and wasted on a program that wants the names.

{{table:ranks}}

*Table 7. Average ranks over problems, with the Friedman statistic, the Iman-Davenport F statistic and the critical difference for the Nemenyi test.*

![Figure 3](cd-cost.svg)

*Figure 3. Critical difference diagram of cost (median tokens read) over {{n_problems}} problems.*

{{table:size}}

*Table 8. Mean F1 by vault size, and the median ratio of each method's tokens to Lorewright's.*

### 5.3 Time

{{table:perf}}

*Table 9. Median wall time per Lorewright command as a fresh process, by vault size, with the fitted log-log scaling exponent and peak memory at 20,000 notes.*

Lorewright reads the vault afresh on every command and keeps no index. Every command grows no faster than the vault (Table 9). A single `grep -r` pass is faster than any of them. `find` is the slowest by far. In the build we timed a day earlier it took 424 ms at 20,000 notes, a tenth of the time here; since then it has ranked its results. We count that as a fault to be put right, not as the price of ranking.

## 6. Results on the hard set

### 6.1 Overall

{{table:hardsum}}

*Table 10. The hard set: {{n_hard}} questions a method over {{n_hard_vaults}} vaults. The three middle columns count the {{n_traps}} traps.*

No method does well (Table 10). Lorewright answers {{hard_lw}} of the questions exactly, the best of the five, and the others lie between {{hard_naive}} and {{hard_grep}}. The scripts that were exact on tidy notes are no longer better than `grep`: their graph search is sound, but it runs on links read by one simple pattern. These figures depend on how many questions we wrote about each trap, so the breakdown matters more than the total.

{{table:hard}}

*Table 11. Share of questions answered exactly right, by where the trap is.*

![Figure 4](hard-by-group.svg)

*Figure 4. Share of questions answered exactly right on the hard set, by where the trap is.*

The largest gap is in how links are written (Table 11). A pattern that looks for `[[Name` misses a link that gives a folder, a Markdown link, and a link in a table that ends in `\|`, and it counts every link inside code. A program that knows these rules can be written, since our checking program is one, but it is longer than any script we would expect to be written for one question. Lorewright's advantage here is that it already has them.

What matters most in practice is that these failures are silent. Of literal grep's {{wrong_naive}} wrong answers {{quiet_naive}} came with no error or warning, of the one-off script's {{wrong_one}} {{quiet_one}}, and of Lorewright's {{wrong_lw}} {{quiet_lw}}. A plausible list of names comes back, and only someone who already knows the answer can tell.

### 6.2 Where Lorewright fails

Lorewright never failed {{always_lw}} of the {{n_traps}} traps, failed {{some_lw}} some of the time, and failed {{never_lw}} every time. The full table is in Appendix C. These are its faults at the version tested:

- it counts a link in an indented code block, although it rightly ignores inline and fenced code;
- it reads a YAML comment as part of the field above it, so a link in the comment counts, and a note whose `components` line is followed by one is no longer found by its kind;
- when two notes share a name, a Markdown link that gives the folder is taken to mean the first of them, although a `[[Folder/Name]]` link is followed correctly;
- it does not read the fields of a file that starts with a byte order mark;
- it keeps both apostrophes of a name written in single quotes (`'[[What''s Vel]]'`), so the link is lost and the name is reported as unwritten;
- `mentions` never finds a name that begins or ends in a mark, such as `Q&A (Vel)`, nor a name broken over two lines;
- `find` misses a phrase that is broken over two lines, partly bold or partly a link;
- a search for one tag also returns longer tags that contain it (`salt` finds `#salted`);
- it takes a note name that starts with a dash for an option, and stops with an error unless `--` is put before it.

The scripts beat it on several of these. A pattern that knows nothing about word boundaries finds `Q&A (Vel)`, and one that ignores the structure of the file is not troubled by a byte order mark.

## 7. Search, then links

The archive's questions name the note they are about. People more often ask in words of their own. In a separate study we compared Lorewright's search by meaning, ranked word search, talon with an embedding model and others on six public question sets; the results are in the repository ([MEANING.md](https://github.com/ABostrom/lorewright/blob/main/bench/results/2026-12-22-meaning/MEANING.md)). Its short summary is that a neural embedding model was the most accurate, and that Lorewright's search by meaning was about as good as ranked word search and no better. One part of it concerns links and belongs here.

HotpotQA's bridge questions each need two Wikipedia paragraphs. We made its paragraphs into a vault of 2,500 notes, writing a link wherever one paragraph names the title of another, and compared a search alone with the same search followed by a step along the links of the best three notes. Over all 200 questions, following links raised the share with both paragraphs in the first ten from 73.0% to 95.5% for ranked word search. That figure flatters the method. The questions were made by sampling pairs of pages joined by a hyperlink, so most pairs are linked in our vault as well. Table 12 separates them.

{{table:split}}

*Table 12. HotpotQA: share of questions with both paragraphs in the first ten, by whether the two paragraphs are linked in the vault.*

The whole gain comes from the linked pairs. On the 31 pairs with no link between them, following links did slightly worse than ranked search alone, since notes brought in by links push others out, although 31 questions are too few to be sure. The finding is therefore narrow: when the second note is one link away from the first, following links finds it for three more short commands. When it is not, there is nothing to gain. This agrees with earlier work on the same questions (Asai et al., 2020).

## 8. Faults the archive has exposed

The archive has been most useful to us as a test of Lorewright. While the standard set was being built it exposed two faults: `mentions` counted a name said inside a longer name, and links to notes whose names hold a dot (`[[v1.2.0]]`) did not resolve. Both were fixed before the standard results reported here, which is one reason those results are exact. The hard set has now exposed those listed in Section 6.2. They stand in the results as found; when they are fixed we will report the new figures beside these and not in their place.

It also exposed faults in our own scripts. Link-aware grep at first located notes with a case-sensitive `find`, and ran two commands it did not need. Both were corrected and the methods run again. An earlier version of this comparison had no scripted methods other than `grep`, and reported that Lorewright read a small fraction of the tokens that text search did. That was true of the methods compared and misleading about the choice a reader has. Adding the scripts removed most of the difference.

## 9. Threats to validity

**No model in the loop.** Nothing here shows what an agent would do. A live agent may write a worse script than ours, or a better one; may notice that an answer looks wrong; and pays for output again on later turns.

**We wrote almost everything.** Lorewright, the archive and all the scripts are ours; only talon is not. We chose the traps, and we know what Lorewright handles, so the hard set may favour it without our meaning it to. Some traps were proposed by a reviewer whose task was to break it. The overall percentages on the hard set describe our choice of traps and should not be read as rates in real vaults. Cases from others are the remedy, and the reason the format is simple.

**The questions match Lorewright's commands.** Most families were chosen because a vault tool ought to answer them, and Lorewright has a command for each. That it is exact on tidy notes is close to being true by construction.

**The scripts know the format.** They were written by people who had read the generator. A script written from a glance at a few notes would probably do worse, which we have not measured.

**Generated notes.** The prose is plainer and the structure more regular than in real vaults. The traps come from Obsidian's manual, the YAML and Markdown rules, and faults seen in real use, but how often each occurs in practice is not known.

**talon's results are from an earlier run.** Its answers on the standard set were recorded with the same version on the same vaults, whose checksums match, and were not run again. It has not been run on the hard set.

**Statistics.** Questions within a vault are not independent, and all the vaults ask the same nine kinds of question. The rank tests treat a vault and a kind of question as one problem, which overstates how many independent problems there are.

## 10. Conclusions and future work

We have introduced the Linked Notes Archive, an open set of linked-note vaults with exact answers, and used it to test command-line tools and scripts, including our own. On tidily written notes a correct script that reads every link in one pass is as accurate as a dedicated tool, and if it is kept and reused it is cheaper. The case for a tool that understands links is therefore not that it saves tokens. It is that the links in real notes are written in many ways, that simple patterns miss some of them and count things that are not links, and that they do so without a word. A tool that has the rules built in was right more often on notes written to be difficult, though still wrong on {{never_lw}} kinds of trap every time.

For anyone who searches linked notes with an agent today, the practical advice is to have it read every link in one pass rather than walk from note to note, and to check its pattern against folders, Markdown links and code. For anyone who builds a vault tool, it is to read the links held in fields, to test every way a link can be written, and to offer output that is only names.

The next step is to give the same questions to live models, with and without each tool, and to score their answers. The archive's questions are already worded in plain English, and those that need a reader are set apart for it. We would also like cases from other people, above all ones that every method here gets wrong.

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

## Appendix C. The hard set by trap

{{table:traps}}

*Table C1. Share of questions answered exactly right, by trap. The rule behind each is in `bench/lwbench/hard.py` and with each question.*

## References

- Asai, A., Hashimoto, K., Hajishirzi, H., Socher, R. and Xiong, C. (2020). Learning to retrieve reasoning paths over Wikipedia graph for question answering. In *ICLR*.
- Bagnall, A., Lines, J., Bostrom, A., Large, J. and Keogh, E. (2017). The great time series classification bake off: a review and experimental evaluation of recent algorithmic advances. *Data Mining and Knowledge Discovery*, 31(3), 606–660.
- Dau, H. A., Bagnall, A., Kamgar, K., Yeh, C.-C. M., Zhu, Y., Gharghabi, S., Ratanamahatana, C. A. and Keogh, E. (2019). The UCR time series archive. *IEEE/CAA Journal of Automatica Sinica*, 6(6), 1293–1305.
- Demšar, J. (2006). Statistical comparisons of classifiers over multiple data sets. *Journal of Machine Learning Research*, 7, 1–30.
- Dziatkovskii, A. (2026). When does graph expansion help personal-corpus retrieval? A query-class-stratified evaluation over human-curated wikilink graphs.
- Thakur, N., Reimers, N., Rücklé, A., Srivastava, A. and Gurevych, I. (2021). BEIR: a heterogeneous benchmark for zero-shot evaluation of information retrieval models. In *NeurIPS Datasets and Benchmarks*.
- Yang, Z., Qi, P., Zhang, S., Bengio, Y., Cohen, W. W., Salakhutdinov, R. and Manning, C. D. (2018). HotpotQA: a dataset for diverse, explainable multi-hop question answering. In *EMNLP*, 2369–2380.
