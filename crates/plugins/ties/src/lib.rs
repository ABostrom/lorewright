//! Tracing ties between notes, for people and for agents reasoning about the world: who is whose
//! kin, how two notes are connected, who stands on which side, and where ties pull against each
//! other. The maths (read-only, frontmatter links both ways) is `lorewright-ties-graph`'s, which the
//! Lineage plugin builds its Family panel on too; the plugin adds the CLI's
//! `kin`, `relation`, `path`, `ties`, `sides` and `tensions` commands.

use std::collections::BTreeMap;

use lorewright_core::Vault;
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};
use serde_json::{Value as Json, json};

use lorewright_ties_api::{self as api, KIN, MEMBERS, TENSIONS};
use lorewright_ties_graph::graph::{self, Graph};

pub struct Ties;

/// The plugin, for the app's and the CLI's lists.
pub static TIES: Ties = Ties;

type Res = Result<String, String>;

impl Plugin for Ties {
    fn info(&self) -> Info {
        Info::new(
            "ties",
            "Ties",
            "Trace ties between notes: kin, relations, chains of links, sides and tensions",
            Kind::Tool,
        )
    }

    fn contracts(&self) -> Vec<Contract> {
        let about = "Who is whose parent, child or partner, who stands with whom, and which ties pull";
        vec![
            Contract::new(api::NAME, api::VERSION, about)
                .answer(&KIN, |seat, _| Ok(kin(seat.vault)))
                .answer(&MEMBERS, |seat, of| members(seat.vault, &of.note))
                .answer(&TENSIONS, |seat, _| Ok(tensions(seat.vault))),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new("kin", "<note> [--up n] [--down n]: parents, children and partners as a tree; siblings worked out", &run_kin).help(concat!(
                    "Arguments:\n",
                    "  <note>      a person\n",
                    "Options:\n",
                    "  --up n      generations of ancestors to show (default 2)\n",
                    "  --down n    generations of descendants to show (default 2)\n",
                    "Kin is read from parents/father/mother, children and spouse/partners, both ways.\n",
                    "Examples:\n",
                    "  lorewright kin \"Aldric Vey\"\n",
                    "  lorewright kin \"Aldric Vey\" --up 4 --down 0 --json"
                )),
            Command::new("relation", "<a> <b>: what a is to b (\"first cousin once removed\") and the chain of links", &run_relation).help(concat!(
                    "Arguments:\n",
                    "  <a> <b>     two people\n",
                    "Prints what a is to b in words and the chain of kin links behind it.\n",
                    "Examples:\n",
                    "  lorewright relation \"Aldric Vey\" \"Mira Vey\"\n",
                    "  lorewright relation \"Aldric Vey\" \"Mira Vey\" --json"
                )),
            Command::new("path", "<a> <b> [--via f,g]: the shortest chain of field links either way, and any shorter one through text", &run_path).help(concat!(
                    "Arguments:\n",
                    "  <a> <b>     any two notes\n",
                    "Options:\n",
                    "  --via f,g   follow only these fields (and then hubs such as realms and continents are allowed)\n",
                    "Follows links in fields, not in the text, and skips realm/continent/era fields and notes linked\n",
                    "from very many others. If a way through any of those is shorter, it is given too, as the\n",
                    "shortest of all (with --json, on the error output). `chains` lists several ways.\n",
                    "Examples:\n",
                    "  lorewright path \"Lord Ashen\" \"Millford\"\n",
                    "  lorewright path \"Mira Vey\" \"House Vey\" --via affiliation,house"
                )),
            Command::new("ties", "<note>: every link out, every link in (by field), and worked-out kin", &run_ties).help(concat!(
                    "Arguments:\n",
                    "  <note>      any note\n",
                    "Every link out and in, grouped by field, plus kin worked out from parents/children/spouse.\n",
                    "The first thing to run on an unfamiliar note.\n",
                    "Examples:\n",
                    "  lorewright ties \"Millford\"\n",
                    "  lorewright ties \"Millford\" --json"
                )),
            Command::new("sides", "<faction> [<faction>]: who stands with it; with two, who stands with both and kin across", &run_sides).help(concat!(
                    "Arguments:\n",
                    "  <faction>             who stands with it (affiliation, house, parent factions)\n",
                    "  <faction> <faction>   who stands with both, and kin across the two\n",
                    "Examples:\n",
                    "  lorewright sides \"House Vey\"\n",
                    "  lorewright sides \"House Vey\" \"House Orrin\" --json"
                )),
            Command::new("tensions", "partners, kin and friends on rival sides, with the rivalry", &run_tensions).help(concat!(
                    "No arguments. Partners, kin and friends on rival sides (rival_factions), with the rivalry.\n",
                    "Example:\n",
                    "  lorewright tensions --json"
                )),
        ]
    }
}

/// The `kin` of [`api`].
fn kin(v: &Vault) -> api::Kin {
    let g = Graph::build(v);
    let rel = |i: usize| v.notes[i].rel.clone();
    let mut out = api::Kin::default();
    for i in 0..v.notes.len() {
        out.parents.extend(g.parents(i).into_iter().map(|p| api::Parent {
            parent: rel(p),
            child: rel(i),
        }));
        let partners = g.partners(i).into_iter().filter(|&j| i < j);
        out.partners
            .extend(partners.map(|j| api::Partners { a: rel(i), b: rel(j) }));
    }
    out
}

/// The `members` of [`api`].
fn members(v: &Vault, of: &str) -> Result<Vec<String>, String> {
    let i = v.index_of(of).ok_or_else(|| format!("there is no note '{of}'"))?;
    let all = Graph::build(v).members(i);
    Ok(all.into_iter().map(|i| v.notes[i].rel.clone()).collect())
}

/// The `tensions` of [`api`].
fn tensions(v: &Vault) -> Vec<api::Tension> {
    let rel = |i: usize| v.notes[i].rel.clone();
    let torn = Graph::build(v).torn().into_iter();
    torn.map(|t| api::Tension {
        a: rel(t.a),
        b: rel(t.b),
        tie: t.tie.into(),
        why: t.why,
    })
    .collect()
}

/// Split a command's words into its plain arguments and its `--flag value` options.
fn parse<'a>(
    args: &'a [String],
    flags: &[&str],
    usage: &str,
) -> Result<(Vec<&'a str>, BTreeMap<String, &'a str>), String> {
    let mut plain = Vec::new();
    let mut opts = BTreeMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            plain.extend(it.by_ref().map(String::as_str));
            break;
        }
        if let Some(f) = a.strip_prefix("--") {
            let (f, v) = match f.split_once('=') {
                Some((f, v)) => (f, Some(v)),
                None => (f, None),
            };
            if !flags.contains(&f) {
                return Err(format!("unknown option --{f}\n{usage}"));
            }
            let v = match v {
                Some(v) => v,
                None => it.next().ok_or_else(|| format!("--{f} needs a value\n{usage}"))?,
            };
            opts.insert(f.to_string(), v);
        } else {
            plain.push(a.as_str());
        }
    }
    Ok((plain, opts))
}

fn count(opts: &BTreeMap<String, &str>, f: &str, default: usize, usage: &str) -> Result<usize, String> {
    opts.get(f)
        .map(|v| v.parse().map_err(|_| format!("--{f} takes a number\n{usage}")))
        .unwrap_or(Ok(default))
}

fn run_kin(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright kin <note> [--up n] [--down n]";
    let (p, o) = parse(args, &["up", "down"], usage)?;
    let [note] = p[..] else { return Err(usage.into()) };
    cmd_kin(cx, note, count(&o, "up", 2, usage)?, count(&o, "down", 2, usage)?)
}

fn run_relation(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright relation <a> <b>";
    let (p, _) = parse(args, &[], usage)?;
    let [a, b] = p[..] else { return Err(usage.into()) };
    cmd_relation(cx, a, b)
}

fn run_path(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright path <a> <b> [--via f,g]";
    let (p, o) = parse(args, &["via"], usage)?;
    let [a, b] = p[..] else { return Err(usage.into()) };
    cmd_path(cx, a, b, o.get("via").copied())
}

fn run_ties(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright ties <note>";
    let (p, _) = parse(args, &[], usage)?;
    let [note] = p[..] else { return Err(usage.into()) };
    cmd_ties(cx, note)
}

fn run_sides(cx: &CommandCx, args: &[String]) -> Res {
    let usage = "usage: lorewright sides <faction> [<faction>]";
    let (p, _) = parse(args, &[], usage)?;
    match p[..] {
        [a] => cmd_sides(cx, a, None),
        [a, b] => cmd_sides(cx, a, Some(b)),
        _ => Err(usage.into()),
    }
}

fn run_tensions(cx: &CommandCx, args: &[String]) -> Res {
    if !args.is_empty() {
        return Err("usage: lorewright tensions".into());
    }
    cmd_tensions(cx)
}

fn graph_find(g: &graph::Graph, name: &str) -> Result<usize, String> {
    lorewright_plugin::find_note(g.vault, name)
}

fn emit(cx: &CommandCx, json: Json, text: impl FnOnce() -> String) -> Res {
    Ok(if cx.json { json.to_string() } else { text() })
}

fn hops_text(hops: &[graph::Hop]) -> String {
    let mut out = String::new();
    for (k, h) in hops.iter().enumerate() {
        if k == 0 {
            out.push_str(&h.from);
        }
        match h.dir.as_str() {
            "out" => out.push_str(&format!(" -{}-> {}", h.field, h.to)),
            _ => out.push_str(&format!(" <-{}- {}", h.field, h.to)),
        }
    }
    out
}

fn cmd_kin(cx: &CommandCx, note: &str, up: usize, down: usize) -> Res {
    let g = graph::Graph::build(cx.vault);
    let i = graph_find(&g, note)?;
    fn tree(
        g: &graph::Graph,
        i: usize,
        depth: usize,
        next: &dyn Fn(usize) -> Vec<usize>,
        seen: &mut Vec<usize>,
    ) -> Json {
        let mut kids = Vec::new();
        if depth > 0 {
            for j in next(i) {
                if !seen.contains(&j) {
                    seen.push(j);
                    kids.push(tree(g, j, depth - 1, next, seen));
                }
            }
        }
        let partners: Vec<String> = g.partners(i).into_iter().map(|p| g.name(p)).collect();
        json!({"name": g.name(i), "partners": partners, "next": kids})
    }
    let ups = tree(&g, i, up, &|x| g.parents(x), &mut vec![i]);
    let downs = tree(&g, i, down, &|x| g.children(x), &mut vec![i]);
    let siblings: Vec<String> = g.siblings(i).into_iter().map(|x| g.name(x)).collect();
    let j = json!({"note": g.name(i), "partners": downs["partners"], "siblings": siblings,
        "ancestors": ups["next"], "descendants": downs["next"]});
    emit(cx, j.clone(), || {
        fn lines(v: &Json, pad: usize, out: &mut Vec<String>) {
            for n in v.as_array().into_iter().flatten() {
                let partners = n["partners"]
                    .as_array()
                    .map(|p| p.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "));
                let with = match partners {
                    Some(p) if !p.is_empty() => format!("  (with {p})"),
                    _ => String::new(),
                };
                out.push(format!(
                    "{}{}{with}",
                    "  ".repeat(pad),
                    n["name"].as_str().unwrap_or("")
                ));
                lines(&n["next"], pad + 1, out);
            }
        }
        let mut out = vec![g.name(i)];
        let p = j["partners"]
            .as_array()
            .map(|p| p.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        if !p.is_empty() {
            out.push(format!("partners: {p}"));
        }
        if !siblings.is_empty() {
            out.push(format!("siblings (worked out): {}", siblings.join(", ")));
        }
        if j["ancestors"].as_array().is_some_and(|a| !a.is_empty()) {
            out.push("ancestors:".into());
            lines(&j["ancestors"], 1, &mut out);
        }
        if j["descendants"].as_array().is_some_and(|a| !a.is_empty()) {
            out.push("descendants:".into());
            lines(&j["descendants"], 1, &mut out);
        }
        if out.len() == 1 {
            out.push("no kin written (parents, children, spouse)".into());
        }
        out.join("\n")
    })
}

fn cmd_relation(cx: &CommandCx, a: &str, b: &str) -> Res {
    let g = graph::Graph::build(cx.vault);
    let (ia, ib) = (graph_find(&g, a)?, graph_find(&g, b)?);
    match g.relation(ia, ib) {
        Some(r) => emit(cx, serde_json::to_value(&r).map_err(|e| e.to_string())?, || {
            let through = r
                .through
                .as_ref()
                .map(|t| format!(" (through {t})"))
                .unwrap_or_default();
            format!(
                "{} is {}'s {}{through}\n{}",
                g.name(ia),
                g.name(ib),
                r.term,
                hops_text(&r.path)
            )
        }),
        None => emit(cx, Json::Null, || {
            format!("{} and {} are not kin by what's written", g.name(ia), g.name(ib))
        }),
    }
}

fn cmd_path(cx: &CommandCx, a: &str, b: &str, via: Option<&str>) -> Res {
    let g = graph::Graph::build(cx.vault);
    let (ia, ib) = (graph_find(&g, a)?, graph_find(&g, b)?);
    let fields: Vec<String> = via
        .map(|v| {
            v.split(',')
                .map(|f| f.trim().to_lowercase())
                .filter(|f| !f.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
    let hops = g.path(ia, ib, via.map(|_| refs.as_slice()));
    // The chain asked for goes through fields and round the hubs. When that isn't the shortest way
    // there is, say so and give the one that is.
    let any = via.is_none().then(|| g.any_path(ia, ib)).flatten();
    let shorter = any.filter(|a| hops.as_ref().is_none_or(|h| a.len() < h.len()));
    if cx.json {
        if let Some(s) = &shorter {
            cx.warn(format!(
                "through text or hubs it is {}: {}",
                steps(s),
                hops_text(s)
            ));
        }
        return serde_json::to_string(&hops).map_err(|e| e.to_string());
    }
    let mut out = match &hops {
        Some(h) => hops_text(h),
        None if shorter.is_some() => {
            format!(
                "no chain through fields alone from {} to {}",
                g.name(ia),
                g.name(ib)
            )
        }
        None => format!("no chain of links from {} to {}", g.name(ia), g.name(ib)),
    };
    if let Some(s) = &shorter {
        out.push_str(&format!(
            "\nshortest of all, through text or hubs ({}): {}",
            steps(s),
            hops_text(s)
        ));
    }
    Ok(out)
}

fn steps(hops: &[graph::Hop]) -> String {
    match hops.len() {
        1 => "1 step".into(),
        n => format!("{n} steps"),
    }
}

fn cmd_ties(cx: &CommandCx, note: &str) -> Res {
    let g = graph::Graph::build(cx.vault);
    let i = graph_find(&g, note)?;
    let ties = g.ties(i);
    emit(
        cx,
        serde_json::to_value(&ties).map_err(|e| e.to_string())?,
        || {
            let mut by: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
            for t in &ties {
                by.entry((t.dir.clone(), t.field.clone()))
                    .or_default()
                    .push(t.note.clone());
            }
            by.iter()
                .map(|((dir, f), ns)| {
                    let label = match dir.as_str() {
                        "out" => format!("{f}:"),
                        "in" => format!("named in {f} by:"),
                        _ => format!("{f} (worked out):"),
                    };
                    format!("{label} {}", ns.join(", "))
                })
                .collect::<Vec<_>>()
                .join("\n")
        },
    )
}

fn cmd_tensions(cx: &CommandCx) -> Res {
    let g = graph::Graph::build(cx.vault);
    let t = g.tensions();
    emit(cx, serde_json::to_value(&t).map_err(|e| e.to_string())?, || {
        if t.is_empty() {
            return "no ties across rival sides".into();
        }
        t.iter()
            .map(|x| format!("{} and {} ({}): {}", x.a, x.b, x.tie, x.why))
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn cmd_sides(cx: &CommandCx, a: &str, b: Option<&str>) -> Res {
    let g = graph::Graph::build(cx.vault);
    let ia = graph_find(&g, a)?;
    let ma = g.members(ia);
    let names = |v: &[usize]| v.iter().map(|&x| g.name(x)).collect::<Vec<_>>();
    let Some(b) = b else {
        let m = names(&ma);
        return emit(cx, json!({"side": g.name(ia), "members": m}), || {
            format!("{} ({}): {}", g.name(ia), m.len(), m.join(", "))
        });
    };
    let ib = graph_find(&g, b)?;
    let mb = g.members(ib);
    let both: Vec<usize> = ma.iter().copied().filter(|x| mb.contains(x)).collect();
    let mut across: Vec<Json> = Vec::new();
    for &x in &ma {
        for &y in &mb {
            if x != y
                && !both.contains(&x)
                && !both.contains(&y)
                && let Some(r) = g.relation(x, y)
            {
                across.push(json!({"a": g.name(x), "b": g.name(y), "term": r.term}));
            }
        }
    }
    let rivals = g.rivals(ia, ib);
    let j = json!({"a": g.name(ia), "b": g.name(ib), "rivals": rivals,
        "a_members": names(&ma), "b_members": names(&mb), "both": names(&both), "kin_across": across});
    emit(cx, j, || {
        let mut out = vec![format!(
            "{} ({}) and {} ({}){}",
            g.name(ia),
            ma.len(),
            g.name(ib),
            mb.len(),
            if rivals { ": rivals" } else { "" }
        )];
        if !both.is_empty() {
            out.push(format!("with both: {}", names(&both).join(", ")));
        }
        for k in &across {
            out.push(format!(
                "kin across: {} is {}'s {}",
                k["a"].as_str().unwrap_or(""),
                k["b"].as_str().unwrap_or(""),
                k["term"].as_str().unwrap_or("")
            ));
        }
        out.join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_words_and_options() {
        let w = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let args = w("Esk --up 1 --down=3");
        let (plain, opts) = parse(&args, &["up", "down"], "u").unwrap();
        assert_eq!(plain, ["Esk"]);
        assert_eq!(count(&opts, "up", 2, "u"), Ok(1));
        assert_eq!(count(&opts, "down", 2, "u"), Ok(3));
        assert!(parse(&w("Esk --sideways 1"), &["up"], "u").is_err());
        assert!(parse(&w("Esk --up"), &["up"], "u").is_err());
        let args = w("Esk --up x");
        let (_, opts) = parse(&args, &["up"], "u").unwrap();
        assert!(count(&opts, "up", 2, "u").is_err());
    }
}
