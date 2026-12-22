//! The lineage plugin: families worked out from `parents`, `children` and `spouse` / `partners`.
//! [`kin`] is the maths, with no UI; `panel` is the Family panel, as plain data, and `view`,
//! behind the `ui` feature, the gpui one it takes over from. The family links come from the plugin
//! that provides `lorewright.ties` ([`ties`]): the Ties plugin, which also has the CLI's `kin`,
//! `relation`, `path`, `ties`, `sides` and `tensions` commands, unless the vault chose another.
//! Other plugins ask this one who is whose kin by the contract `lorewright.families`
//! (`lorewright-lineage-api`).

use lorewright_lineage_api as api;
use lorewright_plugin::contract::{Contract, Seat, Use};
use lorewright_plugin::{BuildStep, Command, CommandCx, Effect, Info, Kind, Plugin};

pub mod kin;
mod panel;
mod ties;
mod tree;
#[cfg(feature = "ui")]
pub mod view;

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
            experimental: false,
        }
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "family",
            about: "<note> [--steps N]: a family chart as a ```mermaid block (Obsidian draws it)",
            help: concat!(
                "Arguments:\n",
                "  <note>      the person the chart is centred on\n",
                "Options:\n",
                "  --steps N   how many links out from them to draw (default 3)\n",
                "Prints a ```mermaid block to paste into a note; Obsidian and Lorewright draw it.\n",
                "Examples:\n",
                "  lorewright family \"Aldric Vey\"\n",
                "  lorewright family \"Aldric Vey\" --steps 2"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &cmd_family,
        }]
    }

    fn contracts(&self) -> Vec<Contract> {
        let about = "A note's kin by blood and marriage, in words";
        vec![Contract::new(api::NAME, api::VERSION, about).answer(&api::KIN, kin::told)]
    }

    fn uses(&self) -> Vec<Use> {
        let mut uses = ties::uses();
        uses.push(lorewright_knowledge_api::SECRET_LINKS.used("Kin known only from a secret, marked so"));
        uses
    }

    fn build_steps(&self) -> Vec<BuildStep> {
        vec![BuildStep {
            name: "kin-pairs",
            parts: &[],
            about: "write the other side of one-way kin links (spouse, parents and children, friends)",
            run: &kin_pairs,
        }]
    }

    fn actions(&self) -> Vec<lorewright_plugin::Action> {
        vec![lorewright_plugin::Action {
            id: "link-kin-both-ways",
            label: "Link kin both ways".into(),
            about: "write this note's one-way spouse, parent, child and friend links back on the other notes",
            when: &lorewright_core::action::on_a_note,
            run: &link_kin_action,
        }]
    }
}

/// The seat of whoever may read everything: the vault's keeper.
pub(crate) fn full(vault: &lorewright_core::Vault) -> Seat<'_> {
    Seat::new(vault, None)
}

fn cmd_family(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let usage = "usage: lorewright family <note> [--steps N]";
    let mut steps = 3;
    let mut name = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--steps" {
            steps = it.next().and_then(|n| n.parse().ok()).ok_or(usage)?;
        } else if name.is_none() {
            name = Some(a);
        } else {
            return Err(usage.into());
        }
    }
    let name = name.ok_or(usage)?;
    let v = cx.vault;
    let i = match v.resolve(name.trim_start_matches("[[").trim_end_matches("]]")) {
        Some(lorewright_core::vault::Target::Note(i)) => i,
        _ => return Err(format!("no note called '{name}'")),
    };
    let chart = kin::mermaid(&kin::family(&full(v)), v, i, steps);
    Ok(if cx.json {
        serde_json::json!({ "mermaid": chart }).to_string()
    } else {
        format!("```mermaid\n{chart}```")
    })
}

/// Kin go both ways: where one note names a spouse, parent, child or friend who doesn't name it
/// back, add it to the other note. Only where that can't overwrite something: a list gains an
/// item, an empty field is filled, a field already holding someone else is left for the checker.
fn kin_pairs(
    _: &lorewright_plugin::BuildCx,
    ops: &mut lorewright_core::ops::Ops,
) -> Result<Vec<String>, String> {
    if ops.schema().is_none() {
        return Ok(vec!["kin-pairs: no .types/ folder, skipped".into()]);
    }
    let n = write_kin_back(ops, None)?;
    Ok(vec![if n == 0 {
        "kin-pairs: every kin link goes both ways".into()
    } else {
        format!(
            "kin-pairs: {n} link{} written back",
            if n == 1 { "" } else { "s" }
        )
    }])
}

/// The `link-kin-both-ways` action: [`write_kin_back`] for the open note's own kin links.
fn link_kin_action(
    cx: &lorewright_core::ActionCx,
    ops: &mut lorewright_core::ops::Ops,
) -> Result<String, String> {
    let i = cx.note.ok_or("open a character first")?;
    let n = write_kin_back(ops, Some(&cx.vault.notes[i].rel))?;
    Ok(match n {
        0 => "Every kin link here already goes both ways.".into(),
        1 => "Wrote 1 kin link back.".into(),
        n => format!("Wrote {n} kin links back."),
    })
}

/// Write back the missing side of one-way kin links: every pair, or (with `only`) the pairs one
/// note is part of. Returns how many links it wrote.
fn write_kin_back(ops: &mut lorewright_core::ops::Ops, only: Option<&str>) -> Result<usize, String> {
    use lorewright_ties_graph::graph::{CHILDREN, PARENTS, PARTNERS};
    let Some(schema) = ops.schema() else {
        return Ok(0);
    };
    let kin =
        |f: &str| PARENTS.contains(&f) || CHILDREN.contains(&f) || PARTNERS.contains(&f) || f == "friends";
    let vault = ops.vault();
    // Both notes of a one-way pair can name it: write each link once.
    let mut todo = std::collections::BTreeMap::new();
    for l in schema.one_sided(vault) {
        let (n, other) = (&vault.notes[l.note], &vault.notes[l.to]);
        if !kin(&l.back) || only.is_some_and(|rel| n.rel != rel && other.rel != rel) {
            continue;
        }
        // A list gains the link; a single-value field (spouse) takes it only when it's empty.
        let list = schema
            .field(&other.components, &l.back)
            .is_some_and(|f| f.kind.starts_with("list"));
        let empty = other
            .field(&l.back)
            .is_none_or(|v| matches!(v.trim(), "" | "''" | "[]"));
        if list || empty {
            todo.insert((other.rel.clone(), l.back, format!("[[{}]]", n.stem)), list);
        }
    }
    for ((rel, field, value), add) in &todo {
        let v = std::slice::from_ref(value);
        if *add {
            ops.add(rel, field, v)?;
        } else {
            ops.set(rel, field, v)?;
        }
    }
    Ok(todo.len())
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Lineage {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "FamilyTree",
            label: "Family",
            tooltip: "The current character's family tree",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: &[],
            takes: None,
            make: view::make,
        }]
    }
}

#[cfg(test)]
mod tests {
    use lorewright_core::{Schema, Vault, ops::Ops};

    #[test]
    fn kin_pairs_writes_the_other_side_once() {
        let root = std::env::temp_dir().join(format!("lw-kin-pairs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".types")).unwrap();
        std::fs::write(
            root.join(".types/character.toml"),
            "name = \"character\"\n[fields]\nspouse = { type = \"link\", to = [\"character\"] }\n\
             parents = { type = \"list<link>\", to = [\"character\"] }\n\
             children = { type = \"list<link>\", to = [\"character\"] }\n\
             [relations]\nspouse = { inverse = \"character.spouse\" }\n\
             parents = { inverse = \"character.children\" }\n",
        )
        .unwrap();
        let note = |name: &str, fm: &str| {
            std::fs::write(
                root.join(format!("{name}.md")),
                format!("---\ncomponents: [character]\n{fm}\n---\n"),
            )
            .unwrap()
        };
        note("Aldo", "spouse: \"[[Bea]]\"");
        note("Bea", "spouse: ''");
        note("Cy", "parents:\n  - \"[[Aldo]]\"\n  - \"[[Bea]]\"");
        // Dee already has a spouse: Eli's claim on her is left for the checker.
        note("Dee", "spouse: \"[[Fay]]\"");
        note("Eli", "spouse: \"[[Dee]]\"");
        note("Fay", "spouse: \"[[Dee]]\"");
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::load(&root.join(".types")).unwrap();
        let mut ops = Ops::new(&vault, Some(&schema), "test");
        let cx = lorewright_plugin::BuildCx {
            step: "kin-pairs",
            steps: &[],
            notes: &[],
            dry_run: true,
        };
        let lines = super::kin_pairs(&cx, &mut ops).unwrap();
        assert_eq!(lines, ["kin-pairs: 3 links written back"]);
        let plan = ops.plan();
        let text = |rel: &str| {
            plan.edits
                .iter()
                .find(|e| e.rel == rel)
                .map(|e| e.after.clone().unwrap_or_default())
                .unwrap_or_default()
        };
        assert!(text("Bea.md").contains("spouse: \"[[Aldo]]\""));
        assert!(text("Aldo.md").contains("[[Cy]]"));
        assert!(text("Bea.md").contains("[[Cy]]"));
        assert!(!plan.edits.iter().any(|e| e.rel == "Dee.md"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
