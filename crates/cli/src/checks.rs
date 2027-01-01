//! The checker: its rules, what it finds, and the actions that mend it.

use std::process::ExitCode;

use lorewright_core::{Schema, Vault, check};
use serde_json::{Value as Json, json};

use crate::change::change;
use crate::read::note_index;
use crate::{Ctx, Res};

pub fn cmd_rules(cx: &Ctx) -> Res<ExitCode> {
    use lorewright_core::check::{Level, levels, rules, slug};
    let trouble = lorewright_core::check::levels_trouble(&cx.root);
    let set = levels(&cx.root).unwrap_or_default();
    let rows: Vec<_> = rules()
        .iter()
        .map(|r| {
            let id = slug(r.kind());
            let level = set.get(&id).copied().unwrap_or(r.default_level());
            (id, r.kind(), level, set.contains_key(&slug(r.kind())))
        })
        .collect();
    let name = |l: Level| match l {
        Level::Off => "off",
        Level::Warning => "warning",
        Level::Error => "error",
    };
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(id, kind, l, set)| json!({"id": id, "kind": kind, "level": name(*l), "set_by_vault": set}))
            .collect();
        println!("{}", json!({"rules": o, "trouble": trouble}));
    } else {
        trouble.iter().for_each(|t| eprintln!("{t}"));
        for (id, _, l, set) in &rows {
            println!(
                "{:<26} {}{}",
                id,
                name(*l),
                if *set { " (set in rules.toml)" } else { "" }
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What to do about a vault with no `.types/`.
pub const NO_TRAITS: &str = "this vault has no traits yet: `lorewright init` adds a few to start with";

pub fn cmd_check(cx: &Ctx, summary: bool, only: &str) -> Res<ExitCode> {
    let schema = cx.schema.as_ref().ok_or(NO_TRAITS)?;
    let findings = check(&cx.vault, schema);
    for t in lorewright_core::check::levels_trouble(&cx.root) {
        eprintln!("{t}");
    }
    let mut total = 0;
    let mut out = serde_json::Map::new();
    for kind in lorewright_core::check::order() {
        let items: Vec<_> = findings
            .get(kind)
            .into_iter()
            .flatten()
            .filter(|f| f.rel.contains(only))
            .collect();
        total += items.len();
        if items.is_empty() {
            continue;
        }
        if cx.json {
            out.insert(
                kind.to_string(),
                json!(
                    items
                        .iter()
                        .map(|f| {
                            let offered = lorewright_core::action::for_finding(f);
                            json!({
                                "id": f.id(kind),
                                "path": f.rel,
                                "message": f.message,
                                "guess": f.guess,
                                "fixers": offered.iter().map(|a| a.id).collect::<Vec<_>>(),
                                "fixes": offered.iter().map(|a| json!({"id": a.id, "does": a.label})).collect::<Vec<_>>(),
                            })
                        })
                        .collect::<Vec<_>>()
                ),
            );
            continue;
        }
        println!("\n## {kind} ({})", items.len());
        if summary {
            continue;
        }
        for f in items {
            println!("- {}: {}", f.rel, f.message);
        }
    }
    if cx.json {
        println!("{}", json!({"total": total, "findings": out}));
    } else {
        let typed = cx.vault.notes.iter().filter(|n| !n.traits.is_empty()).count();
        println!(
            "\n{} notes, {typed} with components, {total} findings",
            cx.vault.notes.len()
        );
    }
    Ok(if total > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// `check --profile`: where a full check spends its time.
pub fn cmd_check_profile(cx: &Ctx) -> Res<ExitCode> {
    use std::time::Instant;
    let t = Instant::now();
    let vault = Vault::open(&cx.root).map_err(|e| e.to_string())?;
    let load = t.elapsed();
    let t = Instant::now();
    let schema = Schema::load(&cx.root.join(".types"))?;
    let types = t.elapsed();
    let levels = check::levels(&cx.root).unwrap_or_default();
    let t = Instant::now();
    let (_, mut times) = check::run_timed(&check::rules(), &levels, &vault, &schema);
    let total = t.elapsed();
    times.sort_by_key(|t| std::cmp::Reverse(t.took));
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    if cx.json {
        let parts: Vec<Json> = times
            .iter()
            .map(|t| json!({"part": t.part, "ms": ms(t.took), "found": t.found}))
            .collect();
        println!(
            "{}",
            json!({"notes": vault.notes.len(), "load_ms": ms(load), "types_ms": ms(types), "check_ms": ms(total), "parts": parts})
        );
    } else {
        println!("{} notes", vault.notes.len());
        println!("{:>9.1} ms  read the vault", ms(load));
        println!("{:>9.1} ms  read .types", ms(types));
        println!("{:>9.1} ms  check, of which:", ms(total));
        for t in &times {
            println!("{:>12.1} ms  {} ({} found)", ms(t.took), t.part, t.found);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Mend what the checker found: those with these ids, or all that can be mended without a choice.
pub fn cmd_fix(cx: &Ctx, ids: &[String], all: bool) -> Res<ExitCode> {
    let schema = cx.schema.as_ref().ok_or(NO_TRAITS)?;
    let findings = check(&cx.vault, schema);
    use lorewright_core::action::{self, Pick};
    let mut picked: Vec<Pick> = Vec::new();
    for (kind, items) in &findings {
        for f in items {
            let id = f.id(kind);
            let want = ids.iter().find_map(|w| {
                let (i, fixer) = w
                    .split_once('=')
                    .map_or((w.as_str(), None), |(a, b)| (a, Some(b)));
                (i == id).then_some(fixer)
            });
            let pick = match want {
                Some(Some(name)) => Pick::named(f, name),
                Some(None) => match action::for_finding(f).first() {
                    Some(first) => Pick::named(f, first.id),
                    None => Err("nothing here can fix it: mend it by hand".into()),
                },
                None => match action::sure(f).filter(|_| all) {
                    Some(sure) => Pick::named(f, sure.id),
                    None => continue,
                },
            };
            picked.push(pick.map_err(|e| format!("{id}: {e}"))?);
        }
    }
    if picked.is_empty() {
        return Err(if all {
            "nothing to fix by itself (check --json lists the fixes to pick from)".into()
        } else {
            "no finding with that id (run check --json)".into()
        });
    }
    change(cx, "fix", move |ops| {
        let mut said = Vec::new();
        if all {
            let (done, left) = action::mend(&picked, ops);
            if done.is_empty() {
                return Err(left.join("\n"));
            }
            said.extend(done);
            said.extend(left.into_iter().map(|l| format!("left alone: {l}")));
        } else {
            for p in &picked {
                said.push(p.run(ops)?);
            }
        }
        ops.log.extend(said);
        Ok(())
    })
}

/// The actions on offer, for a note or for the vault.
pub fn cmd_actions(cx: &Ctx, note: Option<&str>) -> Res<ExitCode> {
    let i = match note {
        Some(n) => Some(note_index(&cx.vault, n)?),
        None => None,
    };
    let acx = lorewright_core::ActionCx::new(&cx.vault, cx.schema.as_ref(), i, "");
    let list = lorewright_core::action::offered(&acx);
    if cx.json {
        let v: Vec<Json> = list
            .iter()
            .map(|a| json!({"id": a.id, "label": a.label, "about": a.about}))
            .collect();
        println!("{}", Json::Array(v));
    } else if list.is_empty() {
        println!("no actions{}", if i.is_some() { " for this note" } else { "" });
    } else {
        let w = list.iter().map(|a| a.id.len()).max().unwrap_or(0);
        for a in &list {
            println!("{:w$}  {}: {}", a.id, a.label, a.about);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Run one action, on a note and a piece of its text where it wants them.
pub fn cmd_act(cx: &Ctx, id: &str, note: Option<&str>, select: Option<&str>) -> Res<ExitCode> {
    let action =
        lorewright_core::action::get(id).ok_or(format!("no action called '{id}' (lorewright actions)"))?;
    let i = match note {
        Some(n) => Some(note_index(&cx.vault, n)?),
        None => None,
    };
    let selection = match select {
        Some(text) => {
            let n = i.ok_or("--select needs --note")?;
            let body = &cx.vault.notes[n].body;
            let at = body
                .find(text)
                .ok_or(format!("'{text}' isn't in the note's text"))?;
            Some(at..at + text.len())
        }
        None => None,
    };
    let (vault, schema) = (&cx.vault, cx.schema.as_ref());
    change(cx, &format!("act {id}"), move |ops| {
        let mut acx = lorewright_core::ActionCx::new(vault, schema, i, action.id);
        acx.selection = selection;
        let said = lorewright_core::action::run(&action, &acx, ops)?;
        ops.log.push(said);
        Ok(())
    })
}
