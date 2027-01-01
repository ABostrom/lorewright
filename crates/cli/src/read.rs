//! Commands that read one note, or a few by name: `get`, `outline`, `context`.

use std::process::ExitCode;

use lorewright_core::Vault;
use lorewright_core::fm::list_items;
use lorewright_core::mdlink::md_links;
use lorewright_core::note::{Note, links, wikilinks};
use lorewright_core::vault::Target;
use serde_json::{Value as Json, json};

use crate::find::{self, print_names};
use crate::part::{self, Part};
use crate::{Ctx, Res};

/// A note's index in the vault, found the way every command finds one.
pub fn note_index(vault: &Vault, name: &str) -> Res<usize> {
    let t = links(name)
        .first()
        .cloned()
        .unwrap_or_else(|| name.trim().to_string());
    if let Some(i) = vault.index_of(&t) {
        return Ok(i);
    }
    match vault.resolve(&t) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(format!("no note called '{t}'")),
    }
}

pub fn find<'c>(cx: &'c Ctx, name: &str) -> Res<&'c Note> {
    let i = lorewright_plugin::find_note(&cx.vault, name)?;
    let n = &cx.vault.notes[i];
    // A bare name that two notes have picks the first: say which that was, and what else there is.
    if !name.contains(['/', '\\']) && !cx.quiet {
        let same = |o: &&Note| o.stem.eq_ignore_ascii_case(&n.stem) && o.rel != n.rel;
        let others: Vec<&str> = cx
            .vault
            .notes
            .iter()
            .filter(same)
            .map(|o| o.rel.as_str())
            .collect();
        if !others.is_empty() {
            eprintln!(
                "note: this is {}; the same name is also at {}",
                n.rel,
                others.join(", ")
            );
        }
    }
    Ok(n)
}

pub fn field_json(raw: &str) -> Json {
    let inside = lorewright_core::fm::nested(raw);
    if !inside.is_empty() {
        let fields = inside.iter().map(|(k, v)| (k.clone(), field_json(v)));
        return Json::Object(fields.collect());
    }
    let raw = raw.trim();
    if raw.starts_with(['|', '>']) && raw.contains('\n') {
        json!(list_items(raw).concat())
    } else if raw.starts_with('[') || lorewright_core::fm::is_list(raw) {
        json!(list_items(raw))
    } else {
        json!(lorewright_core::note::scalar(raw))
    }
}

pub fn field_text(raw: &str) -> String {
    find::text(&field_json(raw))
}

/// Which part of the body `get` shows.
pub struct Shown<'a> {
    pub section: Option<&'a str>,
    pub body: bool,
    pub brief: bool,
    pub limit: Option<usize>,
    pub from: Option<usize>,
}

/// What a note's fields hold, bare: the names of the notes they link to, and any other value as it is.
pub fn cmd_get_names(cx: &Ctx, names: &[String], fields: &[String]) -> Res<ExitCode> {
    let mut all = Vec::new();
    for name in names {
        let n = find(cx, name)?;
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        all.extend(find::names_in(cx, i, fields));
    }
    print_names(cx, all.iter().map(String::as_str), usize::MAX);
    Ok(ExitCode::SUCCESS)
}

/// Where fields lead, link after link: `province` to the region, and on to the region's own province.
pub fn cmd_get_follow(
    cx: &Ctx,
    names: &[String],
    fields: &[String],
    levels: usize,
    only_names: bool,
) -> Res<ExitCode> {
    let mut all = Vec::new();
    for name in names {
        let n = find(cx, name)?;
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        all.push((n, find::follow(cx, i, fields, levels)));
    }
    if only_names {
        let found = all.iter().flat_map(|(_, found)| found);
        print_names(cx, found.map(|r| r.name.as_str()), usize::MAX);
    } else if cx.json {
        let one = |(n, found): &(&Note, Vec<find::Reached>)| {
            let found: Vec<Json> = (found.iter())
                .map(|r| json!({"name": r.name, "field": r.field, "from": r.from, "level": r.level}))
                .collect();
            json!({"name": n.stem, "path": n.rel, "follow": found})
        };
        let mut all: Vec<Json> = all.iter().map(one).collect();
        println!(
            "{}",
            if all.len() > 1 {
                Json::Array(all)
            } else {
                all.remove(0)
            }
        );
    } else {
        for (n, found) in &all {
            println!("{} ({})", n.stem, n.rel);
            for r in found {
                let from = if r.level == 1 {
                    String::new()
                } else {
                    format!(" (from {})", r.from)
                };
                println!("{} {}: {}{from}", r.level, r.field, r.name);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_get(cx: &Ctx, names: &[String], fields: &[String], show: &Shown) -> Res<ExitCode> {
    let answer = |name: &String| get(cx, name, fields, show);
    let all: Vec<GetAnswer> = names.iter().map(answer).collect::<Res<_>>()?;
    let list = names.len() > 1;
    if cx.json {
        let mut all: Vec<Json> = all.into_iter().map(|a| a.json).collect();
        println!("{}", if list { Json::Array(all) } else { all.remove(0) });
    } else {
        for a in all {
            print!("{}", a.text);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What `get` says of one note, both ways of saying it.
struct GetAnswer {
    json: Json,
    text: String,
}

fn get(cx: &Ctx, name: &str, fields: &[String], show: &Shown) -> Res<GetAnswer> {
    use std::fmt::Write;
    let n = find(cx, name)?;
    let part = match show.section {
        Some(s) => Some(Part::section(&n.body, s).ok_or_else(|| format!("{}: no section '{s}'", n.stem))?),
        None if show.body || show.brief || show.limit.is_some() || show.from.is_some() => {
            Some(Part::whole(&n.body))
        }
        None => None,
    };
    let (part, below) = match part.map(|p| p.brief(&n.body)) {
        Some((opening, below)) if show.brief => (Some(opening), below),
        _ => (part, Vec::new()),
    };
    let part = match (part, show.from) {
        (Some(p), Some(from)) => Some(p.starting(from)?),
        (p, _) => p,
    };
    let (part, rest) = match (part, show.limit) {
        (Some(p), Some(limit)) => {
            let (some, rest) = p.at_most(&n.body, limit);
            (Some(some), rest)
        }
        (p, _) => (p, None),
    };
    let text = part.map(|p| p.text(&n.body));
    let fs = if text.is_some() && !show.body && fields.is_empty() {
        vec![]
    } else {
        let i = cx.vault.index_of(&n.rel).ok_or("note not found")?;
        find::fields(cx, i, fields)
    };
    let json = {
        let mut o = json!({"name": n.stem, "path": n.rel, "traits": n.traits});
        let mut m = serde_json::Map::new();
        for (k, v) in &fs {
            m.insert(k.clone(), v.clone());
        }
        o["fields"] = Json::Object(m);
        if let Some(t) = &text {
            o["text"] = json!(t);
        }
        if let Some(r) = &rest {
            o["more"] = json!({"from": r.from, "chars": r.chars});
        }
        if show.brief {
            o["headings"] = headings_json(&below);
        }
        o
    };
    let mut out = String::new();
    // Writing to a string can't fail.
    let _ = (|| -> std::fmt::Result {
        if text.is_none() || show.body || !fields.is_empty() {
            writeln!(out, "{} ({})", n.stem, n.rel)?;
            for (k, v) in &fs {
                writeln!(out, "{k}: {}", find::text(v))?;
            }
        }
        if let Some(t) = text {
            writeln!(out, "{}", if show.brief { t.trim_end() } else { &t })?;
        }
        if let Some(r) = rest {
            writeln!(out, "... {} more: --from {}", part::characters(r.chars), r.from)?;
        }
        if !below.is_empty() {
            write!(out, "\nBelow it:\n{}", part::listed(&below))?;
        }
        Ok(())
    })();
    Ok(GetAnswer { json, text: out })
}

fn headings_json(headings: &[part::Heading]) -> Json {
    let one = |h: &part::Heading| json!({"level": h.0, "heading": h.1, "line": h.2, "lines": h.3.lines, "chars": h.3.chars});
    headings.iter().map(one).collect()
}

pub fn cmd_outline(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let o = part::outline(&n.body);
    let all = part::Size {
        lines: n.body.lines().count(),
        chars: n.body.chars().count(),
    };
    if cx.json {
        println!(
            "{}",
            json!({"name": n.stem, "path": n.rel, "lines": all.lines, "chars": all.chars, "headings": headings_json(&o)})
        );
    } else {
        println!("{} ({all})", n.rel);
        print!("{}", part::listed(&o));
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_context(cx: &Ctx, name: &str) -> Res<ExitCode> {
    let n = find(cx, name)?;
    let i = cx.vault.index_of(&n.rel).ok_or("note vanished")?;
    let mut out_links: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let named = wikilinks(&n.body)
        .into_iter()
        .map(|t| (cx.vault.resolve_from(i, &t), t));
    let md = md_links(&n.body).into_iter();
    let md = md.map(|l| (cx.vault.led_to(i, &l).map(Target::Note), l.name));
    let there: Vec<_> = named.chain(md.filter(|(to, _)| to.is_some())).collect();
    let not = cx.vault.unwritten(n).into_iter().map(|t| (None, t));
    for (to, t) in there.into_iter().filter(|(to, _)| to.is_some()).chain(not) {
        // A path-style link (`[[Races/Korrin/Lowkin/Lowkin]]`) is listed by the note's name.
        let (t, list) = match to {
            Some(Target::Note(j)) => (cx.vault.notes[j].stem.clone(), &mut out_links),
            Some(_) => (t, &mut out_links),
            None => (t, &mut missing),
        };
        if !list.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            list.push(t);
        }
    }
    let back: Vec<String> = cx
        .vault
        .backlinks(i)
        .iter()
        .map(|&j| cx.vault.notes[j].stem.clone())
        .collect();
    let heads: Vec<String> = lorewright_core::ops::headings(&n.body)
        .into_iter()
        .map(|h| format!("{} {}", "#".repeat(h.0), h.1))
        .collect();
    let fields: Vec<(String, String)> = n
        .meta
        .iter()
        .filter(|(_, v)| !field_text(v).is_empty())
        .cloned()
        .collect();
    if cx.json {
        let mut m = serde_json::Map::new();
        for (k, v) in &fields {
            m.insert(k.clone(), field_json(v));
        }
        println!(
            "{}",
            json!({"name": n.stem, "path": n.rel, "traits": n.traits, "fields": m, "headings": heads,
                   "links_out": out_links, "unwritten": missing, "linked_from": back})
        );
    } else {
        println!("{} ({}) [{}]", n.stem, n.rel, n.traits.join(", "));
        for (k, v) in &fields {
            println!("{k}: {}", field_text(v));
        }
        println!("headings: {}", heads.join(" | "));
        println!("links out: {}", out_links.join(", "));
        if !missing.is_empty() {
            println!("unwritten: {}", missing.join(", "));
        }
        println!("linked from ({}): {}", back.len(), back.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}
