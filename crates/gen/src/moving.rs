//! Moving somebody the vault already has to where the run puts them. A person doesn't move alone:
//! those they live with come too, unless told otherwise, and what they leave behind (a workplace, a post)
//! is said, so that it can be passed on or left empty. It is all part of the run's one change.

use std::collections::BTreeMap;

use lorewright_core::note::{Note, links, scalar};
use lorewright_core::ops::Ops;
use lorewright_core::query::norm;
use lorewright_core::types::Schema;
use lorewright_core::vault::{Target, Vault};
use lorewright_ties_graph::kin::Family;
use serde::{Deserialize, Serialize};

use crate::existing::HERE;
use crate::pipeline::{Made, Request, Stage, Stager, stages_of};
use crate::{Generator, Gens, Rng};

/// From this age somebody unmarried may have a home of their own.
const GROWN: i64 = 18;

/// What a request says about a move, by `<draft's key>.<field>`.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Move {
    /// Who comes too, by name. Their household when nothing is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Vec<String>>,
    /// What becomes of a link left behind, by `<note>.<field>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left: BTreeMap<String, Fate>,
}

/// What becomes of a link to somebody who has moved away.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Fate {
    /// Nobody takes their place.
    Empty,
    /// It stays theirs.
    Keep,
    /// This note takes it.
    Give(String),
}

/// A move in a run: who it takes, who it doesn't, and what is left behind.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Moving {
    /// `<draft's key>.<field>`, as in the request.
    pub id: String,
    pub who: String,
    pub from: String,
    pub to: String,
    /// Those they live with.
    pub household: Vec<Relative>,
    /// The rest of their near family.
    pub family: Vec<Relative>,
    pub left: Vec<Left>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Relative {
    pub note: String,
    /// What they are to whoever moves: "daughter".
    pub relation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<i64>,
    /// Where they are now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lives: Option<String>,
    pub moves: bool,
}

/// A link that no longer fits: a note where they lived that names them, or their own to that place.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Left {
    /// `<note>.<field>`, as in the request.
    pub id: String,
    pub note: String,
    pub field: String,
    /// Who it links to, of those who move. For their own link, the place.
    pub to: Vec<String>,
    pub fate: Fate,
    /// Family who stay, and could take it.
    pub heirs: Vec<String>,
}

fn change(req: &Request, id: &str, f: impl FnOnce(&mut Move)) -> Request {
    let mut r = req.clone();
    f(r.moves.entry(id.to_string()).or_default());
    r
}

/// Say who comes too.
pub fn with(req: &Request, id: &str, who: Vec<String>) -> Request {
    change(req, id, |m| m.with = Some(who))
}

/// Say what becomes of a link left behind.
pub fn leave(req: &Request, id: &str, left: &str, fate: Fate) -> Request {
    change(req, id, |m| {
        m.left.insert(left.to_string(), fate);
    })
}

/// Move the note at `key` to where its place in the run is.
pub fn start(req: &Request, id: &str) -> Result<Request, String> {
    crate::existing::change(req, id)
}

/// They stay where they are after all.
pub fn stay(req: &Request, id: &str) -> Request {
    let mut r = match id.rsplit_once('.') {
        Some((key, field)) => crate::pipeline::unpin(req, key, field),
        None => req.clone(),
    };
    r.moves.remove(id);
    r
}

fn first_link(note: &Note, field: &str) -> Option<String> {
    note.values(field).iter().flat_map(|v| links(v)).next()
}

fn age(note: &Note) -> Option<i64> {
    note.values("age").first()?.trim().parse().ok()
}

fn dead(note: &Note) -> bool {
    let is = |f: &str| {
        note.field(f)
            .map(|v| scalar(v).trim().to_string())
            .unwrap_or_default()
    };
    matches!(is("living_status").as_str(), "deceased" | "dead") || !is("died").is_empty()
}

/// Everything about one move, going by the vault as it is.
struct Home<'v> {
    vault: &'v Vault,
    schema: &'v Schema,
    kin: Family,
    field: &'v str,
}

impl Home<'_> {
    fn lives(&self, i: usize) -> Option<String> {
        first_link(&self.vault.notes[i], self.field)
    }

    /// Who lives with `who`: their partner, children who are young or whose age nobody says, and a
    /// parent of either who is on their own. And the rest of the near family.
    fn relatives(&self, who: usize) -> (Vec<Relative>, Vec<Relative>) {
        let (v, kin) = (self.vault, &self.kin);
        let home = self.lives(who);
        let here = |i: usize| home.is_some() && self.lives(i).map(|h| norm(&h)) == home.as_deref().map(norm);
        let own_family = |i: usize| !kin.partners(i).is_empty() || !kin.children(i).is_empty();
        let partners: Vec<usize> = kin.partners(who).iter().copied().filter(|&p| here(p)).collect();
        let mut with = partners.clone();
        for &one in std::iter::once(&who).chain(&partners) {
            let young = |i: usize| age(&v.notes[i]).is_none_or(|a| a < GROWN) && !own_family(i);
            with.extend(kin.children(one).iter().copied().filter(|&c| here(c) && young(c)));
            let alone = |i: usize| !kin.partners(i).iter().any(|&p| here(p) && !dead(&v.notes[p]));
            with.extend(kin.parents(one).iter().copied().filter(|&p| here(p) && alone(p)));
        }
        let (full, half) = kin.siblings(who);
        let mut near: Vec<usize> = kin.partners(who).iter().copied().collect();
        near.extend(kin.children(who));
        near.extend(kin.parents(who));
        near.extend(full);
        near.extend(half);
        // Two who live together may each be named by the other's side.
        let tidy = |all: Vec<usize>, but: &[usize]| {
            let mut out: Vec<usize> = Vec::new();
            for i in all {
                if i != who && !dead(&v.notes[i]) && !but.contains(&i) && !out.contains(&i) {
                    out.push(i);
                }
            }
            out
        };
        let with = tidy(with, &[]);
        let near = tidy(near, &with);
        let say = |i: &usize| Relative {
            note: v.notes[*i].stem.clone(),
            relation: kin.relation(v, who, *i).unwrap_or_default(),
            age: age(&v.notes[*i]),
            lives: self.lives(*i),
            moves: false,
        };
        (with.iter().map(say).collect(), near.iter().map(say).collect())
    }

    /// What the move does, and everybody it takes.
    fn plan(&self, who: usize, (id, from, to): (String, &str, &str), asked: &Move) -> (Moving, Vec<usize>) {
        let v = self.vault;
        let (mut household, mut family) = self.relatives(who);
        for r in &mut household {
            r.moves = (asked.with.as_ref()).is_none_or(|w| w.contains(&r.note));
        }
        for r in &mut family {
            r.moves = (asked.with.as_ref()).is_some_and(|w| w.contains(&r.note));
        }
        let all = || household.iter().chain(&family);
        let index = |r: &Relative| v.notes.iter().position(|n| n.stem == r.note);
        let mut movers = vec![who];
        movers.extend(all().filter(|r| r.moves).filter_map(index));
        // Family who stay, and are old enough to take over what is left.
        let heirs: Vec<String> = all()
            .filter(|r| !r.moves && r.lives.as_deref().is_some_and(|l| norm(l) == norm(from)))
            .filter(|r| r.age.is_none_or(|a| a >= GROWN))
            .map(|r| r.note.clone())
            .collect();
        let mut left: Vec<Left> = Vec::new();
        for &i in &movers {
            for (at, field) in self.left(i, from, &movers) {
                let (note, own) = (v.notes[at].stem.clone(), at == i);
                let id = format!("{note}.{field}");
                let to = if own {
                    from.to_string()
                } else {
                    v.notes[i].stem.clone()
                };
                if let Some(l) = left.iter_mut().find(|l| l.id == id) {
                    l.to.push(to);
                    continue;
                }
                // Where somebody was born stays so. A forge needs somebody else.
                let usual = if own { Fate::Keep } else { Fate::Empty };
                left.push(Left {
                    fate: asked.left.get(&id).cloned().unwrap_or(usual),
                    id,
                    note,
                    field,
                    to: vec![to],
                    heirs: if own { Vec::new() } else { heirs.clone() },
                });
            }
        }
        let moving = Moving {
            id,
            who: v.notes[who].stem.clone(),
            from: from.to_string(),
            to: to.to_string(),
            household,
            family,
            left,
        };
        (moving, movers)
    }

    /// The links between `who` and the place they leave: from it, from what is in it, and their own.
    fn left(&self, who: usize, from: &str, movers: &[usize]) -> Vec<(usize, String)> {
        let (v, places) = (self.vault, self.schema.place_fields());
        let name = &v.notes[who].stem;
        let mut out = Vec::new();
        for (i, n) in v.notes.iter().enumerate() {
            let there = norm(&n.stem) == norm(from)
                || self.schema.is_place(&n.traits)
                    && places
                        .iter()
                        .filter_map(|f| first_link(n, f))
                        .any(|p| norm(&p) == norm(from));
            // Somebody else's own ties to them are kept, wherever they live.
            let wanted = match movers.contains(&i) {
                true if i == who => from,
                true => continue,
                false if there => name.as_str(),
                false => continue,
            };
            for (field, value) in &n.meta {
                if places.contains(field.as_str()) {
                    continue;
                }
                if links(value).iter().any(|l| norm(l) == norm(wanted)) {
                    out.push((i, field.clone()));
                }
            }
        }
        out
    }
}

/// Fields that go with a home, with what they said there and say in the new one: the generator that
/// fills the place reads them from the town (`continent = "its.continent"`).
type Goes = Vec<(String, Vec<String>, Vec<String>)>;

fn goes_with(gens: &Gens, ops: &Ops, stage: Option<&Stage>, from: &str, to: &str) -> Result<Goes, String> {
    let preset = stage.and_then(|s| gens.preset(&s.generator, ops.schema()).ok());
    let new = ops.note(&ops.resolve(to)?)?;
    let Some(Target::Note(old)) = ops.vault().resolve(from) else {
        return Ok(Vec::new());
    };
    let old = &ops.vault().notes[old];
    let g = Generator::new(gens, ops, Rng::new(0));
    let mut out = Vec::new();
    for (_, map) in preset.iter().flat_map(|p| &p.from).filter(|(t, _)| new.is_a(t)) {
        for (field, expr) in map {
            let Some(path) = expr.trim().strip_prefix("its.") else {
                continue;
            };
            let (was, now) = (g.follow(old, path), g.follow(&new, path));
            if was != now && !was.is_empty() && !now.is_empty() {
                out.push((field.clone(), was, now));
            }
        }
    }
    Ok(out)
}

/// Make the moves a run asks for, inside `ops`, and say what each does.
pub(crate) fn apply(gens: &Gens, ops: &mut Ops, req: &Request, made: &[Made]) -> Result<Vec<Moving>, String> {
    let Some(schema) = ops.schema() else {
        return Ok(Vec::new());
    };
    let vault = ops.vault();
    let places = schema.place_fields();
    let stages = stages_of(gens, &req.run);
    let mut out: Vec<Moving> = Vec::new();
    for m in made.iter().filter(|m| m.existing) {
        let pins = req.pins.get(&m.key).into_iter().flatten();
        for (field, _) in pins.filter(|(f, v)| places.contains(f.as_str()) && **v == [HERE]) {
            let to = m
                .draft
                .get(field)
                .and_then(|v| links(v.first()?).into_iter().next());
            let who = vault.notes.iter().position(|n| n.stem == m.staged_as);
            let from = who.and_then(|i| first_link(&vault.notes[i], field));
            let (Some(to), Some(who), Some(from)) = (to, who, from) else {
                continue;
            };
            let home = Home {
                vault,
                schema,
                kin: Family::of(vault),
                field,
            };
            let id = format!("{}.{field}", m.key);
            let asked = req.moves.get(&id).cloned().unwrap_or_default();
            let (moving, movers) = home.plan(who, (id, &from, &to), &asked);
            let stage = stages.iter().find(|s| s.id == m.stage);
            let goes = goes_with(gens, ops, stage, &from, &to)?;
            for n in movers.iter().map(|&i| &vault.notes[i]) {
                if n.stem != moving.who {
                    ops.put(&n.stem, field, &[format!("[[{to}]]")])?;
                }
                for (f, _, now) in goes.iter().filter(|(f, was, _)| n.values(f) == *was) {
                    ops.put(&n.stem, f, now)?;
                }
            }
            for l in &moving.left {
                l.settle(ops)?;
            }
            out.push(moving);
        }
    }
    Ok(out)
}

impl Left {
    /// Put whoever takes it in their place.
    fn settle(&self, ops: &mut Ops) -> Result<(), String> {
        let new = match &self.fate {
            Fate::Keep => return Ok(()),
            Fate::Empty => None,
            Fate::Give(to) => Some(format!("[[{}]]", ops.note(&ops.resolve(to)?)?.stem)),
        };
        let mut next: Vec<String> = Vec::new();
        for v in ops.note(&ops.resolve(&self.note)?)?.values(&self.field) {
            let theirs = (links(&v).iter()).any(|l| self.to.iter().any(|t| norm(l) == norm(t)));
            let v = if theirs { new.clone() } else { Some(v) };
            next.extend(v.filter(|v| !next.contains(v)));
        }
        ops.put(&self.note, &self.field, &next)
    }
}
