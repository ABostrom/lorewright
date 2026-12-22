//! Every 2.0 panel, built in and from its package, side by side: opened on a vault, taken from note to
//! note, clicked, with rows of their lists chosen, and looked at more closely where they have a canvas,
//! they must show the same. The jobs that only read are run, each way; the vault is left as it is.
//!
//!     cargo run --release -p lorewright-registry --example compare-panels -- <vault> <packages> [<note>...]
//!
//! It opens notes from all over the vault, and the notes named.

use std::collections::BTreeSet;
use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_panel::{Camera, Driver, Event, Node, PanelSpec, Request, Saved, Shape};
use lorewright_plugin::Settings;
use lorewright_plugin::contract::Seat;
use lorewright_plugin::{Disk, JobCx, Plugin};
use lorewright_plugin_host::Package;
use lorewright_sync_api::{LOOK, Look, STATE, State};

/// How many notes each is taken through, and how many of the keys on show are clicked at each.
const NOTES: usize = 25;
const CLICKS: usize = 12;
/// The jobs that change nothing; the others are answered with a no.
const READS: &[&str] = &["versions", "deleted", "since", "compare"];

/// What can be clicked, by key, and the tabs and choices that can be picked, by key and value.
fn clickable(node: &Node, out: &mut Vec<(String, Option<String>)>) {
    let clicks = ["button", "toggle"].contains(&node.kind.as_str()) || node.props.flag("clicks");
    let picks = ["tabs", "choice"].contains(&node.kind.as_str());
    if !node.key.is_empty() && !node.props.flag("disabled") {
        if clicks {
            out.push((node.key.clone(), None));
        }
        for value in node.children.iter().filter_map(|c| c.props.text("value")) {
            if picks {
                out.push((node.key.clone(), Some(value.into())));
            }
        }
    }
    node.children.iter().for_each(|c| clickable(c, out));
}

fn act(d: &mut Driver, key: &str, value: Option<&String>) {
    match value {
        Some(v) => d.set(key, v.as_str()),
        None => d.click(key),
    }
}

/// Run the jobs asked for, and theirs, with what they gave.
fn work(d: &mut Driver, plugin: &'static dyn Plugin, vault: &Vault) -> Vec<Request> {
    let mut all = Vec::new();
    loop {
        let asked = d.asked();
        if asked.is_empty() {
            return all;
        }
        for r in &asked {
            let Request::Start { key, job, json, .. } = r else {
                continue;
            };
            let found = plugin.jobs().into_iter().find(|j| j.name == job);
            let cx = JobCx {
                vault,
                schema: None,
                job,
                writer: &Disk,
                picked: &[],
                tell: &|_, _| true,
            };
            let result = match found.filter(|j| READS.contains(&j.name)) {
                Some(job) => job.call(&cx, json),
                None => Err("not here".into()),
            };
            let key = key.clone();
            d.send(Event::Done { key, result });
        }
        all.extend(asked);
    }
}

/// The lists whose rows can be chosen.
fn choosable(d: &Driver) -> Vec<String> {
    let lists = d
        .tree()
        .walk()
        .filter(|n| ["list", "table"].contains(&n.kind.as_str()));
    let chooses = lists.filter(|n| n.props.text("select").is_some_and(|s| s != "none"));
    chooses.map(|n| n.key.clone()).collect()
}

/// The panel's canvases, and the middle of what each shows at first.
fn canvases(d: &Driver) -> Vec<(String, f64, f64)> {
    let all = d.tree().walk().filter(|n| n.kind == "canvas");
    all.map(|n| {
        let middle = |a, b| (n.props.number(a).unwrap_or(0.) + n.props.number(b).unwrap_or(1.)) / 2.;
        (n.key.clone(), middle("x0", "x1"), middle("y0", "y1"))
    })
    .collect()
}

/// What is on show, every row of the lists, every shape, and what was asked for.
fn seen(d: &mut Driver, plugin: &'static dyn Plugin, vault: &Vault) -> String {
    let asked = work(d, plugin, vault);
    // The sandbox's sines differ from the computer's in the last digit, which nobody sees; a
    // zero with a minus is the same place as one without, so adding 0 drops the minus.
    let round = |s: &Shape| {
        let mut s = s.clone();
        for p in &mut s.points {
            (p.x, p.y) = ((p.x * 1000.).round() + 0., (p.y * 1000.).round() + 0.);
        }
        s
    };
    let shapes: Vec<Shape> = (canvases(d).iter())
        .flat_map(|(key, ..)| d.shapes(key))
        .map(round)
        .collect();
    let rows: Vec<Vec<String>> = choosable(d).iter().map(|l| d.row_keys(l)).collect();
    format!(
        "{:#?}\n{:#?}\n{rows:#?}\n{shapes:#?}\n{asked:#?}",
        d.tree(),
        d.words()
    )
}

/// Zoom each canvas to its middle, as the user would, and closer every time.
fn look_closer(d: &mut Driver, zoom: f64) {
    for (canvas, x, y) in canvases(d) {
        d.send(Event::Camera {
            canvas,
            camera: Camera {
                x,
                y,
                zoom_x: zoom,
                zoom_y: zoom,
            },
            width: 1000.,
            height: 600.,
        });
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, packages) = (Path::new(&args[0]), Path::new(&args[1]));
    let vault = Vault::open(root).map_err(|e| e.to_string())?;
    let types = || Schema::load(&root.join(".types")).ok();
    // What the app tells the panels of git, and everything the jobs may ask.
    let mut settings = Settings::default();
    settings.plugins.insert("history".into(), true);
    let installed = lorewright_registry::all().installed(&settings, None);
    let _pinned = lorewright_core::snapshot::pin(installed.into_snapshot().settled());
    let state = State {
        status: LOOK.ask(&Seat::new(&vault, None), &Look::default()).ok(),
        ..State::default()
    };
    let state = serde_json::to_string(&state).map_err(|e| e.to_string())?;
    let mut bad = 0;
    for native in lorewright_registry::built_in() {
        let panels = native.panels();
        let dir = packages.join(native.info().id);
        if panels.is_empty() || !dir.is_dir() {
            continue;
        }
        let package = Package::load(&dir, true)?;
        for (one, two) in panels.iter().zip(package.panels()) {
            let open = |s: &PanelSpec, saved: Saved| Driver::reopen(s.make, saved, vault.clone(), types());
            // Both start from what one keeps, which holds the seed of a panel that rolls dice.
            let kept = open(one, Saved::default()).panel().save();
            let (mut a, mut b) = (open(one, kept.clone()), open(&two, kept));
            a.share(STATE, Some(state.clone()));
            b.share(STATE, Some(state.clone()));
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
                    let (x, y) = (seen(&mut a, native, &vault), seen(&mut b, package, &vault));
                    if x != y {
                        let line = x.lines().zip(y.lines()).find(|(x, y)| x != y);
                        wrong.insert(format!("{what}: {line:?}"));
                    }
                    if left == 0 {
                        break;
                    }
                    let turn = (CLICKS - left) * 7;
                    left -= 1;
                    what = note.stem.clone();
                    let mut keys = Vec::new();
                    clickable(a.tree(), &mut keys);
                    if !keys.is_empty() {
                        let (key, value) = &keys[turn % keys.len()];
                        if b.find(key).is_none() {
                            break;
                        }
                        act(&mut a, key, value.as_ref());
                        act(&mut b, key, value.as_ref());
                        what += &format!(": clicked {key} {}", value.as_deref().unwrap_or_default());
                    }
                    for list in choosable(&a) {
                        let rows = a.row_keys(&list);
                        if rows.is_empty() || b.row_keys(&list) != rows {
                            continue;
                        }
                        let row = rows[turn % rows.len()].as_str();
                        a.choose(&list, &[row]);
                        b.choose(&list, &[row]);
                        what += &format!(", chose {row}");
                        if a.find(row).is_some_and(|r| r.props.flag("clicks")) {
                            a.click(row);
                            b.click(row);
                            what += " and clicked it";
                        }
                    }
                    let zoom = 0.02 * 3f64.powi((CLICKS - left) as i32 % 9);
                    look_closer(&mut a, zoom);
                    look_closer(&mut b, zoom);
                    what += &format!(", at {zoom} pixels a unit");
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
