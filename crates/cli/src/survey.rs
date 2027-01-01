//! What the vault has as a whole: links to nothing, notes nothing links to, mentions, counts.

use std::collections::BTreeMap;
use std::process::ExitCode;

use lorewright_core::Vault;
use lorewright_core::misspelt::misspelt_mentions;
use lorewright_core::note::{Note, links};
use lorewright_core::search::{AllNames, Mention, all_unlinked_mentions, unlinked_mentions_in};
use lorewright_core::vault::Target;
use serde_json::{Value as Json, json};

use crate::change::change;
use crate::checks::NO_TRAITS;
use crate::find::print_names;
use crate::read::{field_text, find};
use crate::{Ctx, Res};

pub fn cmd_missing(cx: &Ctx, limit: usize, names: bool) -> Res<ExitCode> {
    let mut counts: BTreeMap<String, (String, usize, Vec<String>)> = BTreeMap::new();
    for (i, n) in cx.vault.notes.iter().enumerate() {
        let fm: String = n
            .meta
            .iter()
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut seen = Vec::new();
        let fields = links(&fm).into_iter();
        let fields = fields.filter(|t| cx.vault.resolve_from(i, t).is_none());
        for t in cx.vault.unwritten(n).into_iter().chain(fields) {
            if seen.contains(&t.to_lowercase()) {
                continue;
            }
            seen.push(t.to_lowercase());
            let e = counts
                .entry(t.to_lowercase())
                .or_insert_with(|| (t.clone(), 0, vec![]));
            e.1 += 1;
            if e.2.len() < 5 {
                e.2.push(n.stem.clone());
            }
        }
    }
    let mut v: Vec<_> = counts.into_values().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let total = v.len();
    if names {
        print_names(cx, v.iter().map(|(t, ..)| t.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
    v.truncate(limit);
    if cx.json {
        let o: Vec<Json> = v
            .iter()
            .map(|(t, c, from)| json!({"name": t, "links": c, "from": from}))
            .collect();
        println!("{}", json!({"total": total, "missing": o}));
    } else {
        for (t, c, from) in &v {
            println!("{c:>3}  {t}  <- {}", from.join(", "));
        }
        if !cx.quiet {
            println!("{total} unwritten link targets");
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_orphans(cx: &Ctx, only: &str, names: bool, limit: usize) -> Res<ExitCode> {
    let linked = cx.vault.linked_to();
    let v: Vec<&Note> = (cx.vault.notes.iter().zip(linked))
        .filter(|(n, linked)| !linked && n.rel.contains(only))
        .map(|(n, _)| n)
        .collect();
    if names {
        print_names(cx, v.iter().map(|n| n.stem.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
    let shown = v.iter().take(limit);
    if cx.json {
        let o: Vec<Json> = shown.map(|n| json!({"name": n.stem, "path": n.rel})).collect();
        println!("{}", Json::Array(o));
    } else {
        for n in shown {
            println!("{}", n.rel);
        }
        if !cx.quiet {
            println!("{} orphan{}", v.len(), if v.len() == 1 { "" } else { "s" });
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Which mentions `mentions` lists.
#[derive(Clone, Copy)]
pub struct Find {
    /// The first in each note only.
    pub first: bool,
    /// Those with a mistake in the name too.
    pub misspelt: bool,
}

/// The unlinked mentions of note `i`, and whether each has a mistake in the name.
fn mentions_of(vault: &Vault, i: usize, which: Find, limit: usize) -> Vec<(Mention, bool)> {
    let names = AllNames::of(vault);
    let most = if which.first || which.misspelt {
        usize::MAX
    } else {
        limit
    };
    let mut all: Vec<(Mention, bool)> = Vec::new();
    let right = unlinked_mentions_in(vault, &names, i, most);
    all.extend(right.into_iter().map(|m| (m, false)));
    if which.misspelt {
        let wrong = misspelt_mentions(vault, &names, i);
        all.extend(wrong.into_iter().map(|m| (m, true)));
        // One a line, the right name before the wrong one.
        all.sort_by_key(|(m, wrong)| (m.hit.note, m.hit.line, *wrong));
        all.dedup_by_key(|(m, _)| (m.hit.note, m.hit.line));
    }
    if which.first {
        all = first_in_each(vault, all, i);
    }
    all.truncate(limit);
    all
}

/// The first mention of note `i` in each note that doesn't link it anywhere yet.
fn first_in_each(vault: &Vault, all: Vec<(Mention, bool)>, i: usize) -> Vec<(Mention, bool)> {
    // Linking by habit is for names, so "map" or "nature" in lower case is left alone.
    let all: Vec<_> = all
        .into_iter()
        .filter(|(m, _)| m.said.chars().next().is_some_and(char::is_uppercase))
        .collect();
    let mut done = std::collections::BTreeSet::new();
    all.into_iter()
        .filter(|(m, _)| {
            let n = &vault.notes[m.hit.note];
            let links_it = std::iter::once(n.body.as_str())
                .chain(n.meta.iter().map(|(_, val)| val.as_str()))
                .flat_map(lorewright_core::note::links)
                .any(|t| vault.resolve(&t) == Some(Target::Note(i)));
            !links_it && done.insert(m.hit.note)
        })
        .collect()
}

pub fn cmd_mentions_all(cx: &Ctx, first: bool, limit: usize, only_names: bool) -> Res<ExitCode> {
    let v = &cx.vault;
    let every = all_unlinked_mentions(v);
    let mut rows: Vec<(usize, usize, usize)> = (every.into_iter().enumerate())
        .filter_map(|(i, all)| {
            let mut all: Vec<_> = all.into_iter().map(|m| (m, false)).collect();
            if first {
                all = first_in_each(v, all, i);
            }
            let found: Vec<_> = all
                .into_iter()
                .map(|(m, _)| m)
                .filter(|m| m.said.chars().next().is_some_and(char::is_uppercase))
                .collect();
            let notes: std::collections::BTreeSet<usize> = found.iter().map(|m| m.hit.note).collect();
            (!found.is_empty()).then_some((i, found.len(), notes.len()))
        })
        .collect();
    rows.sort_by_key(|&(i, n, _)| (std::cmp::Reverse(n), v.notes[i].stem.to_lowercase()));
    if only_names {
        print_names(cx, rows.iter().map(|r| v.notes[r.0].stem.as_str()), limit);
        return Ok(ExitCode::SUCCESS);
    }
    let total = rows.len();
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .take(limit)
            .map(|&(i, n, k)| json!({"name": v.notes[i].stem, "path": v.notes[i].rel, "mentions": n, "notes": k}))
            .collect();
        println!("{}", json!({"total": total, "named": o}));
        return Ok(ExitCode::SUCCESS);
    }
    for &(i, n, k) in rows.iter().take(limit) {
        println!(
            "{n:>4}  {}  (in {k} note{})",
            v.notes[i].stem,
            if k == 1 { "" } else { "s" }
        );
    }
    if !cx.quiet {
        println!(
            "{total} notes named without a link{}; `lorewright mentions <note>` lists where",
            if total > limit {
                format!(" ({} more: --limit)", total - limit)
            } else {
                String::new()
            }
        );
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_mentions_names(cx: &Ctx, name: &str, which: Find, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = mentions_of(&cx.vault, i, which, usize::MAX);
    let notes = found
        .iter()
        .map(|(m, _)| cx.vault.notes[m.hit.note].stem.as_str());
    print_names(cx, notes, limit);
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_mentions(cx: &Ctx, name: &str, link: bool, which: Find, limit: usize) -> Res<ExitCode> {
    let note = find(cx, name)?;
    let i = cx.vault.index_of(&note.rel).ok_or("note not found")?;
    let found = mentions_of(&cx.vault, i, which, limit);
    if link {
        let target = note.stem.clone();
        return change(cx, &format!("link mentions of {target}"), |ops| {
            for (m, _) in &found {
                let rel = cx.vault.notes[m.hit.note].rel.clone();
                ops.link_mention(&rel, m.hit.line, &m.said, &target)?;
            }
            Ok(())
        });
    }
    if cx.json {
        let o: Vec<Json> = found
            .iter()
            .map(|(m, wrong)| {
                let n = &cx.vault.notes[m.hit.note];
                let mut o = json!({"name": n.stem, "path": n.rel, "line": m.hit.line, "said": m.said, "text": m.hit.text});
                if which.misspelt {
                    o["misspelt"] = json!(wrong);
                }
                o
            })
            .collect();
        println!("{}", Json::Array(o));
    } else {
        for (m, wrong) in &found {
            let n = &cx.vault.notes[m.hit.note];
            let spelt = if *wrong {
                format!("  [{}]", m.said)
            } else {
                String::new()
            };
            println!("{}:{}  {}{spelt}", n.stem, m.hit.line, m.hit.text);
        }
        if !cx.quiet {
            let wrong = found.iter().filter(|(_, wrong)| *wrong).count();
            let wrong = if which.misspelt {
                format!(", {wrong} misspelt")
            } else {
                String::new()
            };
            println!("{} unlinked mentions{wrong}", found.len());
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_stats(cx: &Ctx) -> Res<ExitCode> {
    let mut traits: BTreeMap<String, usize> = BTreeMap::new();
    let mut status: BTreeMap<String, usize> = BTreeMap::new();
    let mut folders: BTreeMap<String, usize> = BTreeMap::new();
    for n in &cx.vault.notes {
        for c in &n.traits {
            *traits.entry(c.clone()).or_default() += 1;
        }
        if n.traits.is_empty() {
            *traits.entry("(none)".into()).or_default() += 1;
        }
        let s = n.field("status").map(field_text).unwrap_or_default();
        *status
            .entry(if s.is_empty() { "(none)".into() } else { s })
            .or_default() += 1;
        let top = n.rel.split('/').take(2).collect::<Vec<_>>();
        let folder = if top.len() > 1 {
            top[0].to_string()
        } else {
            "(root)".into()
        };
        *folders.entry(folder).or_default() += 1;
    }
    let errors = cx
        .schema
        .as_ref()
        .map(|s| lorewright_core::check::error_count(&lorewright_core::check::check_errors(&cx.vault, s)));
    if cx.json {
        println!(
            "{}",
            json!({"notes": cx.vault.notes.len(), "traits": traits, "status": status, "folders": folders, "errors": errors})
        );
    } else {
        match errors {
            Some(errors) => println!("{} notes, {errors} checker errors", cx.vault.notes.len()),
            None => println!("{} notes, not checked: {NO_TRAITS}", cx.vault.notes.len()),
        }
        let line = |m: &BTreeMap<String, usize>| {
            let mut v: Vec<_> = m.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            v.iter()
                .map(|(k, c)| format!("{k} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        println!("traits: {}", line(&traits));
        println!("status: {}", line(&status));
        println!("folders: {}", line(&folders));
    }
    Ok(ExitCode::SUCCESS)
}
