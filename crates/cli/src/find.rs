//! `lorewright query`: notes by what their fields say, and what can be asked of the ones found (some
//! of their fields, an order, a tally). And the bare lists of names that `--names` answers with.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

use lorewright_core::note::{Note, links, scalar};
use lorewright_core::query::{self, PSEUDO, values};
use lorewright_core::vault::Target;
use serde_json::{Value as Json, json};

use crate::read::field_json;
use crate::{Ctx, Res};

/// What to print of the notes a query finds.
#[derive(Default)]
pub struct Ask {
    pub select: Vec<String>,
    pub count: bool,
    pub count_by: Option<String>,
    pub sort: Option<String>,
    pub names: bool,
    /// 0: all.
    pub limit: usize,
}

/// `--limit` where it isn't given: `default`, or all of them for `--names`, whose answer is read as
/// the whole list. 0 is all of them everywhere.
pub fn limit(given: Option<usize>, default: usize, names: bool) -> usize {
    match given {
        Some(0) => usize::MAX,
        Some(n) => n,
        None if names => usize::MAX,
        None => default,
    }
}

/// Print each name once, one a line or as a JSON list.
pub fn print_names<'n>(cx: &Ctx, names: impl IntoIterator<Item = &'n str>, limit: usize) {
    let mut seen = std::collections::HashSet::new();
    let names = names.into_iter().filter(|n| seen.insert(*n));
    let all: Vec<&str> = names.collect();
    let shown = &all[..all.len().min(limit)];
    if shown.len() < all.len() && !cx.quiet {
        eprintln!("{} of {}: --limit 0 for all", shown.len(), all.len());
    }
    if cx.json {
        println!("{}", json!(shown));
    } else {
        for n in shown {
            println!("{n}");
        }
    }
}

/// Say on the error output what in a query nothing here answers to.
pub fn say_doubts(doubts: &[String]) {
    for d in doubts {
        eprintln!("note: {d}");
    }
}

/// One thing to print or sort by: a field, a pseudo-field, or a field of the note a field links to
/// (`owner.city`).
struct Column<'k> {
    key: &'k str,
    /// How many notes link to each, for `links_in`.
    links_in: Vec<usize>,
}

impl<'k> Column<'k> {
    fn of(cx: &Ctx, key: &'k str) -> Self {
        let counted = key == "links_in" || key.ends_with(".links_in");
        Column {
            key,
            links_in: match counted {
                true => query::links_in(&cx.vault),
                false => Vec::new(),
            },
        }
    }

    fn value(&self, cx: &Ctx, i: usize) -> Json {
        let n = &cx.vault.notes[i];
        if let Some((outer, name)) = self.key.split_once('.')
            && let inside = lorewright_core::fm::nested(n.field(outer).unwrap_or(""))
            && let Some((_, v)) = inside.iter().find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            return field_json(v);
        }
        if n.field(self.key).is_none()
            && let Some((through, rest)) = self.key.split_once('.')
        {
            let rest = Column {
                key: rest,
                links_in: self.links_in.clone(),
            };
            let all = cx.vault.linked(i, through).into_iter();
            let all: Vec<Json> = all.flat_map(|j| rest.items(cx, j)).collect();
            return Json::Array(all);
        }
        match self.key {
            "links_in" if !self.links_in.is_empty() => json!(self.links_in[i]),
            key => select_json(n, key),
        }
    }

    /// The value, as a list of the things in it: none when it is empty.
    fn items(&self, cx: &Ctx, i: usize) -> Vec<Json> {
        match self.value(cx, i) {
            Json::Array(a) => a,
            Json::String(s) if s.is_empty() => Vec::new(),
            v => vec![v],
        }
    }

    /// Whether any note could have a value for it.
    fn is_known(&self, notes: &[&Note]) -> bool {
        let first = self.key.split('.').next().unwrap_or(self.key);
        PSEUDO.contains(&first) || notes.is_empty() || notes.iter().any(|n| n.field(first).is_some())
    }
}

/// A `--select` column: a field, or one of the query's pseudo-fields (`name`, `path`, `traits`,
/// `tags`, `links`), which aren't frontmatter keys.
fn select_json(n: &Note, k: &str) -> Json {
    match k {
        "name" | "path" => json!(values(n, k).into_iter().next().unwrap_or_default()),
        "traits" | "components" | "tags" | "tag" | "links" => json!(values(n, k)),
        "links_to" if n.field(k).is_none() => json!(values(n, k)),
        _ => field_json(n.field(k).unwrap_or("")),
    }
}

/// The fields of one note that `get` prints: all, or the ones asked for, `owner.city` among them.
/// One that no note has is said on the error output, since its blank would read as an empty field.
pub fn fields(cx: &Ctx, i: usize, only: &[String]) -> Vec<(String, Json)> {
    let n = &cx.vault.notes[i];
    if only.is_empty() {
        return n.meta.iter().map(|(k, v)| (k.clone(), field_json(v))).collect();
    }
    let one = |k: &String| {
        let v = match n.field(k) {
            Some(raw) => field_json(raw),
            None => Column::of(cx, k).value(cx, i),
        };
        if text(&v).is_empty() {
            let asked = query::Expr::Has {
                field: k.rsplit('.').next().unwrap_or(k).to_lowercase(),
                trait_: k.rsplit_once('.').map(|(t, _)| t.to_lowercase()),
            };
            say_doubts(&query::plan(asked, &cx.vault, cx.schema.as_ref()).doubts);
            // A field the schema gives a note is there to be blank; so is one written in it.
        }
        (
            k.clone(),
            match v {
                Json::Array(a) if a.is_empty() && n.field(k).is_none() => json!(""),
                v => v,
            },
        )
    };
    only.iter().map(one).collect()
}

/// What those fields hold, a link as the name of its note.
pub fn names_in(cx: &Ctx, i: usize, only: &[String]) -> Vec<String> {
    let flat = |(_, v): (String, Json)| match v {
        Json::Array(a) => a,
        v => vec![v],
    };
    let all = fields(cx, i, only).into_iter().flat_map(flat);
    all.map(|v| plain(cx, &v)).filter(|v| !v.is_empty()).collect()
}

/// A note reached by following fields: `get --follow`.
pub struct Reached {
    /// The note, or a name nobody has written yet.
    pub name: String,
    pub field: String,
    /// The note whose field it is in.
    pub from: String,
    /// How many links away it is, from 1.
    pub level: usize,
}

/// The notes those fields link to, the ones their own fields link to, and so on for `levels` (0: to
/// the end), nearest first. Each is there once, and never the note itself.
pub fn follow(cx: &Ctx, start: usize, only: &[String], levels: usize) -> Vec<Reached> {
    let notes = &cx.vault.notes;
    let mut seen = HashSet::from([start]);
    let mut unwritten = HashSet::new();
    let mut out = Vec::new();
    let mut now = vec![start];
    let mut level = 0;
    while !now.is_empty() && (levels == 0 || level < levels) {
        level += 1;
        let mut next = Vec::new();
        for i in now {
            for (field, v) in fields(cx, i, only) {
                for target in links(&text(&v)) {
                    let name = match cx.vault.resolve(&target) {
                        Some(Target::Note(j)) if seen.insert(j) => {
                            next.push(j);
                            notes[j].stem.clone()
                        }
                        None if unwritten.insert(target.to_lowercase()) => target,
                        _ => continue,
                    };
                    out.push(Reached {
                        name,
                        field: field.clone(),
                        from: notes[i].stem.clone(),
                        level,
                    });
                }
            }
        }
        now = next;
    }
    out
}

/// A value as words, a list's items parted by `; `.
pub fn text(v: &Json) -> String {
    match v {
        Json::Object(o) => {
            let one = |(k, v): (&String, &Json)| format!("{k}: {}", text(v));
            o.iter().map(one).collect::<Vec<_>>().join("; ")
        }
        Json::Array(a) => a.iter().map(text).collect::<Vec<_>>().join("; "),
        Json::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// A value as `--count-by` lists it: a link as the name of its note.
fn plain(cx: &Ctx, v: &Json) -> String {
    let s = text(v);
    let s = scalar(&s);
    match links(s).first() {
        Some(t) => match cx.vault.resolve(t) {
            Some(Target::Note(i)) => cx.vault.notes[i].stem.clone(),
            _ => t.clone(),
        },
        None => s.to_string(),
    }
}

pub fn cmd_query(cx: &Ctx, expr: &str, ask: &Ask) -> Res<ExitCode> {
    let notes = &cx.vault.notes;
    let mut hits: Vec<usize> = if expr.trim().is_empty() {
        (0..notes.len()).collect()
    } else {
        let plan = query::plan(query::parse(expr)?, &cx.vault, cx.schema.as_ref());
        say_doubts(&plan.doubts);
        let hit = |i: &usize| query::matches(&plan.expr, &notes[*i], cx.schema.as_ref());
        (0..notes.len()).filter(hit).collect()
    };
    let columns: Vec<Column> = ask.select.iter().map(|k| Column::of(cx, k)).collect();
    let found: Vec<&Note> = hits.iter().map(|&i| &notes[i]).collect();
    for c in &columns {
        if !c.is_known(&found) {
            eprintln!(
                "note: none of the {} match(es) has a field '{}'",
                found.len(),
                c.key
            );
        }
    }
    if let Some(key) = &ask.count_by {
        return count_by(cx, &hits, key, ask);
    }
    if ask.count {
        let total = hits.len();
        let json = || json!({"count": total}).to_string();
        println!("{}", if cx.json { json() } else { total.to_string() });
        return Ok(ExitCode::SUCCESS);
    }
    hits.sort_by_cached_key(|&i| (notes[i].stem.to_lowercase(), &notes[i].rel));
    if let Some(key) = &ask.sort {
        sort(cx, &mut hits, key, &found);
    }
    let total = hits.len();
    let names = || hits.iter().map(|&i| notes[i].stem.as_str());
    if ask.names {
        print_names(cx, names(), limit(Some(ask.limit), 0, true));
        return Ok(ExitCode::SUCCESS);
    }
    let shown = &hits[..total.min(limit(Some(ask.limit), 0, false))];
    if cx.json {
        let row = |&i: &usize| {
            let mut o = json!({"name": notes[i].stem, "path": notes[i].rel});
            for c in &columns {
                o[c.key] = c.value(cx, i);
            }
            o
        };
        println!("{}", Json::Array(shown.iter().map(row).collect()));
        return Ok(ExitCode::SUCCESS);
    }
    for &i in shown {
        let cells = columns.iter().map(|c| text(&c.value(cx, i)));
        let row: Vec<String> = std::iter::once(notes[i].stem.clone()).chain(cells).collect();
        println!("{}", row.join("\t"));
    }
    if !cx.quiet && total > shown.len() {
        println!("... {} more", total - shown.len());
    }
    Ok(ExitCode::SUCCESS)
}

/// How many of the notes have each value of a field, the commonest first. A note with several values
/// counts for each.
fn count_by(cx: &Ctx, hits: &[usize], key: &str, ask: &Ask) -> Res<ExitCode> {
    let column = Column::of(cx, key);
    let found: Vec<&Note> = hits.iter().map(|&i| &cx.vault.notes[i]).collect();
    if !column.is_known(&found) {
        eprintln!("note: none of the {} match(es) has a field '{key}'", found.len());
    }
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut none = 0;
    for &i in hits {
        let mut had: Vec<String> = column.items(cx, i).iter().map(|v| plain(cx, v)).collect();
        had.sort();
        had.dedup();
        none += usize::from(had.is_empty());
        for v in had {
            *counts.entry(v).or_default() += 1;
        }
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| {
        (b.1.cmp(&a.1))
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            .then_with(|| a.0.cmp(&b.0))
    });
    let shown = &rows[..rows.len().min(limit(Some(ask.limit), 0, false))];
    if cx.json {
        let rows: Vec<Json> = shown
            .iter()
            .map(|(v, n)| json!({"value": v, "count": n}))
            .collect();
        println!("{}", json!({"by": key, "values": rows, "none": none}));
        return Ok(ExitCode::SUCCESS);
    }
    for (v, n) in shown {
        println!("{n}\t{v}");
    }
    if !cx.quiet {
        if rows.len() > shown.len() {
            println!("... {} more", rows.len() - shown.len());
        }
        if none > 0 {
            println!("{none}\t(no {key})");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What one note is sorted by: numbers before words, and enums in their schema's order.
#[derive(PartialEq)]
enum Rank {
    Number(f64),
    Word(String),
}

/// Sort by a field: `size`, or `-size` for the largest first. Notes without it come last either way.
fn sort(cx: &Ctx, hits: &mut Vec<usize>, key: &str, found: &[&Note]) {
    let (key, down) = match key.strip_prefix('-') {
        Some(k) => (k, true),
        None => (key, false),
    };
    let column = Column::of(cx, key);
    if !column.is_known(found) {
        eprintln!("note: none of the {} match(es) has a field '{key}'", found.len());
    }
    let rank = |i: usize| -> Option<Rank> {
        let word = plain(cx, column.items(cx, i).first()?);
        let field = (cx.schema.as_ref()).and_then(|s| s.field(&cx.vault.notes[i].traits, key));
        let listed = field.and_then(|f| f.values.iter().position(|v| v.eq_ignore_ascii_case(&word)));
        Some(match listed.map(|at| at as f64).or_else(|| word.parse().ok()) {
            Some(n) => Rank::Number(n),
            None => Rank::Word(word.to_lowercase()),
        })
    };
    let mut ranked: Vec<(Option<Rank>, usize)> = hits.iter().map(|&i| (rank(i), i)).collect();
    ranked.sort_by(|(a, _), (b, _)| {
        let order = match (a, b) {
            (Some(Rank::Number(a)), Some(Rank::Number(b))) => a.total_cmp(b),
            (Some(Rank::Word(a)), Some(Rank::Word(b))) => a.cmp(b),
            (Some(Rank::Number(_)), Some(Rank::Word(_))) => Ordering::Less,
            (Some(Rank::Word(_)), Some(Rank::Number(_))) => Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            (None, Some(_)) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        };
        if down { order.reverse() } else { order }
    });
    *hits = ranked.into_iter().map(|(_, i)| i).collect();
}

/// What someone who types a command that isn't there most likely wants.
pub fn meant(name: &str, commands: &[&str]) -> Option<String> {
    let known = match name {
        "search" | "grep" | "rg" => "find <words>",
        "show" | "read" | "cat" | "open" | "view" | "note" => "get <note>",
        "backlinks" | "ref" | "references" | "referrers" | "linked" => "refs <note>",
        "links" | "neighbours" | "neighbors" | "related" | "graph" => "around <note>",
        "list" | "ls" | "filter" | "where" | "select" | "notes" => "query <query>",
        "tags" | "tag" => "query --count-by tags",
        "count" | "tally" | "group" => "query <query> --count, or --count-by <field>",
        "unwritten" | "broken" => "missing",
        "unlinked" => "mentions <note>",
        "lint" | "validate" => "check",
        "edit" | "update" => "set, or write for the text",
        "delete" | "rm" => return None,
        "info" | "summary" => "context <note>, or stats for the vault",
        "schema" | "types" => "stats, or the .types/ folder",
        _ => return lorewright_core::vault::closest(name, commands.iter().copied()),
    };
    Some(known.to_string())
}
