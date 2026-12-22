# Lorewright benchmark report

Lorewright `lorewright 0.1.0` (commit `98bed5b + PR #247 (dotted note names)`), run 2026-12-22 12:52:11. Profiles: fantasy-wiki, code-docs, team-wiki, research-notes, product-support. Sizes: 200, 1000, 5000 notes. Seeds: 1, 2, 3. 5 tasks per family per vault. Tokens: o200k_base (gpt-tokenizer). Machine: Linux-6.18.44-fc-v4990-x86_64-with-glibc2.39.

## Headline

| arm | tasks it has commands for | mean F1 (95% CI) | exactly right | tokens read, total | median tokens per task | commands | seconds |
|---|---|---|---|---|---|---|---|
| lorewright-text | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 397,701 | 85 | 2,158 | 98.9 |
| lorewright | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 790,990 | 134 | 2,158 | 97.2 |
| grep | 1833 of 1833 | 0.953 (0.944 to 0.962) | 95.3% | 9,591,406 | 346 | 64,914 | 531.8 |
| naive-grep | 1833 of 1833 | 0.898 (0.885 to 0.910) | 84.9% | 9,765,371 | 358 | 64,914 | 540.8 |
| talon | 1608 of 1833 | 0.846 (0.831 to 0.861) | 72.9% | 33,663,382 | 323 | 37,343 | 3586.4 |

Per task, link-aware grep read a median **3.8x** the tokens Lorewright did (95% CI 3.6x to 4.0x; geometric mean 6.6x; Wilcoxon signed-rank p < 0.0001, n = 1833), reading Lorewright's text output. Lorewright read less on 1428 tasks, grep on 399.

In total over every task, link-aware grep read **24.1x** the tokens and ran 30.1x the commands. The total is driven by the multi-hop questions, where grep has to walk links one note at a time; the per-task median is the typical single question.

Counting Lorewright's wordier `--json` output instead: **2.7x** (95% CI 2.6x to 2.8x; geometric mean 3.8x; p < 0.0001).

## Ranks over problems

A problem is one dataset (vault) and one task family. Each method's score on a problem is its mean F1, or its median tokens read, over that problem's tasks. Methods are ranked on each problem (1 is best; ties share the mean rank) and the average ranks compared with the Friedman test and the Nemenyi post-hoc test (Demsar, 2006). Methods joined by a bar in a critical difference diagram are not significantly different at alpha 0.05.

Coverage: talon has no command for unlinked. Problems of those families are left out of the ranks below, as a classifier that cannot take a dataset's kind of data is left off that dataset.

| measure | problems | rank, Lorewright (text) | rank, Lorewright (JSON) | rank, link-aware grep | rank, literal grep | rank, talon | Friedman chi2 | Iman-Davenport F | CD |
|---|---|---|---|---|---|---|---|---|---|
| accuracy | 360 | 2.64 | 2.64 | 2.84 | 3.37 | 3.52 | 99.0 | 26.5 | 0.321 |
| cost | 360 | 1.56 | 2.63 | 3.21 | 3.43 | 4.17 | 546.9 | 219.9 | 0.321 |

![Critical difference diagram, accuracy](cd-accuracy.svg)

![Critical difference diagram, cost](cd-cost.svg)

Pairwise, Lorewright (text) against each other method, per problem (wins are Lorewright (text)'s):

| against | measure | wins | draws | losses |
|---|---|---|---|---|
| link-aware grep | accuracy | 32 | 373 | 0 |
| link-aware grep | cost | 286 | 1 | 118 |
| literal grep | accuracy | 151 | 254 | 0 |
| literal grep | cost | 321 | 1 | 83 |
| talon | accuracy | 123 | 237 | 0 |
| talon | cost | 360 | 0 | 0 |

![Pairwise cost](pairwise-cost.svg)

## By kind of question

Simple: one note or one search (lookup, who links here, a phrase, a two-field filter). Multi-hop: following links (a path between two notes, everything of a kind within two links, ancestors). Vault-wide: one answer about the whole vault (unwritten notes, unlinked mentions).

| level | median tokens, lorewright-text | median tokens, lorewright | median tokens, grep | median tokens, naive-grep | median tokens, talon | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep | F1, talon | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| simple | 52 | 87 | 146 | 142 | 168 | 1.000 | 1.000 | 1.000 | 0.985 | 0.935 | 1.5x (1.3x to 2.7x) | < 0.0001 |
| multi-hop | 101 | 176 | 5,585 | 5,585 | 9,308 | 1.000 | 1.000 | 0.874 | 0.874 | 0.717 | 17.3x (15.1x to 24.2x) | < 0.0001 |
| vault-wide | 60 | 92 | 134 | 108 | 77,720 | 1.000 | 1.000 | 0.994 | 0.668 | 1.000 | 2.2x (2.2x to 2.3x) | < 0.0001 |

## By task family

![Tokens per task by family](tokens-by-family.svg)

Each arm's cell: median tokens per task / median commands per task / mean F1.

| family | lorewright-text | lorewright | grep | naive-grep | talon | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|---|
| lookup | 41 / 1 / 1.000 | 56 / 1 / 1.000 | 138 / 2 / 1.000 | 138 / 2 / 1.000 | 80 / 1 / 1.000 | 3.4x (3.3x to 3.4x) | < 0.0001 |
| refs | 125 / 1 / 1.000 | 203 / 1 / 1.000 | 108 / 2 / 1.000 | 93 / 2 / 0.939 | 340 / 1 / 0.741 | 0.97x (0.92x to 0.99x) | 0.0070 |
| path | 90 / 1 / 1.000 | 165 / 1 / 1.000 | 16,464 / 162 / 0.627 | 16,464 / 162 / 0.627 | 29,495 / 79 / 0.636 | 178.3x (141.4x to 295.5x) | < 0.0001 |
| neighbourhood | 331 / 1 / 1.000 | 1,027 / 1 / 1.000 | 7,451 / 56 / 1.000 | 7,451 / 56 / 1.000 | 22,486 / 3 / 0.511 | 20.4x (17.3x to 26.5x) | < 0.0001 |
| filter | 41 / 1 / 1.000 | 62 / 1 / 1.000 | 3,123 / 3 / 1.000 | 3,123 / 3 / 1.000 | 120 / 1 / 1.000 | 72.5x (64.8x to 92.8x) | < 0.0001 |
| ancestors | 87 / 2 / 1.000 | 118 / 2 / 1.000 | 377 / 4 / 1.000 | 377 / 4 / 1.000 | 165 / 2 / 1.000 | 4.4x (4.3x to 4.6x) | < 0.0001 |
| missing | 1,131 / 1 / 1.000 | 1,407 / 1 / 1.000 | 479 / 1 / 1.000 | 2,658 / 1 / 0.307 | 77,720 / 1 / 1.000 | 0.43x (0.40x to 0.47x) | < 0.0001 |
| unlinked | 53 / 1 / 1.000 | 82 / 1 / 1.000 | 130 / 1 / 0.993 | 104 / 1 / 0.741 | n/a | 2.3x (2.2x to 2.4x) | < 0.0001 |
| phrase | 216 / 1 / 1.000 | 443 / 1 / 1.000 | 107 / 1 / 1.000 | 107 / 1 / 1.000 | 894 / 1 / 1.000 | 0.49x (0.48x to 0.49x) | < 0.0001 |

## By vault size

![Token ratio by size](ratio-by-size.svg)

| notes | grep / Lorewright tokens, simple | grep / Lorewright tokens, multi-hop | grep / Lorewright tokens, vault-wide | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep | F1, talon |
|---|---|---|---|---|---|---|---|---|
| 200 | 1.5x (1.1x to 2.9x) | 15.6x (11.8x to 20.2x) | 2.2x (2.1x to 2.3x) | 1.000 | 1.000 | 0.998 | 0.939 | 0.890 |
| 1,000 | 1.9x (1.1x to 3.0x) | 19.3x (13.3x to 33.2x) | 2.2x (2.1x to 2.3x) | 1.000 | 1.000 | 0.961 | 0.909 | 0.842 |
| 5,000 | 2.0x (1.1x to 2.8x) | 24.5x (14.3x to 36.2x) | 2.2x (2.1x to 2.3x) | 1.000 | 1.000 | 0.902 | 0.846 | 0.808 |

## By kind of knowledge base

| profile | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep | F1, talon | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|---|
| code-docs | 1.000 | 1.000 | 0.946 | 0.889 | 0.877 | 4.0x (3.2x to 4.7x) | < 0.0001 |
| fantasy-wiki | 1.000 | 1.000 | 0.951 | 0.889 | 0.777 | 3.9x (3.5x to 4.3x) | < 0.0001 |
| product-support | 1.000 | 1.000 | 0.964 | 0.911 | 0.860 | 4.2x (3.5x to 4.9x) | < 0.0001 |
| research-notes | 1.000 | 1.000 | 0.954 | 0.903 | 0.857 | 3.6x (3.2x to 3.8x) | < 0.0001 |
| team-wiki | 1.000 | 1.000 | 0.952 | 0.898 | 0.860 | 3.7x (3.2x to 4.1x) | < 0.0001 |

## Speed and memory

Each command is a fresh process (it reads the vault every time), warm file cache, median of repeated runs. Peak memory is the process's max RSS. The scaling exponent is the slope of log time on log notes (1.0 = time grows in step with the vault).

![Latency by vault size](latency.svg)

![Peak memory by vault size](memory.svg)

Median over the profiles at each size.

| command | 200 notes | 1,000 notes | 5,000 notes | 20,000 notes | scaling exponent | peak memory at 20,000 |
|---|---|---|---|---|---|---|
| stats | 11 ms | 25 ms | 86 ms | 346 ms | 0.75 | 60 MB |
| check | 11 ms | 25 ms | 88 ms | 338 ms | 0.74 | 60 MB |
| query | 11 ms | 29 ms | 101 ms | 359 ms | 0.76 | 71 MB |
| get | 9 ms | 19 ms | 61 ms | 204 ms | 0.68 | 57 MB |
| refs | 12 ms | 35 ms | 137 ms | 695 ms | 0.88 | 257 MB |
| around | 10 ms | 28 ms | 147 ms | 770 ms | 0.94 | 257 MB |
| chains | 13 ms | 39 ms | 168 ms | 1,102 ms | 0.95 | 260 MB |
| find | 10 ms | 28 ms | 95 ms | 424 ms | 0.80 | 58 MB |
| missing | 8 ms | 20 ms | 77 ms | 284 ms | 0.77 | 58 MB |
| mentions | 9 ms | 20 ms | 61 ms | 242 ms | 0.72 | 61 MB |
| grep -r (floor) | 5 ms | 8 ms | 24 ms | 81 ms | 0.60 | 6 MB |

## How this was measured

- **Vaults are generated, not borrowed.** `lwbench.worldgen` builds a knowledge base as a graph from a seed, writes it as Markdown notes with typed frontmatter, and writes the true answers beside it. The truth comes from the graph, never from reading the vault back, so no tool marks its own homework. Three kinds of knowledge base: a game world, an engineering wiki (modules, services, APIs, decisions) and a team wiki (people, projects, meetings).
- **Real-vault traps are planted:** links in another case, links with display text and aliases, names inside other names, names said in prose without a link (sometimes on a line that also links them), links to unwritten notes, hubs.
- **Arms answer from tool output alone, with perfect reasoning.** This measures what each tool lets an agent find and what it costs to read, not how well a model reasons. `grep` is link-aware grep (find, grep and cat, allowing for how links are written: case-insensitive where links are, `-l` where only names are needed, cutting links out before looking for plain mentions). `naive-grep` is literal grep, the same without those allowances. `lorewright` reads the CLI's `--json` output, which is wordier than its text output, so its cost is if anything overstated.
- **Cost** is every command and everything it printed, in tokens. **Accuracy** is precision, recall and F1 of the answer set against the truth (a path length scores 1 when equal). Pairs are the same task on the same vault; ratios are per task, summarised by the median with a 95% percentile bootstrap CI (2,000 resamples), and tested with a two-sided Wilcoxon signed-rank test on log tokens.
- **Limits:** no live model in the loop yet (the next layer); generated prose is plainer than real writing; one machine; times include process start. Re-run with `python3 -m lwbench all` (see bench/README.md).

