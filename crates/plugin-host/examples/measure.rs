//! What a vault costs the sandbox: time and memory for a plugin to get all of it, and to hear of one
//! changed note. `cargo run --release -p lorewright-plugin-host --example measure -- <vault> <package>..`

use std::path::Path;
use std::time::{Duration, Instant};

use lorewright_core::check::Cx;
use lorewright_core::{Note, Schema, Vault};
use lorewright_panel::Driver;
use lorewright_plugin::Plugin;
use lorewright_plugin_host::Package;

fn memory() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmRSS")).unwrap_or("0");
    let kb: f64 = line
        .split_whitespace()
        .find_map(|w| w.parse().ok())
        .unwrap_or(0.);
    kb / 1024.
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let done = f();
    (done, start.elapsed())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(&args[0]);
    let before = memory();
    let mut vault = Vault::open(root).map_err(|e| e.to_string())?;
    let types = || Schema::load(&root.join(".types"));
    let schema = types()?;
    println!(
        "{} notes, {:.0} MB in the app",
        vault.notes.len(),
        memory() - before
    );
    for dir in &args[1..] {
        let p = Package::load(Path::new(dir), true)?;
        let start = memory();
        let check = |vault: &Vault| {
            let cx = Cx::new(vault, &schema);
            for r in p.check_rules() {
                r.check(&cx, &mut Vec::new());
            }
        };
        let mut said = Vec::new();
        if !p.check_rules().is_empty() {
            let (_, first) = timed(|| check(&vault));
            let (_, again) = timed(|| check(&vault));
            let n = vault.notes[0].clone();
            let edited = Note::from_parts(
                n.rel,
                n.has_frontmatter,
                n.meta,
                n.body_line,
                n.body + "\nOne more.",
            );
            vault.sync(vec![edited], &[]);
            let (_, one) = timed(|| check(&vault));
            said.push(format!(
                "checks: first {first:.0?}, again {again:.1?}, after one edit {one:.0?}"
            ));
        }
        for panel in p.panels() {
            let (mut d, open) = timed(|| Driver::open(panel.make, vault.clone(), types().ok()));
            let name = vault.notes[1].stem.clone();
            let (_, draw) = timed(|| d.open_note(&name));
            said.push(format!(
                "{} panel: open {open:.0?}, another note {draw:.0?}",
                panel.role
            ));
        }
        println!(
            "{}: {}; {:.0} MB more",
            p.info().id,
            said.join("; "),
            memory() - start
        );
    }
    Ok(())
}
