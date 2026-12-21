---
components: [concept]
status: done
summary: The targets, how to measure, and where it stands
area: "[[Working on Lorewright]]"
see_also:
  - "[[lorewright check]]"
covers:
  - crates/core/examples/**
  - scripts/big-vault.py
verified_at: 69bbf1b9acb57c3b190bd16c5923dc5f363d9502
---
# Speed

## In short

Targets: **50 ms** for one edit (save and recheck), **2 s** per thousand edits in one change,
**10 s** for a full check of 10,000 notes. Measured at 10,275 notes on four cores: a full check
takes about 28 ms, one app save about 45 ms, 1,395 edits in one change 0.9 s.

## Details

```
python scripts/big-vault.py ../Renascitur /tmp/big 15     # ~10k notes from a real vault
lorewright --root /tmp/big check --profile                # load, .types and each rule, slowest first
cargo run --release -p lorewright-core --example timing -- /tmp/big
```

What keeps it fast: links are scanned, not matched by a regex; rules run side by side; a
transaction updates its copy of the vault once; the app checks once per save.
