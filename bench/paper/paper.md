# The Linked Notes Archive: do command-line tools give the right answer about linked notes?

{{author}}

## Abstract

Linked notes are Markdown files that refer to each other by name. Questions about them, such as which notes link to a given note, are commonly answered with general text search tools such as `grep`, which have no notion of a link. There is no common set of problems on which to compare the alternatives. We introduce the Linked Notes Archive, an open collection of generated vaults and questions for which the exact answers are known. It has a standard set ({{n_vaults}} vaults and {{n_questions}} questions on tidily written notes), a hard set ({{n_hard_vaults}} vaults and {{n_hard}} questions, almost all of which contain a trap taken from the many ways that Obsidian and Markdown allow a note to be written) and a format for adding cases by hand. We use it to compare two scripted uses of `grep`, two ways of scripting a graph search, two existing tools (talon and obsidiantools) and Lorewright, a tool we have developed.

On the standard set we find that Lorewright is no more accurate than a short script that reads every link in one pass, since both answer every question exactly. A script that is saved and reused is also the cheapest method to read, even once the cost of writing it is counted, provided that it is used for more than {{even_saved_one}} or so questions. On the hard set, no method written before the set was run is close to perfect. Lorewright is the most accurate and answers {{hard_lw}} of the questions exactly, whilst the scripts and `grep` answer between {{hard_naive}} and {{hard_grep}}, the two outside tools fewer, and nearly all of the wrong answers are given with no sign of trouble. However, this lead does not survive a revision of the scripts. Once the results were known, a script of {{lines_full}} lines reached {{rev_full}}. We then repaired Lorewright using its own list of faults, after which it answers every question, but this is a check on the repair and should not be read as a fresh score. Finally, we ran every method on {{n_public}} public vaults of real notes, on which none of them had been run before. The repaired Lorewright was exact on five, and the sixth exposed three faults that the hard set had missed. The revised script, which was better than Lorewright's first build on the hard set, could not answer any question on the largest vault. We did not test a language model. We measure what each command returns, and not what an agent would do with it. The archive, the code and all of our results are freely available.

## 1. Introduction

A linked-note knowledge base, often called an Obsidian-style vault, is a folder of Markdown files. Each note has a name, a set of typed fields in a frontmatter block (`owner: "[[Team Quen]]"`) and prose that links to other notes with `[[Name]]`. Taken together the links form a graph. However, on disk that graph is spread over many small text files, and there are many ways to write each link. People commonly search these folders with `grep`. Coding agents, which work through a shell, can do the same, write a short script, or call a tool made for vaults if one is installed.

It is tempting to assume that text search is sufficient for this task, since a link is only a piece of text. We do not believe this is necessarily true. Consider a note called Harbour Bell, taken from one of the small vaults in the archive, which thirteen other notes link to. The obvious way to find them is `grep -rlF '[[Harbour Bell' docs`, which returns sixteen notes. Of these, eleven are correct and five contain only an example of a link, inside a code block or a comment. Two of the notes that do link to it are missed, one because the link is written in lower case and the other because it is written as a Markdown link. The command prints no warning, so a user has no way of telling from the output that the answer is wrong.

The aim of this work is to find out which methods give the right answer to questions about linked notes, and how much output has to be read to get it. This is difficult to assess at present, because there is no common set of vaults and questions on which the methods can be compared. We make the following contributions.

- **The Linked Notes Archive.** We provide a standard set of {{n_datasets}} datasets, covering five domains at three sizes, and a hard set of vaults designed to break every method, including our own (Section 3). Every answer is either computed from the graph that generated the notes or follows from a stated rule. A second program, which shares no code with the generator, reads the written files and must agree.
- **A way to test other tools and to add cases.** One command runs any program over the archive and reports what it got right, by kind of question and by trap. A new case is a single file (Section 3.6).
- **An experimental comparison.** We compare seven methods on both sets, two of them tools written by other people. These include the two alternatives that we would expect a sceptic to propose, namely a script written for the question and a script written once and kept (Sections 4 to 6). We also evaluate three revised scripts, written once the results were known, to show how much of each difference can be removed with a few more lines (Section 6.3).
- **An account of what fails.** We describe the traps that each method gets wrong, beginning with those that Lorewright fails at the version tested (Sections 6.2 and 8).
- **A first look at real vaults.** We count how often the forms in the hard set occur in {{n_public}} public vaults, and ask each method which notes link to a given note in them (Section 6.5).

The remainder of this paper is organised as follows. In Section 2 we give the background and related work. In Section 3 we describe the archive, and in Section 4 the methods and measures. We present our results on the standard set in Section 5 and on the hard set in Section 6. In Section 7 we look at search followed by links on a public question set. In Section 8 we list the faults the archive has exposed, in Section 9 we discuss threats to validity, and in Section 10 we conclude.

## 2. Background and related work

### 2.1 Linked notes

We define a vault as a set of notes, where each note is a Markdown file and its name is the file name without the extension. A note may have a frontmatter block of fields written in YAML. If the value of a field is a link, or a list of links, we call it a typed link. For example, `parents: ["[[A]]", "[[B]]"]` links the note to A and B through the field `parents`. Links in the prose are untyped. Wherever Obsidian's documented behaviour settles a question, we follow it. A target is resolved by name without regard to case, so `[[ledger core]]` and `[[Ledger Core]]` are the same link. A link may also show other words (`[[Name|words]]`), point at a heading, give a folder, or be written as a Markdown link. We call a link to a name that has no note an unwritten note, and we say that a note has an unlinked mention if it names another note in its prose without linking to it.

### 2.2 Related work

The most closely related work measures how much context coding agents use when finding things in source code. A study of [936 agent runs](https://dev.to/neko1313_4/how-much-does-context-cost-an-ai-coding-agent-grep-vs-graph-vs-lsp-measured-across-936-runs-33m8) (June 2026) compares grep, a code graph and a language server using live models. Two of its kinds of task are scored by set F1 and the remainder by whether the expected text appears in the answer. A [preliminary study on language servers](https://arxiv.org/pdf/2608.13568) proposes a method of measuring whether they save agents tokens. Reports from practitioners range from [large savings](https://dev.to/daynablackwell/we-measured-it-lsp-saves-ai-agents-5-34x-tokens-vs-grep-427), measured as ours are on the output of the tools and not on a model, to [savings in tool calls that do not carry through to cost](https://dev.to/harrisonsec/i-tested-codegraph-on-hono-the-tool-call-savings-reproduce-the-cost-savings-dont-389p), because the output of a command is read again on every later turn. We measure only what is printed once, and we say so wherever we report it.

Two recent studies compare text search with search by meaning inside agents, and they reach different conclusions. Sen et al. (2026) found that `grep` was generally more accurate than vector retrieval on questions about long conversations, although the result depended on the agent as much as on the search. Rafiei Oskooei et al. (2026) found the opposite on questions about source code, and note that many of the failures of the searching agent were silent. This is also what we find, for a different reason and without a model. Our hard set is closest in spirit to CheckList (Ribeiro et al., 2020), which tests language models one named capability at a time, on the grounds that a single accuracy figure on tidy data hides what a system cannot do.

There has been some work on notes. The IWE project [compared grep with graph tools](https://iwe.md/blog/the-benchmark-that-built-the-tools/) on the LOCOMO conversations, where the answers were judged by a language model. Following links to find a second document is well established for questions over Wikipedia. Asai et al. (2020) retrieved paths over its hyperlink graph for HotpotQA (Yang et al., 2018), whose questions were themselves made from pairs of linked pages. It has since been shown that many of those questions can be answered from one of the two pages (Min et al., 2019), which later sets were built to avoid (Trivedi et al., 2022). Retrieval with graphs that a model has built from text ([1](https://arxiv.org/abs/2502.11371), [2](https://arxiv.org/abs/2506.05690), [3](https://arxiv.org/abs/2604.09666)) is a different problem, since in our case the graph is written by the authors of the vault.

Several tools exist for asking such questions of a vault. We include two of them, talon and obsidiantools, because they read the files directly and can be run by a script. Obsidian has had [a command line of its own](https://obsidian.md/help/cli) since version 1.12, with commands for backlinks, unresolved links, orphans, tags and properties. It is the most natural rival to every method here. However, it is a remote control for the desktop application, which has to be running with the vault open, and we have not run it (Section 9). The obsidian-graph-query tool needs the application for the same reason. We tried obsidian-cli-inspector 1.0.3, but could not get it to report any link in a vault of three notes. Finally, qmd searches by text and by meaning and has no notion of a link, and so we leave it out. To the best of our knowledge these tools have not been compared on common problems, and there is no public set of linked notes with exact answers.

To compare the methods over many problems we follow the recommendations of Demšar (2006), with the change to the pairwise tests proposed by Benavoli et al. (2016).

## 3. The Linked Notes Archive

### 3.1 Generating vaults with known answers

The problem with using real vaults is that the correct answer to a question is often open to interpretation. Hence, every dataset in the archive is generated. The generator takes a profile, a size and a resample number, and first builds the knowledge base as a graph, which determines the notes that exist, the kind of each note, and which note links to which through which field. It then writes the graph as Markdown notes and `.types/` schema files. The true answers are computed from the graph and not from the written files. The test suite checks the opposite direction, where an independent reader parses the written notes and must recover exactly the backlinks, unwritten notes and phrase locations in the truth.

### 3.2 The standard set

The motivation for the standard set is to measure what each kind of question costs when notes are written in one tidy way. It has five profiles, each of which is a different kind of knowledge base with its own kinds of note and typed fields (Table 1). Each profile is generated with 200, 1,000 and 5,000 notes, giving {{n_datasets}} datasets that we name by profile and size (for example `CodeDocs1000`). Each dataset has three resamples drawn with different seeds, giving {{n_vaults}} vaults in total.

{{table:profiles}}

*Table 1. The five profiles. Shares are of notes at 1,000 notes.*

{{table:datasets}}

*Table 2. The standard datasets, with notes and resolved links averaged over the three resamples.*

Real vaults are untidy in ways that defeat simple tools, and so the generator introduces a number of these deliberately, in fixed proportions. Of the links in prose, 45% are plain `[[Name]]`, 15% show other words, 10% show an alias and 8% use another case. One note in ten has an alias. Of the mentions in prose, 22% name a note without linking it, and in 15% of linked sentences the name is repeated in plain words on the same line. Some notes have names that occur inside the names of others, about 6% of notes link to a note that has not been written, and a few notes are hubs that a large share of the vault links to. The product-support profile also contains notes whose names include dots (`v1.2.0`) or other punctuation.

### 3.3 Questions

We define a family as a kind of question that depends on the graph alone, so that every family can be run unchanged on every profile (Table 3). On each resample we draw five questions of each family with a fixed seed (one for `missing`, which has a single answer per vault), giving {{n_questions}} questions in all. Taking a dataset and a family together as one problem (Section 4.3) gives {{n_problems_all}} problems. We do not know how often each kind of question is asked in practice, and an average over the families is therefore an average over our choice of questions. For this reason we report results by family alongside every total.

{{table:families}}

*Table 3. The nine families of the standard set. Simple questions concern one note or one search; multi-hop questions follow links; vault-wide questions have one answer for the whole vault.*

### 3.4 The hard set

The motivation for the hard set is to find out which methods still give the right answer when the notes are not tidy. It uses the same five profiles at about 300 and 2,000 notes, with three resamples of each. This gives {{n_hard_vaults}} vaults with 98 questions each, and {{n_hard}} questions in all. As before, the vault is first built as a graph. Each link, field and mention is then written in a form that we chose deliberately. Each question is labelled with the trap it depends on and the rule that settles its answer, with a reference to Obsidian's manual or the YAML specification where one of those decides it. The {{n_traps}} traps fall into nine groups:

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

Since the archive is used to compare our own tool with others, it is important that the answers are not taken from that tool. They come from the graph, before any file is written. For the hard set we also wrote a second program, which parses the finished files with a standard YAML library and the stated rules, and shares no code with the generator. It answers every question again, and the two agree on all {{n_hard}}. This also demonstrates that every question can be answered from the files by a program that knows all of the rules.

### 3.6 Using it and adding to it

The vaults can be rebuilt byte for byte from a seed, and we publish their checksums. One command runs any program over the archive by passing each question as a line of JSON and scoring the answer. Answers that were made elsewhere, by a language model for example, can be scored from a file. A case written by hand is one JSON file that contains the notes, the questions, the answers and the rule behind each, and the second program must agree with it before it is accepted. Each hard vault also has four questions that cannot be settled by search alone (a fact that a later note replaces, a denial, something that no note says, and a note that gives the reader orders). We publish these for runs with a model, and do not score them here. All of the content is invented and is released under the MIT licence. The commands are given in Appendix A.

## 4. Methods and measures

### 4.1 Methods compared

Each method answers from the output of real shell commands run in the vault. The answer is extracted from that output by code, without error. As such, we measure what the commands return, and not how well anyone reads it.

- **Literal grep.** A script of `find`, `grep` and `cat` that searches for links in the exact case of the note's name, compares link targets and file names as written, and discards any line that links the note when looking for plain mentions.
- **Link-aware grep.** The same script with three allowances for the ways a link can be written. Case is ignored when searching for links, targets and file names are compared in lower case, and links are cut out of a line before deciding whether it also names the note. Both uses of `grep` follow links one note at a time, by breadth-first search with a budget of 400 commands per question.
- **One-off script.** One script per question, written as a programmer might write it. We use a single pipeline where that is sufficient, and otherwise a Python program of about twelve lines that reads every link in the vault once and searches the graph in memory. The whole script is counted as part of the cost every time.
- **Saved script.** The same approach written once, as a file of {{helper_lines}} lines that answers every family and is kept, so that each question is one short command. The text of the script ({{tok_helper}} tokens) is a one-time cost, and we report it separately.
- **talon.** An open-source vault command line (talon 0.4.6, MIT licence), used in its lexical mode as its own agent guide recommends. It keeps an index of the vault, which we build before the first question and do not charge for.
- **obsidiantools.** An open-source Python library (obsidiantools 0.11.0, BSD licence) that reads a vault into a graph. Each question is answered by a short script that calls the library, and the script is counted as part of the cost every time. It has no notion of an unlinked mention, and so we score it on the other families.
- **Lorewright.** One or a few Lorewright commands per question. We cost these on their plain-text output, and separately on their longer JSON output. The version is {{lw_version}}, a published build.

We also evaluate Lorewright when it is called from a script (Section 5.4). An agent that needs several calls to answer a question may write them as one short shell script that prints only the final answer, which is what Lorewright's instructions recommend.

We wrote both the scripts and Lorewright, and we wrote the code that asks each question of talon and obsidiantools. The scripts were written with knowledge of the notes' format, and each is exact on small tidy vaults of every profile (a test checks this). However, they are first attempts, and we do not claim that they are the best that could be written. For example, the one-off script will take a field from the body of a note. We report revised versions in Section 6.3, and list what each method runs in Appendix B.

**What was fixed when.** The scripts and the way Lorewright is called were written before any method was run on the hard set. However, they entered the repository in the same commit as the set, and so its history cannot show the order. We then inspected the first results and corrected faults in our own harness, for every method alike. An answer had been marked wrong when it gave a note's folder with its name, and when a walk round a loop listed its own start. We also corrected a quoting fault in the one-off script. We did not change Lorewright, and the results below are those of the published build. The revised scripts of Section 6.3 were written after all of this, when the traps and the results were known, and we never mix them with the others.

talon was first run on the standard set alone, with a fault in our code: it reported that talon had no command for unlinked mentions, when `talon inspect graph` lists them. We corrected this, and then ran talon, obsidiantools and the script that calls Lorewright on every set. The results we give for these three are from that run. The earlier results for talon remain in the repository.

### 4.2 Measures

We measure accuracy by the precision, recall and F1 of the answer set against the true set. If the answer is a number, it scores 1 if exact and 0 otherwise. On the hard set we report the share of questions answered exactly right, since we do not consider a list with one wrong name in it to be a correct answer. We say that a wrong answer is *silent* if the method gave it with no sign of trouble, meaning that no command printed an error and no budget ran out.

We measure cost by the number of tokens in every command and its output, counted once with the o200k_base encoding. This is not the same as what an agent pays. It does not include the instructions an agent needs to use a tool, the cost of reading earlier output again on later turns, or any mistakes that a model makes on the way. Lorewright's own instructions for agents are {{tok_skill}} tokens long, although they cover much more than search.

### 4.3 Comparing methods over problems

On the standard set we follow Demšar (2006). We define a problem as one dataset and one family. The score of a method on a problem is its mean F1, or its median tokens, averaged over the three resamples, since resamples of the same dataset are not independent. We rank the methods on each problem and compare the average ranks with the Friedman test, corrected for ties. Whether two methods differ is then decided by a Wilcoxon signed-rank test on their scores, with Holm's correction for the number of pairs, at alpha 0.05. We use this in place of the Nemenyi test because the outcome of the latter for two methods depends on which other methods are in the comparison (Benavoli et al., 2016). We present the results as critical difference diagrams. With this many problems most consistent differences are significant, and the datasets repeat the same nine kinds of question. We therefore give the size of each difference, and the number of families it holds in, before any test.

We do not perform a significance test on the hard set, because we chose its traps ourselves. For the same reason, an interval taken over the vaults would be misleadingly narrow, since every vault holds the same traps. We instead resample the {{n_traps}} traps with replacement, each with all of its questions, and give 95% bootstrap intervals. These show how far a result depends on which traps we happened to think of.

## 5. Results on the standard set

### 5.1 Accuracy

{{table:headline}}

*Table 4. Accuracy and output over the {{n_questions}} questions of the standard set.*

Table 4 shows that Lorewright and both scripts answered every question exactly. Based on these results, we conclude that reading all of the links once is sufficient, and that on tidy notes a dedicated tool offers no gain in accuracy over a correct script. Link-aware grep failed where it had to follow links. It answered {{path_f1_200}} of path questions at 200 notes, {{path_f1_1000}} at 1,000 and {{path_f1_5000}} at 5,000, and in each case it failed because it ran out of commands. The limit of 400 commands is our choice, and with 1,600 it answers more of them (Table C4). We attribute this to walking one note at a time, and not to text search itself. Literal grep also missed links written in another case, and mentions on a line that links the note. talon and obsidiantools were both exact on fields and phrases, but not on links. The reason is the same for both. They build their graph from the prose alone, and hence links held in fields are missing from their backlinks and their routes. obsidiantools also takes a link written in another case to be a different note, and so it reports many notes as unwritten that are not.

![Figure 1](cd-accuracy.svg)

*Figure 1. Critical difference diagram of accuracy (mean F1) over the {{n_problems}} problems that every method can attempt. Methods joined by a bar are not significantly different.*

### 5.2 Output to read

{{table:ratios}}

*Table 5. Tokens each method printed against Lorewright (text) on the same questions. Above 1x, Lorewright printed less. The intervals treat every question as independent, which they are not, and so they are narrower than they should be.*

Table 5 shows that the saving from Lorewright depends almost entirely on what it is compared with. Against link-aware grep the total is {{total_grep}} as large, but most of this comes from the few families in which `grep` has to walk the graph. Against a one-off script the median is {{ratio_one}} and the total {{total_one}}. Lorewright has the lower median in {{fam_one}} of {{fams_one}} families, and saves a median of {{saves_one}} tokens a question. On average rank the two are not significantly different (Table 7, p = {{p_cost_one}}). We therefore do not believe that either is clearly cheaper, since Lorewright prints less on the typical question and the script prints less in total. Against the saved script, Lorewright is worse. The median output of the script is {{ratio_saved}} of Lorewright's and its total {{total_saved}}, and Lorewright has the lower median in {{fam_saved}} of {{fams_saved}} families. The saved script is in effect a small graph tool that prints only names, and its {{tok_helper}} tokens are fewer than the {{tok_skill}} of Lorewright's instructions.

talon prints the most in total by a wide margin. It has no command for the route between two notes, and so we walk its graph a note at a time, and it can only list the unlinked mentions of the whole vault at once.

{{table:family}}

*Table 6. Median tokens per question by family. A mean F1 below 1 is given in brackets.*

![Figure 2](tokens-by-family.svg)

*Figure 2. Median tokens read per question by family and method (log scale; whiskers are 95% bootstrap intervals).*

Lorewright prints most when the answer is a list (Table 6). For `refs`, `phrase` and `missing` it prints the line or field in which each hit was found. This may be useful to a person reading the output, but it is wasted on a program that only needs the names.

{{table:ranks}}

*Table 7. Average ranks over {{n_problems}} problems, with the Friedman statistic (corrected for ties) and the Iman-Davenport F statistic. The p value for every pair is given in Table C3.*

![Figure 3](cd-cost.svg)

*Figure 3. Critical difference diagram of cost (median tokens read) over {{n_problems}} problems.*

{{table:size}}

*Table 8. Mean F1 by vault size, and the median ratio of each method's tokens to Lorewright's.*

### 5.3 The cost of having the method at all

The figures above leave out what has to be read or written before the first question. A script that is kept has to be written once, and an agent has to read a tool's instructions before it can use the tool. Table 9 adds these one-time costs to the mean cost of a question.

{{table:setup}}

*Table 9. Total tokens to answer 1, 10, 100 and 1,000 questions of the standard set, with set-up included. Set-up is the text of a saved script, or the instructions that a tool gives to an agent. The lowest total in each column is in bold.*

If there is only one question to answer, then a script written for it is the cheapest option by a wide margin, since there is nothing to learn or to keep. The saved script overtakes it after {{even_saved_one}} questions, and Lorewright after {{even_names_one}} once it is repaired and asked for names only. The first build of Lorewright, with its longer instructions and output, never does. The saved script stays cheaper than Lorewright however many questions are asked, although the difference is small once both have been paid for ({{mean_saved}} tokens a question against {{mean_names}}, or {{mean_short}} with the short forms described in Section 5.4).

There are three costs that this table does not include. The first is the work of finding out what the script has to handle, and then of testing and correcting it. Section 6 suggests that this is where most of the effort goes, because the first version of each of our scripts was wrong on a third of the hard set and gave no sign of it. The second is that text an agent writes usually costs more than text it reads, and we count them equally, which favours the scripts. The third is that instructions stay in an agent's context and are read again on every turn, which favours the one-off script. We have not measured any of these.

### 5.4 Calling a tool from a script

The two approaches are not exclusive. An agent can write a short script that calls Lorewright several times and prints only the final answer. This only matters for questions that need more than one step, and Table 10 compares the approaches on those.

{{table:steps}}

*Table 10. Median tokens per question on the families that take several steps, with the share answered exactly right in brackets. The text of a script is counted each time, other than for the two saved scripts.*

Table 10 shows that calling Lorewright from a script is useful in some cases and not in others. On the hard set it reduces the cost of following three fields in turn from {{steps_chain_calls}} tokens to {{steps_chain_script}}, because the names found on the way are never printed, and it reduces the cost of a route in the same way. When following one field twice, the names found on the way are part of the answer, and so the script saves nothing and its own text has to be paid for ({{steps_ancestors_script}} tokens against {{steps_ancestors_calls}}). For the last two families one call already gives the whole answer. The script that calls Lorewright is as accurate as Lorewright itself, whereas the scripts that read the notes themselves are only as accurate as their own reading of a link. We conclude that code is a good way to combine the steps of a question, and that this holds whether or not a tool is reading the notes underneath.

Once these results were known, we added two short forms to Lorewright, one that prints only the length of a route and one that follows a field up several levels in a single command. With them, one call is cheaper than the script on both of those kinds of question. As with the repairs in Section 6.4, this was done with the results in hand, and is a check and not a fresh score.

### 5.5 Time and memory

{{table:speed}}

*Table 11. Median seconds to answer a question, over one question of each family on each of two profiles, with the slowest question and the peak memory at the largest size. Each command is a fresh process. The last column is the time talon takes to build its index, which it does once.*

Table 11 gives the time of every method, all measured on the same machine with nothing else running. A script or a `grep` that needs a single pass takes a few hundredths of a second at any of these sizes. The repaired Lorewright takes about a tenth of a second at 5,000 notes, which is faster than the saved script, although it uses more memory than the scripts do. Reading the fields with a YAML library makes the revised script more than ten times slower than its first version. Following links one command at a time is slow for both tools that need it, and the slowest question took link-aware `grep` {{slow_grep}} seconds and talon {{slow_talon}}. talon also takes {{index_talon}} minutes to index 5,000 notes before its first answer. We note that obsidiantools was made to be loaded once and then asked many questions, whereas here it reads the whole vault again for each.

Table 12 gives the time of each Lorewright command in the first build, and extends to 20,000 notes.

{{table:perf}}

*Table 12. Median wall time per Lorewright command (first build) as a fresh process, by vault size, with the fitted log-log scaling exponent and peak memory at 20,000 notes.*

Lorewright does not keep an index, and reads the vault afresh on every command. The run time of every command grows no faster than the size of the vault (Table 12). However, a single `grep -r` pass is faster than any of them. The slowest command by some distance is `find`. In the build that we timed a day earlier it took 424 ms at 20,000 notes, which is a tenth of the time reported here, and since then it has been changed to rank its results. We consider this to be a fault that should be corrected, and not an unavoidable cost of ranking.

## 6. Results on the hard set

### 6.1 Overall

{{table:hardsum}}

*Table 13. The hard set: {{n_hard}} questions a method over {{n_hard_vaults}} vaults. The three middle columns count the {{n_traps}} traps. obsidiantools is scored on the {{hard_n_ot}} questions it has a means of answering.*

Table 13 shows that none of the methods perform well on the hard set. Lorewright is the best of the seven and answers {{hard_lw}} of the questions exactly, whilst the scripts and the two uses of `grep` are between {{hard_naive}} and {{hard_grep}}. The two outside tools do worse, at {{hard_talon}} for talon and {{hard_ot}} for obsidiantools. How much weight this ordering can bear depends on our choice of traps. Resampling the traps, the difference between Lorewright and link-aware `grep` is {{gap_lw_grep}} percentage points when every question counts equally, and {{gap_even}} when every trap does. Lorewright's lead is therefore not an accident of which traps we chose, although we can say little about its size. The difference between link-aware `grep` and the one-off script is {{gap_grep_one}} points, and between link-aware `grep` and the saved script {{gap_grep_saved}}. Hence we cannot say which of those three is better.

The scripts were exact on tidy notes, but here they are no better than link-aware `grep`. Their graph search is sound, but the links it runs on are read by one simple pattern. These figures depend on how many questions we wrote about each trap. If every trap is counted equally, Lorewright scores {{equal_lw}}, the scripts {{equal_saved}} and {{equal_one}}, and the two uses of `grep` {{equal_grep}} and {{equal_naive}}. It should also be noted that the traps are not separate faults, since a few missing rules can cause a method to fail many of them. For example, revising only how the saved script reads links clears {{cleared_links}} of the {{never_saved}} traps that it always failed (Section 6.3).

{{table:hard}}

*Table 14. Share of questions answered exactly right, by where the trap is.*

![Figure 4](hard-by-group.svg)

*Figure 4. Share of questions answered exactly right on the hard set, by where the trap is.*

The largest differences are in loops, long routes and several steps, and in how links are written (Table 14). The first of these is partly caused by the second. When only its reading of links is revised, the saved script improves from {{loops_saved}} to {{loops_links}} on loops and routes, and answers every question about routes. The remaining errors in that group come from how it reads fields. A pattern that looks for `[[Name` will miss a link that gives a folder, a Markdown link, and a link in a table that ends in `\|`. It will also count every link inside code. These cases are covered by a small number of rules, and in Section 6.3 we show how little is required to add them once it is known that they are needed.

Lorewright is not the best method on every kind of question. Link-aware grep answers {{grep_beats_lw}} questions exactly that Lorewright gets wrong. It is more accurate at reading one field of one note ({{fam_grep_lookup}} against {{fam_lw_lookup}}) and at finding a tag ({{fam_grep_tagged}} against {{fam_lw_tagged}}), and both scripts are better at finding a name said without a link. talon and obsidiantools find every phrase, including those that are partly bold or broken over two lines, where every other method finds a quarter of them. The results for every family are given in Table C2.

Nearly all of the wrong answers are silent. Lorewright gave {{quiet_lw}} of its {{wrong_lw}} wrong answers with no error or warning. We believe that Lorewright is the method best placed to give a warning, since it parses each file and could report that a name is shared by two notes, or that the fields of a file could not be read. The scripts only print names, and so the fact that all of their wrong answers are silent follows from how they are built. However, the effect on the user is the same in both cases. The method returns a plausible list of names, and a user who does not already know the answer cannot tell that it is wrong.

### 6.2 Where Lorewright fails

Lorewright never failed {{always_lw}} of the {{n_traps}} traps, failed {{some_lw}} some of the time, and failed {{never_lw}} every time. The full table is given in Appendix C. We found the following faults at the version tested:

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

{{table:revised}}

*Table 15. The hard set: first attempts and scripts revised afterwards. Tokens to write are the text of a saved script, paid once; a one-off script's text is in its cost per question.*

Table 15 shows that six more lines improve the saved script from {{hard_saved}} to {{rev_links}}, which is within a few points of Lorewright at a third of its output. The fuller revision has {{lines_full}} lines and reaches {{rev_full}}, which is considerably better than Lorewright. {{rev_std}} Based on these findings, we do not believe that the advantage of Lorewright on the hard set is anything more than an advantage over scripts whose authors had not yet met these traps. What a dedicated tool can save is the work of finding out which rules are needed, and the results in Section 6.2 show that Lorewright had not found them all either.

### 6.4 Lorewright, repaired

We then corrected the faults in Section 6.2, in version {{fix_version}}, working from that list and with the hard set to run against. The same version added the option `--names`, which prints only the names in an answer, and its instructions now tell an agent to use this option whenever names are all that is wanted. **This is a repair check and not a fresh score.** We report it beside the first result, and it does not replace it. We also generated {{n_fresh}} new vaults, using seeds that had not been used before, and ran the first build, the repaired build and the scripts on them. The new vaults contain the same kinds of trap. They therefore show whether a repair fits more than the vaults it was tested on, but not how a method would perform on a new kind of trap.

{{table:repair}}

*Table 16. Share of questions answered exactly right before and after repair, and the output on the standard set. In the first names-only row, routes are counted as text, since `chains` had no names-only form until the short forms of Section 5.4 were added.*

The repaired Lorewright answers every question on both sets of vaults, and the scripts score the same on the fresh vaults as they did on the first. talon could not be run on one of the fresh vaults, because it stops with an error whilst indexing a note with Cyrillic letters in its fields, and we count its questions there as wrong. We are cautious in how we interpret a perfect score on a test that was used to guide the repair, and we conclude only that the listed faults have been removed. A build made during the repair had already answered all {{n_hard}} questions whilst it read `score: -5` as 5 and wrote numbers back into notes as quoted text. Neither fault was caught by a question in the archive. Both were found by separate tests, and were corrected before the version we report. The archive only tests reading, and only what its questions ask about, so it cannot tell us whether a tool changes notes safely. Finally, any program that follows all of the rules can pass this set, as our checking program does, and so it is now less useful for separating the methods than new cases would be.

We believe that the change in cost is the more useful result. When Lorewright is asked for names only, its median on the standard set falls from {{lw_med}} tokens to {{names_med}}. This is below the one-off script in {{names_fam_one}} of 9 families, and below the saved script in {{names_fam_saved}}. A script that is kept still prints less ({{saved_med}}). Most of the difference that we reported in Section 5.2 was therefore the text that Lorewright printed around each name. We have also shortened its instructions, from {{tok_skill}} tokens to {{fix_skill}} for the file that an agent always reads, whilst the reference beside it, which is read when needed, grew from {{ref_before}} to {{ref_after}}. On the hard set, the names-only output has a median of {{hard_names_med}} tokens and a total of {{hard_names_tot}}, compared with {{hard_full_med}} and {{hard_full_tot}} for the fuller saved script, so the script is also cheaper there. Lastly, `find` at 20,000 notes now takes {{find_after}} ms, compared with {{find_before}} before the repair.

### 6.5 Real vaults

The hard set shows which traps a method falls into, but not whether anyone is likely to meet them. To assess this we took {{n_public}} vaults of real notes that are published on GitHub, counted how often the forms in the hard set occur in them, and asked each method which notes link to a given note. We asked about every note in the four smaller vaults and a random 400 in the other two, leaving out notes that share a name with another. The judge is the second program of Section 3.5, with two changes that real notes required. It finds code with a full Markdown parser, since real notes indent nested lists, and it follows a Markdown link from the folder of the note it is in. Lorewright is the repaired build. It had not been run on any of these vaults before, nor had the scripts, and so these are first scores for every method.

{{table:public}}

*Table 17. Share of the notes asked about for which each method named exactly the notes that link to them, in public vaults of real notes.*

Table 17 shows that the methods are much closer together on the four small vaults, but that each of the two large ones defeats most of them. The reason is that a vault tends to have a style of its own. In KaaS nearly every link is a Markdown link, which the first versions of the scripts and both uses of `grep` do not look for, and which the outside tools read in hardly any case. In Obsidian Hub every note is listed on an index page by a link that gives its folder. A method that does not know this one form is therefore wrong about nearly every note, although only by one name. On Quartz docs the saved scripts do worse than `grep`, because they keep one note for each name and 21 of its 122 notes share a name with another. The traps are not spread evenly over vaults, and a method that works on one vault may fail almost completely on the next.

Two results went against our expectations. The fuller revision of the saved script, which scores {{rev_full}} on the hard set, answers nothing at all on Obsidian Hub. It reads fields with a strict YAML library, and stops at the first of 15 notes whose fields are not valid YAML. At least this failure is not silent. talon, which does badly on the archive because it does not read links held in fields, is right about all but one of the 400 notes there, since that vault has no links in fields. In fact we found almost none in any of the six (two links, both in Quartz). The archive is built around typed links, since these are what turn a folder of notes into something closer to a database, and Lorewright was made for vaults that have them. The results in Sections 5 and 6 are therefore most relevant to such vaults, and they are likely to be too harsh on talon and obsidiantools for a vault without them.

Lorewright was exact on five of the six vaults, and on KaaS it was wrong about 28 of 400 notes. We inspected its errors on a larger sample from that vault and found three faults which the hard set had missed:

- it does not read a Markdown link that leaves out `.md`, which Obsidian's manual gives as a valid form;
- it follows a Markdown link whose path leads nowhere to a note of the same name in another folder, where Obsidian lists the link as unresolved;
- when a file is called `Docker.md.md`, so that the name of the note is `Docker.md`, it gives that note the links meant for `Docker`.

This confirms what we said of the perfect score in Section 6.4. It showed that the listed faults were gone, and not that there were no others. We report these figures as they stand and have not repaired Lorewright for this paper. Our judge also needed one correction. It misread Markdown links containing `../`, which we discovered because Lorewright disagreed with it, and we then ran every method again.

Of the {{n_pubtraps}} forms in Table 18, all but two occur in at least two of the six vaults. Links with other words shown, links that give a folder, links to a heading, code containing something that looks like a link, and notes that share a name are all common. The form for which our rule has the weakest evidence, a link inside a `%%` comment, is the most frequent of all in Obsidian Hub, with 3,639 such links. We had not expected this, and it makes a check against Obsidian itself more important (Section 9).

{{table:pubtraps}}

*Table 18. Share of the notes in each public vault in which a form from the hard set occurs, for the forms that can be counted from the text alone.*

We have also run part of this on one private vault, of 686 notes with 3,738 linked pairs, on which Lorewright was in use whilst it was being developed. The first build of Lorewright was exact on all 686 notes, the saved script and link-aware `grep` on 557, and literal `grep` on 540. Of the saved script's 144 wrong pairs, 123 came from a single generated note whose links are in a code block, and without that note it is exact on 680. We are not able to share this vault, and so this is the one result in the paper that a reader cannot repeat.

## 7. Search, then links

Each question in the archive names the note that it is about. In practice, we would expect people to ask in words of their own. In a separate study we compared Lorewright's search by meaning, ranked word search, talon with an embedding model and others on six public question sets, and the results are in the repository ([MEANING.md](https://github.com/ABostrom/lorewright/blob/main/bench/results/2026-12-22-meaning/MEANING.md)). In summary, we found that a neural embedding model was the most accurate, and that Lorewright's search by meaning was about as good as ranked word search and no better. One part of that study concerns links, and we include it here.

Each of the bridge questions in HotpotQA needs two Wikipedia paragraphs. We made its paragraphs into a vault of 2,500 notes, writing a link wherever one paragraph names the title of another. We then compared a search alone with the same search followed by a step along the links of the best three notes. Over all 200 questions, following links raised the share with both paragraphs in the first ten from 73.0% to 95.5% for ranked word search. However, this figure flatters the method. The questions were made by sampling pairs of pages joined by a hyperlink, and so most of the pairs are linked in our vault as well. We separate the two cases in Table 19.

{{table:split}}

*Table 19. HotpotQA: share of questions with both paragraphs in the first ten, by whether the two paragraphs are linked in the vault.*

Table 19 shows that all of the improvement comes from the linked pairs. On the 31 pairs with no link between them, following links did slightly worse than ranked search alone, because the notes brought in by links push others out, although 31 questions are too few to be certain. Our conclusion is therefore a narrow one. If the second note is one link away from the first, following links will find it for three more short commands. If it is not, there is nothing to gain. This agrees with earlier work on the same questions (Asai et al., 2020).

## 8. Faults the archive has exposed

So far, the archive has been most useful to us as a test of Lorewright. Whilst building the standard set we found two faults. The `mentions` command counted a name said inside a longer name, and links to notes whose names contain a dot (`[[v1.2.0]]`) did not resolve. Both were fixed before we ran the standard results reported here, which is one reason that those results are exact. The hard set has since exposed the faults listed in Section 6.2, and a run for speed exposed the slow `find` of Section 5.5. We have left these in the results as we found them, and give the figures after repair beside them (Section 6.4).

The archive also exposed faults in our own scripts. Link-aware grep initially located notes with a case-sensitive `find`, and ran two commands that it did not need. We corrected both and ran the methods again. An earlier version of this comparison had no scripted methods other than `grep`, and reported that Lorewright read a small fraction of the tokens that text search did. This was true of the methods we compared, but it was misleading about the choice that a user actually has. Adding the scripts removed most of the difference in cost, and revising them removed the difference in accuracy.

## 9. Threats to validity

**No model in the loop.** Our results do not show what an agent would do. A live agent may write a worse script than ours, or a better one. It may notice that an answer looks wrong, and it pays for output again on later turns.

**We wrote almost everything.** Lorewright, the archive and all of the scripts are our own work, and only talon and obsidiantools are not. We also wrote the code that calls those two, and it is possible that their authors would use them better. The scripts are the work of one author, and we do not know how much the results would vary between authors. Several scripts written independently, from a description of the format alone, would be a better test than ours.

**Obsidian itself has not been asked.** The rules for the hard set follow Obsidian's manual, and we have not checked them against the application. Its own command line would provide that check and would also be the most interesting method to add, but it only works with the desktop application running. We chose the traps and we know what Lorewright handles, so the hard set may favour it without our intending it to. The hand-written case came from an adversarial review, run with a language model whose task was to break the comparison. The overall percentages on the hard set describe our choice of traps, and should not be read as rates in real vaults. We believe the best remedy is for others to contribute cases, and this is the reason we have kept the format simple.

**The questions match Lorewright's commands.** We chose most of the families because we believe a vault tool ought to answer them, and Lorewright has a command for each. As such, the fact that it is exact on tidy notes is close to being true by construction.

**The scripts know the format.** The scripts were written with knowledge of the generator, and the revised ones with knowledge of the traps as well. A script written after a brief look at a few notes would probably do worse, but we have not measured this.

**Only reading is tested.** None of the questions ask a tool to change a note. A perfect score is therefore no evidence that a tool writes, renames or moves notes safely.

**Traps share causes.** The number of traps that a method always fails is not the number of separate faults it has, and should not be read as such.

**Generated notes.** The prose is plainer and the structure more regular than in real vaults. The traps come from Obsidian's manual, the YAML and Markdown rules, and faults seen in real use. Section 6.5 shows that many of them occur in public vaults, but {{n_public}} vaults that we happened to find are not a sample from which a rate can be estimated.

**Statistics.** Questions within a vault are not independent, and all of the vaults ask the same nine kinds of question. The rank tests treat a dataset and a kind of question as one problem, which still overstates the number of independent problems.

## 10. Conclusions and future work

In this paper we have introduced the Linked Notes Archive, an open set of linked-note vaults with exact answers, and used it to evaluate command-line tools and scripts, including our own. On tidily written notes, we have shown that a correct script that reads every link in one pass is as accurate as a dedicated tool, and that it is cheaper if it is kept and reused. If there is only one question to answer, a script written for it is cheaper than either. On notes written to be difficult, every method that was written in advance failed often, and almost always silently. Lorewright failed the least of these. However, a script revised with the results in hand did better, and Lorewright repaired in the same way answered every question, which checks the repair and is not a fresh score.

We believe that the main finding does not depend on which method is ahead. None of the methods we evaluated, including our own tool, was right first time, and the archive showed which rules each of them was missing. It allowed us to improve a script from {{hard_saved}} to {{rev_full}}, and to find faults in Lorewright that its own tests had not. We hope that others will use it in the same way. Our results on real vaults support this view. The methods that had been corrected against the hard set did better there than those that had not, with one exception, and the vaults still found faults in two methods that had passed or nearly passed the hard set.

For those who search linked notes with an agent, we recommend having it read every link in one pass instead of walking from note to note, keeping the script, and checking it against the hard set or against the list of forms in Section 3.4. A vault tool provides the same without the need to write a script, provided that its rules are correct. For those who develop such tools, we recommend reading the links held in fields, testing every way that a link can be written, giving a warning when a file or a name is in doubt, and offering output that contains only names.

These results may be read as an argument for writing code instead of using a tool, and in part they are. For a single question on tidy notes, or for a set of questions that are asked repeatedly, we found nothing cheaper than a script. However, a script is only as good as its reading of the notes, and nothing in its output tells the user when that is wrong. We believe that the more useful question is not whether to use code or a tool, but which of the two has already met the notes that it is about to be given. As Section 5.4 shows, they also work well together.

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
python3 -m lwbench perf --out results/mine         # Section 5.5
python3 -m lwbench report results/mine
python3 -m lwbench try --data data --only Hard --methods lorewright-text,saved-script,one-off,grep,naive-grep,talon,obsidiantools
python3 -m lwbench archive --out data --check      # is this copy the published one?
python3 experiments/speed.py speed.jsonl           # Table 11
python3 experiments/real_vaults.py out.json "Name=/path/to/notes"    # Section 6.5, on any vault
```

Building the archive takes about three minutes and 700 MB. It needs Python 3.10 or later and nothing else, whilst the tests and `real_vaults.py` also need PyYAML and markdown-it-py. The first results for Lorewright are from the release v2.0.10-pre.156 and the later ones from v2.0.17-pre.163, both of which can be downloaded from the repository, and `$LOREWRIGHT` names the one to run. The outside tools are installed with `cargo install talon-cli --version 0.4.6 --locked` and `pip install obsidiantools==0.11.0`. The commits of the six public vaults are listed in `meta.json` in the folder `2026-12-23-gaps`.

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

{{table:traps}}

*Table C1. Share of questions answered exactly right, by trap. The rule behind each is in `bench/lwbench/hard.py` and with each question.*

{{table:hardfam}}

*Table C2. Share of questions answered exactly right, by family. The last three columns are the scripts revised afterwards (Section 6.3).*

{{table:pairs}}

*Table C3. Standard set: p values of the Wilcoxon signed-rank test for each pair of methods over the {{n_problems}} problems, with Holm's correction.*

{{table:budget}}

*Table C4. Path questions that link-aware grep answers exactly when it may run 100, 400 or 1,600 commands, on one resample of each profile.*

## References

- Asai, A., Hashimoto, K., Hajishirzi, H., Socher, R. and Xiong, C. (2020). Learning to retrieve reasoning paths over Wikipedia graph for question answering. In *ICLR*.
- Benavoli, A., Corani, G. and Mangili, F. (2016). Should we really use post-hoc tests based on mean-ranks? *Journal of Machine Learning Research*, 17(5), 1–10.
- Demšar, J. (2006). Statistical comparisons of classifiers over multiple data sets. *Journal of Machine Learning Research*, 7, 1–30.
- Min, S., Wallace, E., Singh, S., Gardner, M., Hajishirzi, H. and Zettlemoyer, L. (2019). Compositional questions do not necessitate multi-hop reasoning. In *ACL*, 4019–4024.
- Rafiei Oskooei, A., Ilci, B., Kayim, A., Uzun, M. E., Can, B., Kara, K. E., Orhan, O. and Aktas, M. S. (2026). Deep agentic search for repository-level code question answering: an empirical study. [arXiv:2608.01507](https://arxiv.org/abs/2608.01507).
- Ribeiro, M. T., Wu, T., Guestrin, C. and Singh, S. (2020). Beyond accuracy: behavioral testing of NLP models with CheckList. In *ACL*, 4902–4912.
- Sen, S., Kasturi, A., Lumer, E., Gulati, A. and Subbiah, V. K. (2026). Is grep all you need? How agent harnesses reshape agentic search. [arXiv:2605.15184](https://arxiv.org/abs/2605.15184).
- Trivedi, H., Balasubramanian, N., Khot, T. and Sabharwal, A. (2022). MuSiQue: multihop questions via single-hop question composition. *Transactions of the ACL*, 10, 539–554.
- Yang, Z., Qi, P., Zhang, S., Bengio, Y., Cohen, W. W., Salakhutdinov, R. and Manning, C. D. (2018). HotpotQA: a dataset for diverse, explainable multi-hop question answering. In *EMNLP*, 2369–2380.
