//! The graph's CLI commands: `refs`, `around`, `chains` and `find`. Short answers, so a reader (or
//! Claude) can follow links through the vault without opening notes one by one. `find` is the way
//! in for words nothing links to: each line that holds them, with its note and heading.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::Vault;
use lorewright_core::query;
use lorewright_core::rank;
use lorewright_plugin::{Command, CommandCx};
use serde_json::{Value as Json, json};

use crate::walk::{self, Hop, Reach, Walk};
use crate::{BODY, Links, first_trait};

type Res = Result<String, String>;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("refs", "<note> [--depth n] [--where q | --view v] [--limit n]: who links to it, by field, with the sentence for each mention; --depth 2+ follows who links to those", &run_refs).help(concat!(
                "Arguments:\n",
                "  <note>        the note being referred to\n",
                "Options:\n",
                "  --depth n     1 (default): who links to it; 2 or 3: also who links to those\n",
                "  --where q     list only referrers this query matches (the walk still goes through anything)\n",
                "  --view v      the same, with a saved view\n",
                "  --limit n     at most n referrers (default 200)\n",
                "Field links come grouped by field; each text mention is quoted with its sentence and heading.\n",
                "The quickest way to learn what the vault says about something.\n",
                "Examples:\n",
                "  lorewright refs Greyvale\n",
                "  lorewright refs Greyvale --depth 2 --where character --json"
            )),
        Command::new("around", "<note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n]: every note within n steps, by distance and trait", &run_around).help(concat!(
                "Arguments:\n",
                "  <note>            where to start\n",
                "Options:\n",
                "  --depth n         how many links out, either way (default 1)\n",
                "  --where q         list only notes this query matches\n",
                "  --view v          the same, with a saved view\n",
                "  --fields a,b      walk only these fields (`text` = links in the body)\n",
                "  --no-text         don't walk links in the body\n",
                "  --through-hubs    also walk through hub notes (realm, continent...)\n",
                "  --limit n         at most n notes (default 300)\n",
                "Notes tied by frontmatter fields all the way come first; those reached through some\n",
                "note's text are listed after them as \"through text\" (looser ties).\n",
                "Examples:\n",
                "  lorewright around \"Lord Ashen\" --depth 2 --where character\n",
                "  lorewright around \"Millford\" --fields province,inside --json"
            )),
        Command::new("chains", "<a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short]: the ways a and b are linked, shortest first, quoting text links", &run_chains).help(concat!(
                "Arguments:\n",
                "  <a> <b>           two notes\n",
                "Options:\n",
                "  --max n           how many chains (default 5)\n",
                "  --len n           longest chain, in steps (default 6)\n",
                "  --fields a,b      walk only these fields (`text` = links in the body)\n",
                "  --no-text         don't walk links in the body\n",
                "  --through-hubs    also walk through hub notes (realm, continent...)\n",
                "  --avoid x,y       never pass through these notes\n",
                "  --short           don't quote the sentence behind each text step\n",
                "Shortest chains first, fewest text-only steps leading. `-province->` is a field link out,\n",
                "`<-settlements-` one in, `-text->` a link in the body.\n",
                "Examples:\n",
                "  lorewright chains \"Lord Ashen\" \"Millford\"\n",
                "  lorewright chains \"Lord Ashen\" \"Millford\" --no-text --max 3 --json"
            )),
        Command::new("find", "<words> [--where q | --view v] [--limit n] [--body]: every line holding all the words, best notes first, with its heading; if no line has them all, the notes that come nearest", &run_find).help(concat!(
                "Arguments:\n",
                "  <words>       words to find in a line, case ignored (\"salt road\" in quotes: a whole phrase)\n",
                "Options:\n",
                "  --where q     only in notes this query matches\n",
                "  --view v      the same, with a saved view\n",
                "  --body        only the text, not frontmatter fields\n",
                "  --limit n     at most n lines (default 60)\n",
                "Lines come grouped by note, the best match first, each under the heading it sits beneath; a\n",
                "frontmatter hit shows as its field. Apostrophes don't matter: lions finds Lion's. When no\n",
                "line has all the words, up to ten notes that come nearest follow instead (`close` in the\n",
                "JSON, never in `hits`): there word endings don't matter and small typos are forgiven, so a\n",
                "half-remembered description will do. Use it for prose nothing links to; `refs` and `chains`\n",
                "for how notes are tied.\n",
                "Examples:\n",
                "  lorewright find \"salt road\"\n",
                "  lorewright find toll bridge --where settlement\n",
                "  lorewright find ferry --body --json\n",
                "  lorewright find who betrayed the reeve"
            )),
    ]
}

const VALUED: &[&str] = &["depth", "where", "view", "limit", "fields", "max", "len", "avoid"];
const SWITCHES: &[&str] = &["no-text", "through-hubs", "short", "body"];

/// Split words into plain arguments, `--flag value` options and `--switch`es.
fn parse<'a>(
    args: &'a [String],
    allowed: &[&str],
    usage: &str,
) -> Result<(Vec<&'a str>, BTreeMap<&'a str, &'a str>), String> {
    let mut plain = Vec::new();
    let mut opts = BTreeMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let Some(f) = a.strip_prefix("--") else {
            plain.push(a.as_str());
            continue;
        };
        let (f, v) = match f.split_once('=') {
            Some((f, v)) => (f, Some(v)),
            None => (f, None),
        };
        if !allowed.contains(&f) {
            return Err(format!("unknown option --{f}\n{usage}"));
        }
        if SWITCHES.contains(&f) {
            opts.insert(f, "");
        } else if VALUED.contains(&f) {
            let v = match v {
                Some(v) => v,
                None => it.next().ok_or_else(|| format!("--{f} needs a value\n{usage}"))?,
            };
            opts.insert(f, v);
        }
    }
    Ok((plain, opts))
}

fn number(o: &BTreeMap<&str, &str>, f: &str, default: usize, usage: &str) -> Result<usize, String> {
    o.get(f)
        .map(|v| v.parse().map_err(|_| format!("--{f} takes a number\n{usage}")))
        .unwrap_or(Ok(default))
}

fn note(v: &Vault, name: &str) -> Result<usize, String> {
    walk::find(v, name).ok_or_else(|| format!("no note called '{name}'"))
}

/// `--where` and `--view` as one test on a note; `None` when neither was given.
fn narrowing(cx: &CommandCx, o: &BTreeMap<&str, &str>) -> Result<Option<(String, query::Expr)>, String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(name) = o.get("view") {
        let views = lorewright_core::views::load(cx.root);
        let found = views
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                let names: Vec<&str> = views.iter().map(|x| x.name.as_str()).collect();
                format!("no saved view called '{name}' (have: {})", names.join(", "))
            })?;
        parts.push(format!("({})", found.query));
    }
    if let Some(q) = o.get("where") {
        parts.push(format!("({q})"));
    }
    if parts.is_empty() {
        return Ok(None);
    }
    let text = parts.join(" && ");
    let e = query::parse(&text)?;
    Ok(Some((text, e)))
}

fn walk_of(v: &Vault, o: &BTreeMap<&str, &str>) -> Result<Walk, String> {
    let mut w = Walk::all();
    w.text = !o.contains_key("no-text");
    w.through_hubs = o.contains_key("through-hubs");
    if let Some(f) = o.get("fields") {
        w.fields = Some(
            f.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect(),
        );
    }
    if let Some(a) = o.get("avoid") {
        for name in a.split(',').filter(|x| !x.trim().is_empty()) {
            w.avoid.insert(note(v, name)?);
        }
    }
    Ok(w)
}

fn name(v: &Vault, i: usize) -> &str {
    &v.notes[i].stem
}

fn labelled(v: &Vault, i: usize) -> String {
    format!("{} ({})", name(v, i), first_trait(v, i))
}

fn fields_json(fs: &[String]) -> Json {
    json!(
        fs.iter()
            .map(|f| if f == BODY { "text" } else { f.as_str() })
            .collect::<Vec<_>>()
    )
}

fn run_refs(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright refs <note> [--depth n] [--where q | --view v] [--limit n]";
    let (p, o) = parse(args, &["depth", "where", "view", "limit"], usage)?;
    let [target] = p[..] else { return Err(usage.into()) };
    let v = cx.vault;
    let to = note(v, target)?;
    let depth = number(&o, "depth", 1, usage)?.max(1);
    let limit = number(&o, "limit", 200, usage)?;
    let narrow = narrowing(cx, &o)?;
    let keep = |i: usize| {
        narrow
            .as_ref()
            .is_none_or(|(_, e)| query::matches(e, &v.notes[i], cx.schema))
    };
    let l = Links::of(v);
    let direct: Vec<walk::Ref> = walk::refs(v, &l, to)
        .into_iter()
        .filter(|r| keep(r.from))
        .collect();
    let further: Vec<Reach> = if depth > 1 {
        walk::ref_chains(v, &l, to, depth, &Walk::all())
            .into_iter()
            .filter(|r| r.dist > 1 && keep(r.i))
            .collect()
    } else {
        Vec::new()
    };
    if cx.json {
        let refs: Vec<Json> = direct
            .iter()
            .take(limit)
            .map(|r| {
                json!({"name": name(v, r.from), "trait": first_trait(v, r.from), "fields": r.fields,
                       "quote": r.quote, "dist": 1})
            })
            .chain(further.iter().take(limit).map(|r| {
                let via = Hop::of(&l, r.i, r.via);
                json!({"name": name(v, r.i), "trait": first_trait(v, r.i), "fields": fields_json(&via.fwd),
                       "dist": r.dist, "via": name(v, r.via)})
            }))
            .collect();
        return Ok(
            json!({"note": name(v, to), "narrowed_by": narrow.map(|n| n.0), "refs": refs}).to_string(),
        );
    }
    let mut out = format!(
        "{}: linked from {} note{}",
        labelled(v, to),
        direct.len(),
        plural(direct.len())
    );
    if let Some((q, _)) = &narrow {
        out.push_str(&format!(" matching {q}"));
    }
    out.push('\n');
    // Field links grouped by field; text mentions one a line with their sentence.
    let mut by_field: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut mentions: Vec<&walk::Ref> = Vec::new();
    for r in direct.iter().take(limit) {
        for f in &r.fields {
            by_field.entry(f).or_default().push(labelled(v, r.from));
        }
        if r.quote.is_some() || r.fields.is_empty() {
            mentions.push(r);
        }
    }
    for (f, names) in by_field {
        out.push_str(&format!("{f}: {}\n", names.join(", ")));
    }
    if !mentions.is_empty() {
        out.push_str("in the text:\n");
        for r in mentions {
            match &r.quote {
                Some(q) => out.push_str(&format!("  {}: \"{q}\"\n", labelled(v, r.from))),
                None => out.push_str(&format!("  {}\n", labelled(v, r.from))),
            }
        }
    }
    if direct.len() > limit {
        out.push_str(&format!("… {} more (--limit)\n", direct.len() - limit));
    }
    let mut d = 2;
    while d <= depth {
        let here: Vec<&Reach> = further.iter().filter(|r| r.dist == d).collect();
        if !here.is_empty() {
            out.push_str(&format!("{d} steps back ({}):\n", here.len()));
            for r in here.iter().take(limit) {
                let hop = Hop::of(&l, r.i, r.via);
                out.push_str(&format!(
                    "  {} {} {}\n",
                    labelled(v, r.i),
                    hop.arrow(),
                    name(v, r.via)
                ));
            }
            if here.len() > limit {
                out.push_str(&format!("  … {} more\n", here.len() - limit));
            }
        }
        d += 1;
    }
    Ok(out.trim_end().to_string())
}

fn run_around(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright around <note> [--depth n] [--where q | --view v] [--fields a,b] [--no-text] [--through-hubs] [--limit n]";
    let (p, o) = parse(
        args,
        &[
            "depth",
            "where",
            "view",
            "fields",
            "no-text",
            "through-hubs",
            "limit",
        ],
        usage,
    )?;
    let [centre] = p[..] else { return Err(usage.into()) };
    let v = cx.vault;
    let c = note(v, centre)?;
    let depth = number(&o, "depth", 1, usage)?.max(1);
    let limit = number(&o, "limit", 300, usage)?;
    let narrow = narrowing(cx, &o)?;
    let keep = |i: usize| {
        narrow
            .as_ref()
            .is_none_or(|(_, e)| query::matches(e, &v.notes[i], cx.schema))
    };
    let w = walk_of(v, &o)?;
    let l = Links::of(v);
    let all = walk::around(v, &l, c, depth, &w);
    let hubs: Vec<&str> = all
        .iter()
        .filter(|r| r.stop && r.dist < depth)
        .map(|r| name(v, r.i))
        .collect();
    let shown: Vec<&Reach> = all.iter().filter(|r| keep(r.i)).collect();
    if cx.json {
        let notes: Vec<Json> = shown
            .iter()
            .take(limit)
            .map(|r| {
                let hop = Hop::of(&l, r.via, r.i);
                json!({"name": name(v, r.i), "trait": first_trait(v, r.i), "dist": r.dist, "via": name(v, r.via),
                       "fwd": fields_json(&hop.fwd), "back": fields_json(&hop.back), "hub": r.stop,
                       "by_fields": r.by_fields})
            })
            .collect();
        return Ok(
            json!({"note": name(v, c), "depth": depth, "narrowed_by": narrow.map(|n| n.0),
                         "count": shown.len(), "notes": notes, "not_walked_through": hubs})
            .to_string(),
        );
    }
    let mut out = format!(
        "{}: {} note{} within {depth} step{}",
        labelled(v, c),
        shown.len(),
        plural(shown.len()),
        plural(depth)
    );
    if let Some((q, _)) = &narrow {
        out.push_str(&format!(" matching {q}"));
    }
    out.push('\n');
    let mut left = limit;
    for d in 1..=depth {
        let here: Vec<&&Reach> = shown.iter().filter(|r| r.dist == d).collect();
        if here.is_empty() || left == 0 {
            continue;
        }
        out.push_str(&format!("{d} step{}:\n", plural(d)));
        // Per trait, the notes tied by fields all the way, then those reached through some
        // note's text, which are looser ties.
        let mut by_trait: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
        for r in here.iter().take(left) {
            let hop = Hop::of(&l, r.via, r.i);
            let item = if d == 1 {
                format!("{} {}", hop.arrow(), name(v, r.i))
            } else {
                format!("{} (via {})", name(v, r.i), name(v, r.via))
            };
            let e = by_trait.entry(first_trait(v, r.i)).or_default();
            if d == 1 || r.by_fields {
                e.0.push(item);
            } else {
                e.1.push(item);
            }
        }
        left = left.saturating_sub(here.len());
        for (t, (fields, text)) in by_trait {
            if !fields.is_empty() {
                out.push_str(&format!("  {t}: {}\n", fields.join("; ")));
            }
            if !text.is_empty() {
                out.push_str(&format!("  {t}, through text: {}\n", text.join("; ")));
            }
        }
    }
    if shown.len() > limit {
        out.push_str(&format!("… {} more (--limit)\n", shown.len() - limit));
    }
    if !hubs.is_empty() {
        out.push_str(&format!(
            "not walked through (--through-hubs): {}\n",
            hubs.join(", ")
        ));
    }
    Ok(out.trim_end().to_string())
}

fn run_chains(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright chains <a> <b> [--max n] [--len n] [--fields a,b] [--no-text] [--through-hubs] [--avoid x,y] [--short]";
    let (p, o) = parse(
        args,
        &[
            "max",
            "len",
            "fields",
            "no-text",
            "through-hubs",
            "avoid",
            "short",
        ],
        usage,
    )?;
    let [a, b] = p[..] else { return Err(usage.into()) };
    let v = cx.vault;
    let (a, b) = (note(v, a)?, note(v, b)?);
    let max = number(&o, "max", 5, usage)?.max(1);
    let len = number(&o, "len", 6, usage)?.max(1);
    let w = walk_of(v, &o)?;
    let l = Links::of(v);
    let found = walk::chains(v, &l, a, b, &w, max, len);
    let hop_quote = |h: &Hop| -> Option<(usize, usize, String)> {
        if !h.text_only() {
            return None;
        }
        let (from, to) = if h.fwd.iter().any(|f| f == BODY) {
            (h.from, h.to)
        } else {
            (h.to, h.from)
        };
        walk::quote(v, from, to).map(|q| (from, to, q))
    };
    if cx.json {
        let chains: Vec<Json> = found
            .iter()
            .map(|p| {
                json!(
                    p.windows(2)
                        .map(|s| {
                            let h = Hop::of(&l, s[0], s[1]);
                            json!({"from": name(v, s[0]), "to": name(v, s[1]), "fwd": fields_json(&h.fwd),
                               "back": fields_json(&h.back), "quote": hop_quote(&h).map(|q| q.2)})
                        })
                        .collect::<Vec<_>>()
                )
            })
            .collect();
        return Ok(json!({"from": name(v, a), "to": name(v, b), "chains": chains}).to_string());
    }
    if found.is_empty() {
        return Ok(format!(
            "No chain from {} to {} within {len} steps{}.",
            name(v, a),
            name(v, b),
            if w.through_hubs {
                ""
            } else {
                " (try --through-hubs or --len)"
            }
        ));
    }
    let mut out = format!(
        "{} to {}: {} way{}, shortest {} step{}\n",
        name(v, a),
        name(v, b),
        found.len(),
        plural(found.len()),
        found[0].len() - 1,
        plural(found[0].len() - 1)
    );
    let mut quoted = BTreeSet::new();
    for (k, p) in found.iter().enumerate() {
        let mut line = name(v, p[0]).to_string();
        let mut quotes = Vec::new();
        for s in p.windows(2) {
            let h = Hop::of(&l, s[0], s[1]);
            line.push_str(&format!(" {} {}", h.arrow(), name(v, s[1])));
            if !o.contains_key("short")
                && let Some((from, to, q)) = hop_quote(&h)
                && quoted.insert((from, to))
            {
                quotes.push(format!("     {} on {}: \"{q}\"", name(v, from), name(v, to)));
            }
        }
        out.push_str(&format!("{}. {line}\n", k + 1));
        for q in quotes {
            out.push_str(&q);
            out.push('\n');
        }
    }
    Ok(out.trim_end().to_string())
}

/// Where line `line` (1-based, frontmatter counted) of a note's file sits: the frontmatter field it
/// belongs to, or the heading it sits beneath (empty above the first heading).
enum Place {
    Field(String),
    Heading(String),
}

fn place(text: &str, line: usize) -> Place {
    let mut in_fm = text.starts_with("---");
    let mut field = String::new();
    let mut heading = String::new();
    let mut fence = false;
    for (k, l) in text.lines().enumerate().take(line) {
        if in_fm {
            if k > 0 && l.trim() == "---" {
                in_fm = false;
            } else if !l.starts_with([' ', '-', '\t'])
                && let Some((f, _)) = l.split_once(':')
            {
                field = f.trim().to_string();
            }
            if k + 1 == line {
                return Place::Field(field);
            }
            continue;
        }
        let t = l.trim();
        if t.starts_with("```") {
            fence = !fence;
            continue;
        }
        if !fence && let Some(h) = t.strip_prefix('#').filter(|h| h.starts_with(['#', ' '])) {
            heading = lorewright_core::note::plain_links(h.trim_start_matches('#').trim())
                .replace("**", "")
                .replace("__", "");
        }
    }
    Place::Heading(heading)
}

/// How many near notes `find` offers when no line holds all the words.
const CLOSE: usize = 10;

fn run_find(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright find <words> [--where q | --view v] [--limit n] [--body]";
    let (p, o) = parse(args, &["where", "view", "limit", "body"], usage)?;
    if p.is_empty() {
        return Err(usage.into());
    }
    // The shell has already taken the quotes off: a word with a space in it was a phrase.
    let query: String = p
        .iter()
        .map(|w| {
            if w.contains(char::is_whitespace) {
                format!("\"{w}\"")
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let v = cx.vault;
    let limit = number(&o, "limit", 60, usage)?;
    let body_only = o.contains_key("body");
    let narrow = narrowing(cx, &o)?;
    let keep = |i: usize| {
        narrow
            .as_ref()
            .is_none_or(|(_, e)| query::matches(e, &v.notes[i], cx.schema))
    };
    let mut texts: BTreeMap<usize, String> = BTreeMap::new();
    let mut hits: Vec<(usize, usize, Place, String)> = Vec::new();
    let index = rank::Index::new(v, !body_only);
    let found = rank::find(v, &index, &query, limit.min(CLOSE), &keep);
    for h in found.lines {
        let text =
            (texts.entry(h.note)).or_insert_with(|| v.read_file(&v.notes[h.note].rel).unwrap_or_default());
        let at = place(text, h.line);
        if body_only && matches!(at, Place::Field(_)) {
            continue;
        }
        let raw = text.lines().nth(h.line - 1).unwrap_or("");
        let words = match at {
            Place::Field(_) => h.text.clone(),
            Place::Heading(_) if raw.trim_start().starts_with('#') => "(the heading itself)".to_string(),
            Place::Heading(_) => {
                // The sentence round the first word asked for, when it can be found as written;
                // else the search's own cut of the line.
                let first = lorewright_core::search::terms(&query)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                let low = raw.to_lowercase();
                match low.find(&first).filter(|_| low.len() == raw.len()) {
                    Some(at) => lorewright_core::note::shorten(
                        &lorewright_core::search::readable(&walk::sentence(raw, at)),
                        240,
                    ),
                    None => lorewright_core::search::readable(&h.text),
                }
            }
        };
        hits.push((h.note, h.line, at, words));
    }
    let notes: BTreeSet<usize> = hits.iter().map(|h| h.0).collect();
    // Only when no line has all the words: beside real answers they would be noise.
    let mut close = Vec::new();
    if hits.is_empty() {
        for h in found.close {
            let text = v.read_file(&v.notes[h.note].rel).unwrap_or_default();
            let heading = text.lines().nth(h.line - 1).is_some_and(|l| l.starts_with('#'));
            let words = match heading {
                true => "(the heading itself)".to_string(),
                false => lorewright_core::search::readable(&h.text),
            };
            close.push((h.note, h.line, place(&text, h.line), words));
        }
    }
    if cx.json {
        let listed = |hits: &[(usize, usize, Place, String)]| -> Vec<Json> {
            (hits.iter().take(limit))
                .map(|(i, line, at, words)| {
                    let (field, heading) = match at {
                        Place::Field(f) => (Json::from(f.as_str()), Json::Null),
                        Place::Heading(h) => (Json::Null, Json::from(h.as_str())),
                    };
                    json!({"name": name(v, *i), "trait": first_trait(v, *i), "path": v.notes[*i].rel,
                       "line": line, "field": field, "heading": heading, "text": words})
                })
                .collect()
        };
        return Ok(
            json!({"query": query, "narrowed_by": narrow.map(|n| n.0), "lines": hits.len(),
                         "notes": notes.len(), "hits": listed(&hits), "close": listed(&close)})
            .to_string(),
        );
    }
    let mut out = format!(
        "{query}: {} line{} in {} note{}",
        hits.len(),
        plural(hits.len()),
        notes.len(),
        plural(notes.len())
    );
    if let Some((q, _)) = &narrow {
        out.push_str(&format!(" matching {q}"));
    }
    out.push('\n');
    if !close.is_empty() {
        out.push_str("No line has all of that. The nearest notes, best first:\n");
    }
    let mut last = None;
    for (i, _, at, words) in hits.iter().chain(&close).take(limit) {
        if last != Some(*i) {
            out.push_str(&format!("{}\n", labelled(v, *i)));
            last = Some(*i);
        }
        match at {
            Place::Field(f) => out.push_str(&format!(
                "  field {f}: {}\n",
                words.trim_start_matches(&format!("{f}:")).trim()
            )),
            Place::Heading(h) if h.is_empty() => out.push_str(&format!("  {words}\n")),
            Place::Heading(h) => out.push_str(&format!("  {h}: {words}\n")),
        }
    }
    if hits.len() > limit {
        out.push_str(&format!("… {} more lines (--limit)\n", hits.len() - limit));
    }
    Ok(out.trim_end().to_string())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_names_the_field_or_heading() {
        let text = "---\nprovince: \"[[Vale]]\"\ntags:\n  - salt\n---\nIntro line.\n## The **Road**\nSalt carts pass.\n";
        assert!(matches!(place(text, 2), Place::Field(f) if f == "province"));
        assert!(matches!(place(text, 4), Place::Field(f) if f == "tags"));
        assert!(matches!(place(text, 6), Place::Heading(h) if h.is_empty()));
        assert!(matches!(place(text, 8), Place::Heading(h) if h == "The Road"));
    }

    #[test]
    fn find_ranks_its_lines_and_offers_near_notes_when_there_are_none() {
        let root = std::env::temp_dir().join(format!("lw-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        for (name, text) in [
            (
                "Annals",
                "# Annals\nOn the long road north they passed a ferry and did not stop.\n",
            ),
            ("Ferry", "# Ferry\nThe ferry runs at dawn.\n"),
            (
                "Reeve",
                "---\nsummary: He betrays the town\n---\n## His End\nHanged.\n",
            ),
        ] {
            std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
        }
        let vault = Vault::open(&root).unwrap();
        let run = |json: bool, words: &[&str]| {
            let cx = CommandCx::new(&root, &vault, None, "find").json(json);
            let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
            run_find(&cx, &args).unwrap()
        };
        let read = |words: &[&str]| serde_json::from_str::<Json>(&run(true, words)).unwrap();

        let j = read(&["ferry"]);
        let names: Vec<&str> = (j["hits"].as_array().unwrap().iter())
            .map(|h| h["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Ferry", "Ferry", "Annals"]);
        assert_eq!(j["close"], json!([]));

        // What comes near is never counted among the lines that match.
        let j = read(&["who", "betrayed", "the", "twon"]);
        assert_eq!(
            (&j["lines"], &j["notes"], &j["hits"]),
            (&json!(0), &json!(0), &json!([]))
        );
        assert_eq!(j["close"][0]["name"], "Reeve");
        assert_eq!(j["close"][0]["field"], "summary");
        assert!(run(false, &["who", "betrayed", "the", "twon"]).contains("No line has all of that"));
        // The text alone doesn't say it.
        assert_eq!(read(&["betrayed", "--body"])["close"], json!([]));
        assert_eq!(run(false, &["zeppelin"]), "zeppelin: 0 lines in 0 notes");
        let _ = std::fs::remove_dir_all(&root);
    }
}
