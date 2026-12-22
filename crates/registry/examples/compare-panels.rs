//! Every 2.0 panel, built in and from its package, side by side: opened on a vault, taken from note to
//! note, and clicked, they must show the same.
//!
//!     cargo run --release -p lorewright-registry --example compare-panels -- <vault> <packages> [<note>...]
//!
//! It opens notes from all over the vault, and the notes named.

use std::collections::BTreeSet;
use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_panel::{Driver, Node, PanelSpec};
use lorewright_plugin::Plugin;
use lorewright_plugin_host::Package;

/// How many notes each is taken through, and how many of the keys on show are clicked at each.
const NOTES: usize = 25;
const CLICKS: usize = 12;

fn clickable(node: &Node, out: &mut Vec<String>) {
    let clicks = ["button", "toggle", "tab"].contains(&node.kind.as_str());
    if clicks && !node.key.is_empty() && !node.props.flag("disabled") {
        out.push(node.key.clone());
    }
    node.children.iter().for_each(|c| clickable(c, out));
}

/// What is on show, and what was asked for.
fn seen(d: &mut Driver) -> String {
    let asked = d.asked();
    format!("{:#?}\n{:#?}\n{asked:#?}", d.tree(), d.words())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, packages) = (Path::new(&args[0]), Path::new(&args[1]));
    let vault = Vault::open(root).map_err(|e| e.to_string())?;
    let types = || Schema::load(&root.join(".types")).ok();
    let mut bad = 0;
    for native in lorewright_registry::built_in() {
        let panels = native.panels();
        let dir = packages.join(native.info().id);
        if panels.is_empty() || !dir.is_dir() {
            continue;
        }
        let package = Package::load(&dir, true)?;
        for (one, two) in panels.iter().zip(package.panels()) {
            let open = |s: &PanelSpec| Driver::open(s.make, vault.clone(), types());
            let (mut a, mut b) = (open(one), open(&two));
            let mut steps = 0;
            let mut wrong = BTreeSet::new();
            let step = vault.notes.len().div_ceil(NOTES).max(1);
            let named = vault.notes.iter().filter(|n| args[2..].contains(&n.stem));
            for note in vault.notes.iter().step_by(step).chain(named) {
                a.open_note(&note.stem);
                b.open_note(&note.stem);
                let mut what = format!("{}: opened", note.stem);
                let mut left = CLICKS;
                loop {
                    steps += 1;
                    let (x, y) = (seen(&mut a), seen(&mut b));
                    if x != y {
                        let line = x.lines().zip(y.lines()).find(|(x, y)| x != y);
                        wrong.insert(format!("{what}: {line:?}"));
                    }
                    let mut keys = Vec::new();
                    clickable(a.tree(), &mut keys);
                    if left == 0 || keys.is_empty() {
                        break;
                    }
                    let key = keys[(CLICKS - left) * 7 % keys.len()].clone();
                    left -= 1;
                    if b.find(&key).is_none() {
                        break;
                    }
                    a.click(&key);
                    b.click(&key);
                    what = format!("{}: clicked {key}", note.stem);
                }
            }
            println!("{}: {} of {steps} steps the same", one.role, steps - wrong.len());
            wrong.iter().take(5).for_each(|w| println!("    {w}"));
            bad += wrong.len();
        }
    }
    if bad > 0 {
        Err(format!("{bad} differ"))
    } else {
        Ok(())
    }
}
