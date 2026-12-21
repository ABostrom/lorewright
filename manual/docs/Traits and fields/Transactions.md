---
components: [concept]
status: done
summary: How every change is planned, checked, written in one go and journalled
area: "[[Traits and fields]]"
see_also:
  - "[[Undo and the journal]]"
  - "[[The checker]]"
covers:
  - crates/core/src/tx.rs
  - crates/core/src/ops.rs
verified_at: 41063f88b6a3cfb474625111c105da96c676bedf
---
# Transactions

## In short

Every change Lorewright makes, from one keystroke's save to a thousand-note `add --where`, is a
transaction: planned in memory, checked, written atomically, and journalled for undo.

## Details

1. **Plan.** The edits are made to a copy of the vault in memory, with two-way partners and
   `updated:` dates added.
2. **Check.** The checker runs on the result. A change that would add checker *errors* is refused
   (pass `--force` on the command line to write it anyway). Warnings never block.
3. **Write.** Each file is written to a temporary file and renamed into place. A file that changed
   on disk since it was read is refused rather than overwritten. Nothing is written outside the
   vault (its `maps/` beside it excepted).
4. **Journal.** What each file was before goes into the journal, so one undo takes the whole change
   back ([[Undo and the journal]]).

`--dry-run` on any command shows the diff from step 1 and writes nothing.
