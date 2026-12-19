//! The lineage plugin: families worked out from `parents`, `children` and `spouse` / `partners`.
//! [`kin`] is the maths, with no UI. The CLI gets `kin <note>` and `relation <a> <b>`; the app gets
//! a Family tree panel ([`view`], behind the `ui` feature).

use lorewright_core::vault::{Target, Vault};
use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};
use serde_json::json;

pub mod kin;
#[cfg(feature = "ui")]
pub mod view;

use kin::Family;

pub struct Lineage;

/// The plugin, for the app's and the CLI's lists.
pub static LINEAGE: Lineage = Lineage;

impl Plugin for Lineage {
    fn info(&self) -> Info {
        Info {
            id: "lineage",
            name: "Lineage",
            about: "Family trees and kinship, worked out from parents, children and partners",
            kind: Kind::View,
            on_by_default: true,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command {
                name: "kin",
                about: "<note>: parents, partners, children, and the kin worked out from them",
                run: cmd_kin,
            },
            Command {
                name: "relation",
                about: "<a> <b>: what b is to a, and the chain of family that links them",
                run: cmd_relation,
            },
        ]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Lineage {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "FamilyTree",
            label: "Family",
            tooltip: "The current character's family tree",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}

fn note(v: &Vault, name: &str) -> Result<usize, String> {
    match v.resolve(name) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(format!("no note called '{name}'")),
    }
}

fn names(v: &Vault, list: impl IntoIterator<Item = usize>) -> Vec<String> {
    let mut out: Vec<String> = list.into_iter().map(|i| v.notes[i].stem.clone()).collect();
    out.sort_by_key(|s| s.to_lowercase());
    out
}

fn cmd_kin(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let [name] = args else {
        return Err("usage: lorewright kin <note>".into());
    };
    let v = cx.vault;
    let i = note(v, name)?;
    let f = Family::of(v);
    let (full, half) = f.siblings(i);
    // (label, people, worked out rather than written in a note)
    let rows: Vec<(&str, Vec<String>, bool)> = vec![
        ("parents", names(v, f.parents(i).iter().copied()), false),
        ("partners", names(v, f.partners(i).iter().copied()), false),
        ("children", names(v, f.children(i).iter().copied()), false),
        ("siblings", names(v, full), true),
        ("half-siblings", names(v, half), true),
        ("grandparents", names(v, f.generation(i, 2, true)), true),
        ("grandchildren", names(v, f.generation(i, 2, false)), true),
    ];
    if cx.json {
        let mut o = serde_json::Map::new();
        o.insert("note".into(), json!(v.notes[i].stem));
        for (label, people, worked) in &rows {
            if !people.is_empty() {
                o.insert(label.to_string(), json!({"people": people, "worked_out": worked}));
            }
        }
        return Ok(serde_json::Value::Object(o).to_string());
    }
    let mut out = String::new();
    for (label, people, worked) in rows.iter().filter(|r| !r.1.is_empty()) {
        let mark = if *worked { " (worked out)" } else { "" };
        out.push_str(&format!("{label}{mark}: {}\n", people.join(", ")));
    }
    if out.is_empty() {
        out = format!(
            "{} has no family in the vault (parents, children, spouse, partners)\n",
            v.notes[i].stem
        );
    }
    Ok(out)
}

fn cmd_relation(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let [a, b] = args else {
        return Err("usage: lorewright relation <a> <b>".into());
    };
    let v = cx.vault;
    let (a, b) = (note(v, a)?, note(v, b)?);
    let f = Family::of(v);
    let word = f.relation(v, a, b);
    let path = f.path(a, b).unwrap_or_default();
    let (na, nb) = (&v.notes[a].stem, &v.notes[b].stem);
    if cx.json {
        let steps: Vec<_> = path
            .iter()
            .map(|(s, i)| json!({"step": s.word(), "to": v.notes[*i].stem}))
            .collect();
        return Ok(json!({"a": na, "b": nb, "relation": word, "path": steps}).to_string());
    }
    let mut out = match &word {
        Some(w) => format!("{nb} is {na}'s {w}\n"),
        None if path.is_empty() => format!("{na} and {nb} aren't related in the vault\n"),
        None => format!("{na} and {nb} are linked by family, distantly\n"),
    };
    if !path.is_empty() {
        let mut line = na.clone();
        for (s, i) in &path {
            line.push_str(&format!(" -> {} {}", s.word(), v.notes[*i].stem));
        }
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}
