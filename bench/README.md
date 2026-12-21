# lwbench (work in progress)

A benchmark of how well, and how cheaply, tools answer questions about a linked-notes knowledge
base: grep/find/cat against the Lorewright CLI, on invented vaults whose true answers are known.

Status: generator, profiles, tasks and arms written; runner, stats, perf suite, report and tests
still to come. Plan:

- `lwbench/profiles.py`: what kind of knowledge base to invent (fantasy wiki, code docs, team wiki).
- `lwbench/worldgen.py`: seeded vault + `truth.json`, computed from the graph, not by reading back.
- `lwbench/tasks.py`: lookup, refs, path, neighbourhood, filter, ancestors, missing, unlinked, phrase.
- `lwbench/arms.py`: the careful grep baseline and the Lorewright CLI; a live-agent arm later.
- Next: runner (sizes x seeds x profiles), metrics (set F1, tokens via tiktoken when available,
  else chars/4; calls; time), stats (medians, bootstrap 95% CIs, Wilcoxon signed-rank), a perf
  suite (load, check, query, refs/around/chains/find latency and peak memory by vault size), SVG
  charts and a markdown report, unit tests, and a small CI regression run.

Found on the way: `[[Alias]]` alone is an unwritten note in Obsidian and in Lorewright (Obsidian
writes `[[Name|Alias]]`), so the generator writes alias links that way.
