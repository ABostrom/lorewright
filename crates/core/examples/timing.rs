//! Times the core's hot paths on a vault, against the targets in docs/Performance.md:
//! `cargo run --release -p lorewright-core --example timing -- <vault>`.
//! Nothing is written: edits are planned, never committed.

use std::time::Instant;

use lorewright_core::{Schema, Tx, Vault, check};

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let root = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: timing <vault>"));
    let t = Instant::now();
    let mut vault = Vault::open(&root).expect("open");
    println!("{:>8.1} ms  open {} notes", ms(t), vault.notes.len());
    let schema = Schema::load(&root.join(".types")).expect("types");

    let t = Instant::now();
    let found = check(&vault, &schema);
    println!(
        "{:>8.1} ms  full check ({} findings)",
        ms(t),
        found.values().map(Vec::len).sum::<usize>()
    );

    // One edit as the app saves it: plan without the gate's checks, then one check after.
    let rel = vault.notes[vault.notes.len() / 2].rel.clone();
    let text = std::fs::read_to_string(vault.docs.join(&rel)).expect("read") + "\nOne more line.\n";
    let t = Instant::now();
    let mut tx = Tx::new(&vault, "edit");
    tx.write(&rel, text.clone());
    let files = tx.plan(None).edits.len();
    let gated_text = text.clone();
    vault.put(&rel, Some(&text));
    let _ = check(&vault, &schema);
    println!("{:>8.1} ms  one edit, app save path ({files} file)", ms(t));
    let text = gated_text;

    // One gated edit, as a command makes it (two checks and a copy of the vault).
    let t = Instant::now();
    let mut tx = Tx::new(&vault, "edit");
    tx.write(&rel, text);
    let _ = tx.plan(Some(&schema));
    println!("{:>8.1} ms  one edit, gated (commands)", ms(t));

    // A thousand edits in one transaction.
    let n = vault.notes.len().min(1000);
    let t = Instant::now();
    let mut tx = Tx::new(&vault, "bulk");
    for note in &vault.notes[..n] {
        let text = std::fs::read_to_string(vault.docs.join(&note.rel)).unwrap_or_default();
        tx.write(&note.rel, text + "\n");
    }
    let plan = tx.plan(Some(&schema));
    println!(
        "{:>8.1} ms  {} edits in one gated transaction",
        ms(t),
        plan.edits.len()
    );
}
