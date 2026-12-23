//! Beliefs: the grid of claims against people, the world as one of them knows it, and the commands
//! that do the same. Experimental, and off until a vault switches it on.

use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect, Info, Kind as Sort, Plugin};
use serde_json::{Value as Json, json};

use crate::grid::{Cell, Grid, Kind, Part, Person, title};
use crate::model::Holder;
use crate::stance::{self, Hold};

pub struct Beliefs;

pub static BELIEFS: Beliefs = Beliefs;

type Res = Result<String, String>;

const GROUP: &str = "Knowledge";

const RECIPES: &str = "\
lorewright knows \"Wren Marrin\"                  # one person's beliefs, true and false
lorewright knowledge --about \"The Drowning\"     # every stance on a note's claims
lorewright stance \"Wren Marrin\" \"The Drowning#^gate-rotten\" doubts   # set a stance";

impl Plugin for Beliefs {
    fn info(&self) -> Info {
        Info::new(
            "beliefs",
            "Beliefs",
            "A grid of each person's and group's beliefs, doubts and lies, and the vault as one of them knows it",
            Sort::View,
        )
        .experimental()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![crate::board::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new("knowledge", "[--about note] [--kind lies|false|...] [--members]: claims and each person's stance on them", &run_knowledge)
                .group(GROUP)
                .args(Args::new(&KnowledgeArgs::command)),
            Command::new("knows", "<who>: one person's false beliefs, lies, knowledge and doubts, and the claims they are unaware of", &run_knows)
                .group(GROUP)
                .args(Args::new(&KnowsArgs::command)),
            Command::new("stance", "<who> <Note#^id> <believes|tells|lies|...>: set a person's or group's stance on a claim", &run_stance)
                .effect(Effect::Writes)
                .group(GROUP)
                .args(Args::new(&StanceArgs::command)),
        ]
    }

    fn recipes(&self) -> &'static str {
        RECIPES
    }
}

/// Claims, and each person's and group's stance on them.
#[derive(Parser)]
#[command(
    name = "knowledge",
    after_help = "Examples:\n  lorewright knowledge --kind lies --json\n  lorewright knowledge --about \"The Drowning\" --members"
)]
struct KnowledgeArgs {
    /// Only claims written in this note.
    #[arg(long, value_name = "note")]
    about: Option<String>,
    /// Only claims of this kind: `false` is false claims that are believed, `unheard` is claims nobody holds.
    #[arg(long, value_name = "kind", value_parser = ["all", "lies", "false", "doubted", "secret", "open", "unheard"])]
    kind: Option<String>,
    /// Include people whose beliefs all come from their faction, race or culture.
    #[arg(long)]
    members: bool,
}

/// One person's or group's beliefs: false beliefs, lies, knowledge, doubts, and claims they are unaware of.
/// Text outside claims is treated as known.
#[derive(Parser)]
#[command(
    name = "knows",
    after_help = "Examples:\n  lorewright knows \"Wren Marrin\"\n  lorewright knows \"Salt Company\" --json"
)]
struct KnowsArgs {
    /// A person or a group.
    who: String,
}

/// Set a person's or group's stance on a claim. An existing stance is changed where it is written, on the claim or on
/// their own note. A new one is written on the claim.
#[derive(Parser)]
#[command(
    name = "stance",
    after_help = "Examples:\n  lorewright stance \"Wren Marrin\" \"The Drowning#^gate-rotten\" doubts\n  lorewright stance \"Linnet Quill\" \"The Drowning#^gate-rotten\" unaware --dry-run"
)]
struct StanceArgs {
    /// A person or a group.
    who: String,
    /// The claim, by its note and block id, or a claim note's name.
    #[arg(value_name = "Note#^id")]
    claim: String,
    /// The stance. `misleads` tells something true to deceive, `unaware` overrides what their group teaches,
    /// and `nothing` removes the stance.
    #[arg(value_parser = Hold::words())]
    stance: String,
}

fn cell_json(g: &Grid, v: &lorewright_core::Vault, ci: usize, cell: &Cell) -> Json {
    let mut o = json!({ "holds": cell.word(g.k.claims[ci].truth), "case": cell.case.word() });
    if let Some(via) = cell.via {
        o["via"] = json!(v.notes[via].stem);
    }
    if cell.mixed {
        o["mixed"] = json!(true);
    }
    o
}

fn run_knowledge(cx: &CommandCx, args: &[String]) -> Res {
    let KnowledgeArgs { about, kind, members } = cx.parse(args)?;
    let v = cx.vault;
    let g = Grid::of(v);
    let about = about.map(|n| crate::note(v, &n)).transpose()?;
    let kind = kind.and_then(|k| Kind::from_word(&k)).unwrap_or_default();
    let fits = |c: &usize| about.is_none_or(|n| g.k.claims[*c].note == n) && g.is(*c, kind);
    let claims: Vec<usize> = g.in_order(v).into_iter().filter(fits).collect();
    let people = g.people(v, &claims, members);
    let held = |ci: usize| -> Vec<(&Person, Cell)> {
        let cells = people.iter().map(|p| (p, g.cell(ci, p)));
        cells
            .filter(|(p, c)| g.has_own(ci, &p.holder) || (members && !c.is_unaware()))
            .collect()
    };
    if cx.json {
        let claims = claims.iter().map(|&ci| {
            let c = &g.k.claims[ci];
            let who = held(ci).into_iter().map(|(p, cell)| {
                let mut o = cell_json(&g, v, ci, &cell);
                o["who"] = json!(p.name);
                o
            });
            json!({ "claim": c.key(v), "title": title(c, v), "truth": c.truth.word(),
                "secret": c.secret(), "held": who.collect::<Vec<_>>() })
        });
        return Ok(json!({ "claims": claims.collect::<Vec<_>>() }).to_string());
    }
    if claims.is_empty() {
        return Ok("No claims.".into());
    }
    let mut out = Vec::new();
    for ci in claims {
        let c = &g.k.claims[ci];
        let secret = if c.secret() { ", secret" } else { "" };
        out.push(format!(
            "{} [{}{secret}]: {}",
            c.key(v),
            c.truth.word(),
            title(c, v)
        ));
        for (p, cell) in held(ci) {
            out.push(format!("  {}: {}{}", p.name, cell.word(c.truth), via(v, &cell)));
        }
    }
    Ok(out.join("\n"))
}

fn via(v: &lorewright_core::Vault, cell: &Cell) -> String {
    let from = |g: usize| format!(", from {}", v.notes[g].stem);
    cell.via.map(from).unwrap_or_default()
}

fn run_knows(cx: &CommandCx, args: &[String]) -> Res {
    let KnowsArgs { who } = cx.parse(args)?;
    let v = cx.vault;
    let g = Grid::of(v);
    let holder = stance::who(v, &g.k, &who)?;
    let p = g.person(v, holder);
    let all: Vec<(usize, Cell)> = g.in_order(v).into_iter().map(|c| (c, g.cell(c, &p))).collect();
    let of = |part: Part| all.iter().filter(move |(_, c)| Part::of(c) == part);
    if cx.json {
        let mut o = json!({ "who": p.name });
        if let Holder::Note(i) = p.holder {
            o["note"] = json!(v.notes[i].rel);
        }
        for part in Part::ALL {
            let rows = of(part).map(|(ci, cell)| {
                let c = &g.k.claims[*ci];
                let mut o = cell_json(&g, v, *ci, cell);
                o["claim"] = json!(c.key(v));
                o["title"] = json!(title(c, v));
                o["truth"] = json!(c.truth.word());
                o
            });
            o[part.word()] = json!(rows.collect::<Vec<_>>());
        }
        return Ok(o.to_string());
    }
    let mut out = Vec::new();
    for part in Part::ALL {
        let mut rows = of(part).peekable();
        if rows.peek().is_some() {
            out.push(format!("{}:", part.title()));
        }
        for (ci, cell) in rows {
            let c = &g.k.claims[*ci];
            let how = match part {
                Part::Unaware => String::new(),
                _ => format!(" ({}{})", cell.word(c.truth), via(v, cell)),
            };
            out.push(format!("  {}{how}: {}", c.key(v), title(c, v)));
        }
    }
    if out.is_empty() {
        return Ok("No claims in this vault.".into());
    }
    Ok(out.join("\n"))
}

fn run_stance(cx: &CommandCx, args: &[String]) -> Res {
    let StanceArgs { who, claim, stance } = cx.parse(args)?;
    let v = cx.vault;
    let k = crate::model::Knowledge::of(v);
    let ci = crate::claim_named(v, &k, &claim)?;
    let holder = stance::who(v, &k, &who)?;
    let hold = Hold::from_word(&stance).ok_or("no such stance")?;
    let label = stance::undo_label(&holder.name(v), hold, &title(&k.claims[ci], v));
    cx.report_change(&label, |ops| stance::set(ops, &k, ci, &holder, hold))
}
