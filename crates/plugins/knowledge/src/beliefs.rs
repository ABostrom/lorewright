//! Who knows what: the grid of claims against people, the world as one of them knows it, and the commands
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
lorewright knows \"Wren Marrin\"                  # what one person is wrong about, knows and hasn't heard
lorewright knowledge --about \"The Drowning\"     # who holds what of a note's claims
lorewright stance \"Wren Marrin\" \"The Drowning#^gate-rotten\" doubts   # write what one of them holds";

impl Plugin for Beliefs {
    fn info(&self) -> Info {
        Info::new(
            "beliefs",
            "Who knows what",
            "Every claim against everybody who believes, doubts or lies about it, and the world as one of them knows it",
            Sort::View,
        )
        .experimental()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![crate::board::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new("knowledge", "[--about note] [--kind lies|false|...] [--members]: every claim, and who holds what of it", &run_knowledge)
                .group(GROUP)
                .args(Args::new(&KnowledgeArgs::command)),
            Command::new("knows", "<who>: the world as one person knows it: what they are wrong about, know, doubt and haven't heard", &run_knows)
                .group(GROUP)
                .args(Args::new(&KnowsArgs::command)),
            Command::new("stance", "<who> <Note#^id> <believes|tells|lies|...>: write what somebody holds of a claim", &run_stance)
                .effect(Effect::Writes)
                .group(GROUP)
                .args(Args::new(&StanceArgs::command)),
        ]
    }

    fn recipes(&self) -> &'static str {
        RECIPES
    }
}

/// Every claim, and who holds what of it.
#[derive(Parser)]
#[command(
    name = "knowledge",
    after_help = "Examples:\n  lorewright knowledge --kind lies --json\n  lorewright knowledge --about \"The Drowning\" --members"
)]
struct KnowledgeArgs {
    /// Only claims written in this note.
    #[arg(long, value_name = "note")]
    about: Option<String>,
    /// Only claims of this kind: `false` has somebody wrongly believing it, `unheard` has nobody holding it.
    #[arg(long, value_name = "kind", value_parser = ["all", "lies", "false", "doubted", "secret", "open", "unheard"])]
    kind: Option<String>,
    /// Also people who only hold what their faction, race or culture teaches.
    #[arg(long)]
    members: bool,
}

/// The world as one person knows it: what they are wrong about, tell to mislead, know, doubt and haven't
/// heard. What isn't a claim is taken as known.
#[derive(Parser)]
#[command(
    name = "knows",
    after_help = "Examples:\n  lorewright knows \"Wren Marrin\"\n  lorewright knows \"Salt Company\" --json"
)]
struct KnowsArgs {
    /// A person or a group.
    who: String,
}

/// Write what somebody holds of a claim. It goes where it is written already, on the claim or on their own
/// note, and a new one goes on the claim.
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
    /// What they hold. `misleads` is telling something true to mislead, `unaware` has never heard it whatever
    /// their group teaches, and `nothing` takes out what is written, so their group's belief is theirs again.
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
        return Ok("There are no claims in this vault: everybody knows it as it is written.".into());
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
