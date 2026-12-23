# Lorewright benchmark report

Lorewright `lorewright 2.0.10-pre.156` (commit `d998bca (the published build v2.0.10-pre.156, linux-x64)`), run 2026-12-22 23:59:29. Profiles: fantasy-wiki, code-docs, team-wiki, research-notes, product-support. Sizes: 200, 1000, 5000 notes. Seeds: 1, 2, 3. 5 tasks per family per vault. Tokens: o200k_base (gpt-tokenizer). Machine: Linux-6.18.44-fc-v4990-x86_64-with-glibc2.39.

## Headline

| arm | tasks it has commands for | mean F1 (95% CI) | exactly right | tokens read, total | median tokens per task | commands | seconds |
|---|---|---|---|---|---|---|---|
| lorewright-text | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 397,701 | 85 | 2,158 | 234.3 |
| lorewright | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 791,665 | 134 | 2,158 | 223.8 |
| saved-script | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 150,307 | 28 | 1,833 | 196.3 |
| one-off | 1833 of 1833 | 1.000 (1.000 to 1.000) | 100.0% | 304,021 | 103 | 1,833 | 57.0 |
| grep | 1833 of 1833 | 0.953 (0.944 to 0.963) | 95.3% | 9,536,018 | 346 | 64,698 | 505.2 |
| naive-grep | 1833 of 1833 | 0.898 (0.886 to 0.911) | 84.9% | 9,715,208 | 358 | 64,923 | 507.9 |
| talon | 1608 of 1833 | 0.846 (0.831 to 0.861) | 72.9% | 33,663,382 | 323 | 37,343 | 3586.4 |

Tokens against Lorewright (text), on the same tasks (over 1x: Lorewright read less). A saved script's text and a tool's own instructions are one-time costs and are not in these figures.

| method | median ratio (95% CI) | geometric mean | total | Lorewright cheaper | it was cheaper | Wilcoxon p |
|---|---|---|---|---|---|---|
| saved script | 0.38x (0.37x to 0.40x) | 0.39x | 0.38x | 0 | 1833 | < 0.0001 |
| one-off script | 1.3x (1.2x to 1.3x) | 1.1x | 0.76x | 1158 | 670 | < 0.0001 |
| link-aware grep | 3.8x (3.6x to 4.0x) | 6.4x | 24.0x | 1369 | 462 | < 0.0001 |

## Ranks over problems

A problem is one dataset (vault) and one task family. Each method's score on a problem is its mean F1, or its median tokens read, over that problem's tasks. Methods are ranked on each problem (1 is best; ties share the mean rank) and the average ranks compared with the Friedman test and the Nemenyi post-hoc test (Demsar, 2006). Methods joined by a bar in a critical difference diagram are not significantly different at alpha 0.05.

Coverage: talon has no command for unlinked. Problems of those families are left out of the ranks below, as a classifier that cannot take a dataset's kind of data is left off that dataset.

| measure | problems | rank, Lorewright (text) | rank, Lorewright (JSON) | rank, saved script | rank, one-off script | rank, link-aware grep | rank, literal grep | rank, talon | Friedman chi2 | Iman-Davenport F | CD |
|---|---|---|---|---|---|---|---|---|---|---|---|
| accuracy | 360 | 3.64 | 3.64 | 3.64 | 3.64 | 3.92 | 4.67 | 4.86 | 132.5 | 23.5 | 0.475 |
| cost | 360 | 3.08 | 4.46 | 1.00 | 2.70 | 5.07 | 5.53 | 6.17 | 1537.5 | 886.7 | 0.475 |

![Critical difference diagram, accuracy](cd-accuracy.svg)

![Critical difference diagram, cost](cd-cost.svg)

Pairwise, Lorewright (text) against each other method, per problem (wins are Lorewright (text)'s):

| against | measure | wins | draws | losses |
|---|---|---|---|---|
| saved script | accuracy | 0 | 405 | 0 |
| saved script | cost | 0 | 0 | 405 |
| one-off script | accuracy | 0 | 405 | 0 |
| one-off script | cost | 229 | 4 | 172 |
| link-aware grep | accuracy | 32 | 373 | 0 |
| link-aware grep | cost | 274 | 0 | 131 |
| literal grep | accuracy | 151 | 254 | 0 |
| literal grep | cost | 321 | 1 | 83 |
| talon | accuracy | 123 | 237 | 0 |
| talon | cost | 360 | 0 | 0 |

## By kind of question

Simple: one note or one search (lookup, who links here, a phrase, a two-field filter). Multi-hop: following links (a path between two notes, everything of a kind within two links, ancestors). Vault-wide: one answer about the whole vault (unwritten notes, unlinked mentions).

| level | median tokens, lorewright-text | median tokens, lorewright | median tokens, saved-script | median tokens, one-off | median tokens, grep | median tokens, naive-grep | median tokens, talon | F1, lorewright-text | F1, lorewright | F1, saved-script | F1, one-off | F1, grep | F1, naive-grep | F1, talon | saved script / Lorewright | one-off script / Lorewright | link-aware grep / Lorewright |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| simple | 52 | 87 | 30 | 73 | 141 | 142 | 168 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.985 | 0.935 | 0.51x (0.49x to 0.51x) | 1.1x (0.92x to 1.2x) | 1.2x (0.99x to 2.7x) |
| multi-hop | 101 | 176 | 29 | 156 | 5,489 | 5,489 | 9,308 | 1.000 | 1.000 | 1.000 | 1.000 | 0.874 | 0.874 | 0.717 | 0.31x (0.31x to 0.33x) | 1.2x (1.1x to 1.3x) | 18.1x (15.3x to 24.4x) |
| vault-wide | 60 | 92 | 23 | 122 | 134 | 108 | 77,720 | 1.000 | 1.000 | 1.000 | 1.000 | 0.994 | 0.668 | 1.000 | 0.38x (0.37x to 0.39x) | 2.0x (2.0x to 2.1x) | 2.2x (2.2x to 2.3x) |

## By task family

![Tokens per task by family](tokens-by-family.svg)

Each arm's cell: median tokens per task / median commands per task / mean F1.

| family | lorewright-text | lorewright | saved-script | one-off | grep | naive-grep | talon | saved script / Lorewright | one-off script / Lorewright | link-aware grep / Lorewright |
|---|---|---|---|---|---|---|---|---|---|---|
| lookup | 41 / 1 / 1.000 | 56 / 1 / 1.000 | 22 / 1 / 1.000 | 52 / 1 / 1.000 | 138 / 2 / 1.000 | 138 / 2 / 1.000 | 80 / 1 / 1.000 | 0.53x (0.53x to 0.54x) | 1.3x (1.3x to 1.3x) | 3.4x (3.3x to 3.4x) |
| refs | 125 / 1 / 1.000 | 203 / 1 / 1.000 | 43 / 1 / 1.000 | 78 / 1 / 1.000 | 86 / 1 / 1.000 | 93 / 2 / 0.939 | 340 / 1 / 0.741 | 0.37x (0.35x to 0.40x) | 0.68x (0.62x to 0.71x) | 0.74x (0.70x to 0.78x) |
| path | 90 / 1 / 1.000 | 165 / 1 / 1.000 | 21 / 1 / 1.000 | 156 / 1 / 1.000 | 17,278 / 180 / 0.627 | 17,278 / 180 / 0.627 | 29,495 / 79 / 0.636 | 0.23x (0.23x to 0.24x) | 1.7x (1.7x to 1.8x) | 219.2x (138.8x to 315.5x) |
| neighbourhood | 331 / 1 / 1.000 | 1,027 / 1 / 1.000 | 169 / 1 / 1.000 | 344 / 1 / 1.000 | 7,451 / 56 / 1.000 | 7,451 / 56 / 1.000 | 22,486 / 3 / 0.511 | 0.51x (0.51x to 0.52x) | 1.0x (0.99x to 1.1x) | 20.4x (17.3x to 26.5x) |
| filter | 41 / 1 / 1.000 | 62 / 1 / 1.000 | 29 / 1 / 1.000 | 79 / 1 / 1.000 | 2,978 / 2 / 1.000 | 2,978 / 2 / 1.000 | 120 / 1 / 1.000 | 0.72x (0.71x to 0.73x) | 2.0x (2.0x to 2.0x) | 69.0x (61.5x to 88.7x) |
| ancestors | 87 / 2 / 1.000 | 118 / 2 / 1.000 | 28 / 1 / 1.000 | 90 / 1 / 1.000 | 377 / 4 / 1.000 | 377 / 4 / 1.000 | 165 / 2 / 1.000 | 0.32x (0.31x to 0.33x) | 1.0x (1.0x to 1.1x) | 4.4x (4.3x to 4.6x) |
| missing | 1,131 / 1 / 1.000 | 1,407 / 1 / 1.000 | 395 / 1 / 1.000 | 454 / 1 / 1.000 | 479 / 1 / 1.000 | 2,658 / 1 / 0.307 | 77,720 / 1 / 1.000 | 0.35x (0.34x to 0.35x) | 0.40x (0.39x to 0.45x) | 0.43x (0.40x to 0.47x) |
| unlinked | 53 / 1 / 1.000 | 82 / 1 / 1.000 | 22 / 1 / 1.000 | 120 / 1 / 1.000 | 130 / 1 / 0.993 | 104 / 1 / 0.741 | n/a | 0.39x (0.38x to 0.41x) | 2.1x (2.1x to 2.2x) | 2.3x (2.2x to 2.4x) |
| phrase | 216 / 1 / 1.000 | 446 / 1 / 1.000 | 59 / 1 / 1.000 | 101 / 1 / 1.000 | 107 / 1 / 1.000 | 107 / 1 / 1.000 | 894 / 1 / 1.000 | 0.28x (0.27x to 0.28x) | 0.46x (0.45x to 0.46x) | 0.49x (0.48x to 0.49x) |

## By vault size

| notes | F1, lorewright-text | F1, lorewright | F1, saved-script | F1, one-off | F1, grep | F1, naive-grep | F1, talon | saved script / Lorewright | one-off script / Lorewright | link-aware grep / Lorewright |
|---|---|---|---|---|---|---|---|---|---|---|
| 200 | 1.000 | 1.000 | 1.000 | 1.000 | 0.998 | 0.939 | 0.890 | 0.38x (0.36x to 0.41x) | 1.3x (1.2x to 1.3x) | 3.8x (3.4x to 4.1x) |
| 1,000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.959 | 0.908 | 0.842 | 0.39x (0.36x to 0.42x) | 1.3x (1.2x to 1.3x) | 3.7x (3.4x to 4.1x) |
| 5,000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.904 | 0.848 | 0.808 | 0.38x (0.36x to 0.42x) | 1.2x (1.2x to 1.3x) | 3.8x (3.5x to 4.1x) |

## By kind of knowledge base

| profile | F1, lorewright-text | F1, lorewright | F1, saved-script | F1, one-off | F1, grep | F1, naive-grep | F1, talon | saved script / Lorewright | one-off script / Lorewright | link-aware grep / Lorewright |
|---|---|---|---|---|---|---|---|---|---|---|
| code-docs | 1.000 | 1.000 | 1.000 | 1.000 | 0.954 | 0.897 | 0.877 | 0.38x (0.34x to 0.40x) | 1.3x (1.3x to 1.4x) | 4.0x (3.2x to 4.7x) |
| fantasy-wiki | 1.000 | 1.000 | 1.000 | 1.000 | 0.949 | 0.886 | 0.777 | 0.38x (0.36x to 0.42x) | 1.1x (0.93x to 1.2x) | 3.9x (3.5x to 4.3x) |
| product-support | 1.000 | 1.000 | 1.000 | 1.000 | 0.961 | 0.909 | 0.860 | 0.37x (0.35x to 0.42x) | 1.3x (1.3x to 1.4x) | 4.2x (3.5x to 4.9x) |
| research-notes | 1.000 | 1.000 | 1.000 | 1.000 | 0.959 | 0.909 | 0.857 | 0.42x (0.37x to 0.47x) | 1.2x (1.1x to 1.3x) | 3.6x (3.2x to 3.8x) |
| team-wiki | 1.000 | 1.000 | 1.000 | 1.000 | 0.944 | 0.890 | 0.860 | 0.39x (0.37x to 0.44x) | 1.2x (1.1x to 1.3x) | 3.7x (3.2x to 4.1x) |

## Speed and memory

Each command is a fresh process (it reads the vault every time), warm file cache, median of repeated runs. Peak memory is the process's max RSS. The scaling exponent is the slope of log time on log notes (1.0 = time grows in step with the vault).

![Latency by vault size](latency.svg)

![Peak memory by vault size](memory.svg)

Median over the profiles at each size.

| command | 200 notes | 1,000 notes | 5,000 notes | 20,000 notes | scaling exponent | peak memory at 20,000 |
|---|---|---|---|---|---|---|
| stats | 22 ms | 50 ms | 190 ms | 686 ms | 0.75 | 153 MB |
| check | 21 ms | 54 ms | 186 ms | 914 ms | 0.81 | 299 MB |
| query | 12 ms | 27 ms | 81 ms | 289 ms | 0.69 | 71 MB |
| get | 11 ms | 18 ms | 49 ms | 159 ms | 0.58 | 57 MB |
| refs | 17 ms | 44 ms | 161 ms | 697 ms | 0.80 | 222 MB |
| around | 17 ms | 43 ms | 152 ms | 846 ms | 0.83 | 223 MB |
| chains | 16 ms | 50 ms | 199 ms | 1,004 ms | 0.89 | 224 MB |
| find | 57 ms | 231 ms | 1,186 ms | 4,422 ms | 0.95 | 136 MB |
| missing | 11 ms | 22 ms | 82 ms | 238 ms | 0.68 | 58 MB |
| mentions | 11 ms | 20 ms | 63 ms | 191 ms | 0.63 | 61 MB |
| grep -r (floor) | 5 ms | 8 ms | 21 ms | 73 ms | 0.59 | 6 MB |

## How this was measured

- **Vaults are generated, not borrowed.** `lwbench.worldgen` builds a knowledge base as a graph from a seed, writes it as Markdown notes with typed frontmatter, and writes the true answers beside it. The truth comes from the graph, never from reading the vault back, so no tool marks its own homework. Three kinds of knowledge base: a game world, an engineering wiki (modules, services, APIs, decisions) and a team wiki (people, projects, meetings).
- **Real-vault traps are planted:** links in another case, links with display text and aliases, names inside other names, names said in prose without a link (sometimes on a line that also links them), links to unwritten notes, hubs.
- **Arms answer from tool output alone, with perfect reasoning.** This measures what each tool lets an agent find and what it costs to read, not how well a model reasons. `grep` is link-aware grep (find, grep and cat, allowing for how links are written: case-insensitive where links are, `-l` where only names are needed, cutting links out before looking for plain mentions). `naive-grep` is literal grep, the same without those allowances. `lorewright` reads the CLI's `--json` output, which is wordier than its text output, so its cost is if anything overstated.
- **Cost** is every command and everything it printed, in tokens. **Accuracy** is precision, recall and F1 of the answer set against the truth (a path length scores 1 when equal). Pairs are the same task on the same vault; ratios are per task, summarised by the median with a 95% percentile bootstrap CI (2,000 resamples), and tested with a two-sided Wilcoxon signed-rank test on log tokens.
- **Limits:** no live model in the loop yet (the next layer); generated prose is plainer than real writing; one machine; times include process start. Re-run with `python3 -m lwbench all` (see bench/README.md).

