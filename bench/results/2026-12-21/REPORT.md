# Lorewright benchmark report

Lorewright `lorewright 0.1.0` (commit `dd0c53c`), run 2026-12-21 23:59:10. Profiles: fantasy-wiki, code-docs, team-wiki. Sizes: 200, 1000, 5000 notes. Seeds: 1, 2, 3. 5 tasks per family per vault. Tokens: o200k_base (gpt-tokenizer). Machine: Linux-6.18.44-fc-v3140-x86_64-with-glibc2.39.

## Headline

| arm | tasks | mean F1 (95% CI) | exactly right | tokens read, total | median tokens per task | commands | seconds |
|---|---|---|---|---|---|---|---|
| lorewright-text | 1107 | 1.000 (1.000 to 1.000) | 100.0% | 248,577 | 86 | 1,320 | 55.1 |
| lorewright | 1107 | 1.000 (1.000 to 1.000) | 100.0% | 504,254 | 137 | 1,320 | 54.8 |
| grep | 1107 | 0.953 (0.941 to 0.965) | 95.3% | 5,324,916 | 364 | 40,111 | 302.8 |
| naive-grep | 1107 | 0.895 (0.878 to 0.912) | 85.1% | 5,426,226 | 378 | 40,111 | 302.4 |

Per task, careful grep read a median **3.8x** the tokens Lorewright did (95% CI 3.5x to 4.1x; geometric mean 6.4x; Wilcoxon signed-rank p < 0.0001, n = 1107), reading Lorewright's text output. Lorewright read less on 863 tasks, grep on 241.

In total over every task, careful grep read **21.4x** the tokens and ran 30.4x the commands. The total is driven by the multi-hop questions, where grep has to walk links one note at a time; the per-task median is the typical single question.

Counting Lorewright's wordier `--json` output instead: **2.7x** (95% CI 2.5x to 2.9x; geometric mean 3.7x; p < 0.0001).

## By kind of question

Simple: one note or one search (lookup, who links here, a phrase, a two-field filter). Multi-hop: following links (a path between two notes, everything of a kind within two links, ancestors). Vault-wide: one answer about the whole vault (unwritten notes, unlinked mentions).

| level | median tokens, lorewright-text | median tokens, lorewright | median tokens, grep | median tokens, naive-grep | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|---|---|---|---|
| simple | 51 | 76 | 146 | 142 | 1.000 | 1.000 | 1.000 | 0.984 | 2.0x (1.3x to 2.8x) | < 0.0001 |
| multi-hop | 112 | 190 | 6,022 | 6,022 | 1.000 | 1.000 | 0.874 | 0.874 | 16.0x (12.9x to 23.2x) | < 0.0001 |
| vault-wide | 60 | 92 | 136 | 110 | 1.000 | 1.000 | 0.995 | 0.652 | 2.2x (2.1x to 2.3x) | < 0.0001 |

## By task family

![Tokens per task by family](tokens-by-family.svg)

![F1 by family](f1-by-family.svg)

Each arm's cell: median tokens per task / median commands per task / mean F1.

| family | lorewright-text | lorewright | grep | naive-grep | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|
| lookup | 42 / 1 / 1.000 | 58 / 1 / 1.000 | 141 / 2 / 1.000 | 141 / 2 / 1.000 | 3.3x (3.2x to 3.4x) | < 0.0001 |
| refs | 111 / 1 / 1.000 | 176 / 1 / 1.000 | 99 / 2 / 1.000 | 87 / 2 / 0.937 | 0.97x (0.92x to 0.99x) | 0.0776 |
| path | 93 / 1 / 1.000 | 172 / 1 / 1.000 | 20,250 / 226 / 0.622 | 20,250 / 226 / 0.622 | 241.2x (148.5x to 303.8x) | < 0.0001 |
| neighbourhood | 410 / 1 / 1.000 | 1,223 / 1 / 1.000 | 7,304 / 56 / 1.000 | 7,304 / 56 / 1.000 | 17.3x (15.3x to 23.2x) | < 0.0001 |
| filter | 40 / 1 / 1.000 | 63 / 1 / 1.000 | 2,973 / 3 / 1.000 | 2,973 / 3 / 1.000 | 71.0x (63.6x to 82.8x) | < 0.0001 |
| ancestors | 89 / 2 / 1.000 | 122 / 2 / 1.000 | 413 / 4 / 1.000 | 413 / 4 / 1.000 | 4.5x (4.3x to 4.7x) | < 0.0001 |
| missing | 1,267 / 1 / 1.000 | 1,574 / 1 / 1.000 | 485 / 1 / 1.000 | 2,669 / 1 / 0.333 | 0.42x (0.37x to 0.64x) | < 0.0001 |
| unlinked | 54 / 1 / 1.000 | 83 / 1 / 1.000 | 131 / 1 / 0.994 | 105 / 1 / 0.716 | 2.3x (2.2x to 2.4x) | < 0.0001 |
| phrase | 213 / 1 / 1.000 | 440 / 1 / 1.000 | 106 / 1 / 1.000 | 106 / 1 / 1.000 | 0.49x (0.49x to 0.49x) | < 0.0001 |

## By vault size

![Token ratio by size](ratio-by-size.svg)

| notes | grep / Lorewright tokens, simple | grep / Lorewright tokens, multi-hop | grep / Lorewright tokens, vault-wide | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep |
|---|---|---|---|---|---|---|---|
| 200 | 2.0x (1.1x to 2.9x) | 15.3x (10.0x to 22.8x) | 2.3x (2.1x to 2.6x) | 1.000 | 1.000 | 0.995 | 0.937 |
| 1,000 | 1.9x (1.1x to 3.1x) | 16.0x (9.5x to 35.0x) | 2.2x (2.1x to 2.3x) | 1.000 | 1.000 | 0.959 | 0.908 |
| 5,000 | 2.1x (1.1x to 2.9x) | 17.7x (9.4x to 38.5x) | 2.2x (2.0x to 2.3x) | 1.000 | 1.000 | 0.905 | 0.841 |

## By kind of knowledge base

| profile | F1, lorewright-text | F1, lorewright | F1, grep | F1, naive-grep | grep / Lorewright tokens (95% CI) | p |
|---|---|---|---|---|---|---|
| code-docs | 1.000 | 1.000 | 0.957 | 0.899 | 4.0x (3.2x to 4.7x) | < 0.0001 |
| fantasy-wiki | 1.000 | 1.000 | 0.957 | 0.894 | 3.9x (3.5x to 4.3x) | < 0.0001 |
| team-wiki | 1.000 | 1.000 | 0.946 | 0.893 | 3.7x (3.2x to 4.1x) | < 0.0001 |

## Speed and memory

Each command is a fresh process (it reads the vault every time), warm file cache, median of repeated runs. Peak memory is the process's max RSS. The scaling exponent is the slope of log time on log notes (1.0 = time grows in step with the vault).

![Latency by vault size](latency.svg)

![Peak memory by vault size](memory.svg)

Median over the profiles at each size.

| command | 200 notes | 1,000 notes | 5,000 notes | 20,000 notes | scaling exponent | peak memory at 20,000 |
|---|---|---|---|---|---|---|
| stats | 9 ms | 22 ms | 71 ms | 299 ms | 0.76 | 51 MB |
| check | 8 ms | 22 ms | 80 ms | 290 ms | 0.78 | 51 MB |
| query | 9 ms | 23 ms | 93 ms | 332 ms | 0.80 | 60 MB |
| get | 9 ms | 15 ms | 52 ms | 186 ms | 0.66 | 48 MB |
| refs | 10 ms | 29 ms | 136 ms | 768 ms | 0.94 | 186 MB |
| around | 10 ms | 29 ms | 163 ms | 709 ms | 0.95 | 185 MB |
| chains | 9 ms | 29 ms | 206 ms | 943 ms | 1.02 | 189 MB |
| find | 9 ms | 22 ms | 82 ms | 378 ms | 0.81 | 49 MB |
| missing | 9 ms | 16 ms | 61 ms | 222 ms | 0.71 | 49 MB |
| mentions | 9 ms | 18 ms | 65 ms | 216 ms | 0.71 | 52 MB |
| grep -r (floor) | 6 ms | 7 ms | 24 ms | 67 ms | 0.56 | 6 MB |

## How this was measured

- **Vaults are generated, not borrowed.** `lwbench.worldgen` builds a knowledge base as a graph from a seed, writes it as Markdown notes with typed frontmatter, and writes the true answers beside it. The truth comes from the graph, never from reading the vault back, so no tool marks its own homework. Three kinds of knowledge base: a game world, an engineering wiki (modules, services, APIs, decisions) and a team wiki (people, projects, meetings).
- **Real-vault traps are planted:** links in another case, links with display text and aliases, names inside other names, names said in prose without a link (sometimes on a line that also links them), links to unwritten notes, hubs.
- **Arms answer from tool output alone, with perfect reasoning.** This measures what each tool lets an agent find and what it costs to read, not how well a model reasons. `grep` is the careful baseline (find, grep and cat used well: case-insensitive where links are, `-l` where only names are needed, cutting links out before looking for plain mentions). `naive-grep` is the same with a hurried first try's shortcuts. `lorewright` reads the CLI's `--json` output, which is wordier than its text output, so its cost is if anything overstated.
- **Cost** is every command and everything it printed, in tokens. **Accuracy** is precision, recall and F1 of the answer set against the truth (a path length scores 1 when equal). Pairs are the same task on the same vault; ratios are per task, summarised by the median with a 95% percentile bootstrap CI (2,000 resamples), and tested with a two-sided Wilcoxon signed-rank test on log tokens.
- **Limits:** no live model in the loop yet (the next layer); generated prose is plainer than real writing; one machine; times include process start. Re-run with `python3 -m lwbench all` (see bench/README.md).

