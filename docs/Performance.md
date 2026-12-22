# Performance

The targets, from the plugins design: **50 ms** for one edit (save, recheck), **2 s** per thousand
edits in one change, **10 s** for a full check of 10,000 notes.

## Measuring

```
python scripts/big-vault.py ../Renascitur /tmp/big 15     # ~10k notes: the real vault, 15 times
lorewright --root /tmp/big check --profile                # load, .types and each rule, slowest first
cargo run --release -p lorewright-core --example timing -- /tmp/big
```

`big-vault.py` copies every note N times under `copyN/`, renaming each copy and pointing its links
at the same copy, so the link graph keeps its real shape. `check --profile` (also `--json`) times
reading the vault and each checker rule. The `timing` example times the core's hot paths: a full
check, one edit as the app saves it, one gated edit as a command makes it, and a thousand edits in
one transaction. It plans, never writes.

## Where it stands (19 Dec, 10,275 notes, 4 cores, release build)

| What | Before | Now | Target |
|---|---|---|---|
| Full check (core and plugin rules) | 120 ms | 28 ms | 10 s |
| Read the vault | 130 ms | 130 ms | (once, on open) |
| One edit, app save | ~400 ms, estimated (three full checks and a copy) | ~45 ms | 50 ms |
| One gated edit (CLI command) | ~300 ms, estimated | ~100 ms | |
| 1,395 edits in one change (`add --where`) | 4.9 s | 0.9 s | 2.8 s |

What changed:

- **Links are scanned, not matched by a regex.** Every rule reads links. The shared regex was the
  biggest cost in one thread and made threads queue for its cache. The scanner gives identical
  results across the whole Renascitur vault (a test keeps the odd cases).
- **Rules run side by side.** They only read the vault, so a check runs them across the cores;
  the web build has no threads and runs them in turn.
- **A transaction updates its copy of the vault once.** It used to rebuild the name index for every
  file it touched, which made a bulk edit quadratic.
- **The app checks once per save.** Typing never blocks a save, so the save skips the gate's
  before-and-after checks and uses the last check as "before".
- **Every recheck in the app runs in the background**, the one after a save too. The last problems
  stay up until the new ones are ready. One check runs at a time: whatever changes meanwhile, it
  runs once more when it ends. (A command, such as a rename, still checks before it writes, since it
  may be refused.)
- **Plugins' suggestions, the preview's code blocks and extension panels are asked for in the
  background.** The suggestion list waits half a second for them at most, a preview 20 ms per
  change.

## Next, if a vault outgrows this

- Recheck only what an edit can affect (the note, what links to it, what it links to), as the
  design's watch-based reruns describe. A full check at 10k notes is already under the edit budget,
  so this waits until a vault or a plugin's rules need it.
- Read the vault in parallel on open (130 ms at 10k notes, all of it parsing).

Plugins in a sandbox have costs of their own: see [Packages.md](Packages.md#what-it-costs).
