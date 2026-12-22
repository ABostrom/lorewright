//! Tracing ties between notes, for people and for agents reasoning about the world: who is whose kin,
//! how two notes are connected, who stands on which side, and where ties pull against each other.
//!
//! Everything here reads frontmatter links only (`house: "[[House Orien]]"`), both ways: a link from
//! A's `children` to B is also B's tie to A. Kin that is worked out (siblings, cousins, in-laws) and
//! never stored is marked `derived`. Read-only; every answer names the notes and fields it used.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;

use lorewright_core::note::{each_link, links};
use lorewright_core::query;
use lorewright_core::vault::{Target, Vault};

use crate::kin::{Family, Step};

/// Fields that hold a person's parents, children and partners. The first of each is the one written.
pub const PARENTS: [&str; 3] = ["parents", "father", "mother"];
pub const CHILDREN: [&str; 1] = ["children"];
pub const PARTNERS: [&str; 2] = ["spouse", "partners"];
/// Fields that say which side a note stands on.
pub const SIDES: [&str; 4] = ["affiliation", "house", "parent_faction", "controlled_by"];
/// Fields `path` doesn't walk unless asked: everything shares a realm or a continent, so a chain
/// through one says nothing.
pub const TOO_WIDE: [&str; 3] = ["realm", "continent", "era"];
/// Fields holding a faction's enemies.
pub const RIVALS: [&str; 1] = ["rival_factions"];

/// A [`Tension`], by the notes' indices.
pub struct Torn {
    pub a: usize,
    pub b: usize,
    pub tie: &'static str,
    pub why: String,
}

/// Every frontmatter link in the vault, by note, both ways.
pub struct Graph<'v> {
    pub vault: &'v Vault,
    /// note -> (field, target)
    pub out: Vec<Vec<(String, usize)>>,
    /// note -> (field on the other note, the other note)
    pub inc: Vec<Vec<(String, usize)>>,
    /// The kinship worked out from these links, made on first use.
    family: std::sync::OnceLock<Family>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tie {
    /// The field the link is held in.
    pub field: String,
    /// `out`: this note's field names the other; `in`: the other's field names this one;
    /// `derived`: worked out from other ties (`field` then says how: sibling, grandparent...).
    pub dir: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hop {
    pub from: String,
    pub field: String,
    /// `out` when `from`'s field names `to`; `in` when `to`'s field names `from`.
    pub dir: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Relation {
    /// What a is to b: "sister", "grandparent", "first cousin once removed", "wife",
    /// "brother-in-law", "stepson", "husband's nephew"...
    pub term: String,
    /// The shared ancestor the term is worked out from, if any.
    pub through: Option<String>,
    /// How a reaches b.
    pub path: Vec<Hop>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tension {
    pub a: String,
    pub b: String,
    /// How a and b are tied (spouse, parent, sibling, friends).
    pub tie: String,
    /// Why it pulls: "House Orien is a rival of House Vadalis".
    pub why: String,
}

impl<'v> Graph<'v> {
    pub fn build(vault: &'v Vault) -> Graph<'v> {
        let n = vault.notes.len();
        let mut out = vec![Vec::new(); n];
        let mut inc = vec![Vec::new(); n];
        for (i, note) in vault.notes.iter().enumerate() {
            for (field, _) in note
                .meta
                .iter()
                .filter(|(_, v)| v.contains("[[") || v.contains("]("))
            {
                let f = field.to_lowercase();
                for v in query::values(note, field) {
                    each_link(&v, |t| {
                        if let Some(Target::Note(j)) = vault.resolve(t)
                            && j != i
                            && !out[i].iter().any(|(g, k)| *k == j && *g == f)
                        {
                            out[i].push((f.clone(), j));
                            inc[j].push((f.clone(), i));
                        }
                    });
                }
            }
        }
        Graph {
            vault,
            out,
            inc,
            family: std::sync::OnceLock::new(),
        }
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        let t = links(name)
            .first()
            .cloned()
            .unwrap_or_else(|| name.trim().to_string());
        match self.vault.resolve(&t) {
            Some(Target::Note(i)) => Some(i),
            _ => None,
        }
    }

    pub fn name(&self, i: usize) -> String {
        self.vault.notes[i].stem.clone()
    }

    /// Notes reached from `i` by `fields` written on `i`, plus notes whose `back` fields name `i`.
    fn by(&self, i: usize, fields: &[&str], back: &[&str]) -> Vec<usize> {
        let mut got: Vec<usize> = Vec::new();
        for (f, j) in &self.out[i] {
            if fields.contains(&f.as_str()) && !got.contains(j) {
                got.push(*j);
            }
        }
        for (f, j) in &self.inc[i] {
            if back.contains(&f.as_str()) && !got.contains(j) {
                got.push(*j);
            }
        }
        got
    }

    pub fn parents(&self, i: usize) -> Vec<usize> {
        self.by(i, &PARENTS, &CHILDREN)
    }
    pub fn children(&self, i: usize) -> Vec<usize> {
        self.by(i, &CHILDREN, &PARENTS)
    }
    pub fn partners(&self, i: usize) -> Vec<usize> {
        self.by(i, &PARTNERS, &PARTNERS)
    }
    pub fn siblings(&self, i: usize) -> Vec<usize> {
        let mut s: Vec<usize> = Vec::new();
        for p in self.parents(i) {
            for c in self.children(p) {
                if c != i && !s.contains(&c) {
                    s.push(c);
                }
            }
        }
        s
    }

    /// Every tie a note has: stored links both ways, then worked-out kin.
    pub fn ties(&self, i: usize) -> Vec<Tie> {
        let mut t: Vec<Tie> = self.out[i]
            .iter()
            .map(|(f, j)| Tie {
                field: f.clone(),
                dir: "out".into(),
                note: self.name(*j),
            })
            .collect();
        t.extend(self.inc[i].iter().map(|(f, j)| Tie {
            field: f.clone(),
            dir: "in".into(),
            note: self.name(*j),
        }));
        let mut derived = |how: &str, js: Vec<usize>| {
            for j in js {
                t.push(Tie {
                    field: how.into(),
                    dir: "derived".into(),
                    note: self.name(j),
                });
            }
        };
        derived("sibling", self.siblings(i));
        let gp: Vec<usize> = self
            .parents(i)
            .into_iter()
            .flat_map(|p| self.parents(p))
            .collect();
        derived("grandparent", gp);
        let gc: Vec<usize> = self
            .children(i)
            .into_iter()
            .flat_map(|c| self.children(c))
            .collect();
        derived("grandchild", gc);
        let au: Vec<usize> = self
            .parents(i)
            .into_iter()
            .flat_map(|p| self.siblings(p))
            .collect();
        derived("aunt or uncle", au);
        let mut inlaw: Vec<usize> = Vec::new();
        for p in self.partners(i) {
            inlaw.extend(self.parents(p));
            inlaw.extend(self.siblings(p));
        }
        derived("in-law", inlaw);
        t
    }

    /// The kinship worked out from the parent, child and partner links.
    pub fn family(&self) -> &Family {
        self.family.get_or_init(|| Family::from_graph(self))
    }

    /// How `a` is related to `b` by blood or marriage ("a is b's ..."), if they are. The words are
    /// the Family panel's: gendered where a's note says, half-kin, in-laws and step-kin named.
    pub fn relation(&self, a: usize, b: usize) -> Option<Relation> {
        if a == b {
            return None;
        }
        let f = self.family();
        let term = f.relation(self.vault, b, a)?;
        let mut at = a;
        let path = f
            .path(a, b)?
            .into_iter()
            .map(|(step, next)| {
                let fields: &[&str] = match step {
                    Step::Parent => &PARENTS,
                    Step::Child => &CHILDREN,
                    Step::Partner => &PARTNERS,
                };
                let hop = self.hop(at, next, fields);
                at = next;
                hop
            })
            .collect();
        // The shared ancestor, for blood kin and for kin of a partner.
        let through = std::iter::once((a, b))
            .chain(f.partners(a).iter().map(|&p| (p, b)))
            .chain(f.partners(b).iter().map(|&p| (a, p)))
            .find_map(|(x, y)| f.common_ancestor(x, y))
            .filter(|&(_, up, down)| up > 0 && down > 0)
            .map(|(c, _, _)| self.name(c));
        Some(Relation { term, through, path })
    }

    fn hop(&self, from: usize, to: usize, fields: &[&str]) -> Hop {
        if let Some((f, _)) = self.out[from]
            .iter()
            .find(|(f, j)| *j == to && fields.contains(&f.as_str()))
        {
            return Hop {
                from: self.name(from),
                field: f.clone(),
                dir: "out".into(),
                to: self.name(to),
            };
        }
        let f = self.inc[from]
            .iter()
            .find(|(_, j)| *j == to)
            .map(|(f, _)| f.clone())
            .unwrap_or_default();
        Hop {
            from: self.name(from),
            field: f,
            dir: "in".into(),
            to: self.name(to),
        }
    }

    /// The shortest chain of links from `a` to `b` through any link at all, in a field or in the text
    /// (a hop whose field is `text`), and through any note.
    pub fn any_path(&self, a: usize, b: usize) -> Option<Vec<Hop>> {
        let n = self.vault.notes.len();
        let mut near: Vec<Vec<u32>> = vec![Vec::new(); n];
        for i in 0..n {
            self.vault.each_linked(i, |j| {
                if j != i {
                    near[i].push(j as u32);
                    near[j].push(i as u32);
                }
            });
        }
        let mut from: Vec<Option<usize>> = vec![None; n];
        from[a] = Some(a);
        let mut q = VecDeque::from([a]);
        while let Some(x) = q.pop_front().filter(|_| from[b].is_none()) {
            for &j in &near[x] {
                let j = j as usize;
                if from[j].is_none() {
                    from[j] = Some(x);
                    q.push_back(j);
                }
            }
        }
        let mut hops = Vec::new();
        let mut at = b;
        while at != a {
            let before = from[at]?;
            hops.push(self.any_hop(before, at));
            at = before;
        }
        hops.reverse();
        Some(hops)
    }

    /// The step between two linked notes: by a field, if there is one either way.
    fn any_hop(&self, from: usize, to: usize) -> Hop {
        let by = |links: &[(String, usize)]| links.iter().find(|(_, j)| *j == to).map(|(f, _)| f.clone());
        let (dir, field) = if let Some(f) = by(&self.out[from]) {
            ("out", f)
        } else if let Some(f) = by(&self.inc[from]) {
            ("in", f)
        } else {
            let mut out = false;
            self.vault.each_linked(from, |j| out |= j == to);
            (if out { "out" } else { "in" }, "text".to_string())
        };
        Hop {
            from: self.name(from),
            field,
            dir: dir.into(),
            to: self.name(to),
        }
    }

    /// The shortest chain of links from `a` to `b`, either way along each link; only through
    /// `via` fields when given, else through any but the `TOO_WIDE` ones.
    pub fn path(&self, a: usize, b: usize, via: Option<&[&str]>) -> Option<Vec<Hop>> {
        let ok = |f: &str| match via {
            Some(v) => v.contains(&f),
            None => !TOO_WIDE.contains(&f),
        };
        // A note half the vault links to (the realm) joins everything to everything: walk through it
        // only when asked to by `via`.
        let wide = (self.vault.notes.len() / 8).max(40);
        let mut prev: BTreeMap<usize, Hop> = BTreeMap::new();
        let mut seen = BTreeSet::from([a]);
        let mut q = VecDeque::from([a]);
        while let Some(x) = q.pop_front() {
            if x == b {
                break;
            }
            if x != a && via.is_none() && self.out[x].len() + self.inc[x].len() > wide {
                continue;
            }
            let next = self.out[x]
                .iter()
                .map(|(f, j)| (f, *j, "out"))
                .chain(self.inc[x].iter().map(|(f, j)| (f, *j, "in")));
            for (f, j, dir) in next {
                if ok(f) && seen.insert(j) {
                    prev.insert(
                        j,
                        Hop {
                            from: self.name(x),
                            field: f.clone(),
                            dir: dir.into(),
                            to: self.name(j),
                        },
                    );
                    q.push_back(j);
                }
            }
        }
        if !seen.contains(&b) {
            return None;
        }
        let mut hops = Vec::new();
        let mut at = b;
        while at != a {
            let h = prev.get(&at)?.clone();
            at = self.find(&h.from)?;
            hops.push(h);
        }
        hops.reverse();
        Some(hops)
    }

    /// The sides a note stands on: its factions and houses, and the factions those belong to.
    pub fn sides(&self, i: usize) -> Vec<usize> {
        let mut got: Vec<usize> = Vec::new();
        let mut q: VecDeque<usize> = self.by(i, &SIDES, &[]).into();
        while let Some(x) = q.pop_front() {
            if got.contains(&x) || got.len() > 32 {
                continue;
            }
            got.push(x);
            q.extend(self.by(x, &["parent_faction"], &[]));
        }
        got
    }

    /// Whether `x` and `y` are rivals, by either one's `rival_factions`.
    pub fn rivals(&self, x: usize, y: usize) -> bool {
        self.by(x, &RIVALS, &RIVALS).contains(&y)
    }

    /// Ties that pull against the sides people stand on: partners, kin or friends whose factions are
    /// rivals.
    pub fn tensions(&self) -> Vec<Tension> {
        self.torn()
            .into_iter()
            .map(|t| Tension {
                a: self.name(t.a),
                b: self.name(t.b),
                tie: t.tie.into(),
                why: t.why,
            })
            .collect()
    }

    /// [`Graph::tensions`], by the notes' indices.
    pub fn torn(&self) -> Vec<Torn> {
        let mut out = Vec::new();
        let mut done: BTreeSet<(usize, usize)> = BTreeSet::new();
        for a in 0..self.vault.notes.len() {
            let ties: Vec<(&'static str, Vec<usize>)> = vec![
                ("spouse", self.partners(a)),
                ("parent", self.children(a)),
                ("sibling", self.siblings(a)),
                ("friends", self.by(a, &["friends"], &["friends"])),
            ];
            for (tie, others) in ties {
                for b in others {
                    let key = (a.min(b), a.max(b));
                    if !done.insert(key) {
                        continue;
                    }
                    let (sa, sb) = (self.sides(a), self.sides(b));
                    if let Some((x, y)) = sa
                        .iter()
                        .flat_map(|x| sb.iter().map(move |y| (*x, *y)))
                        .find(|(x, y)| self.rivals(*x, *y))
                    {
                        out.push(Torn {
                            a,
                            b,
                            tie,
                            why: format!("{} and {} are rivals", self.name(x), self.name(y)),
                        });
                    }
                }
            }
        }
        out
    }

    /// The members of a faction or house: notes whose sides include it.
    pub fn members(&self, f: usize) -> Vec<usize> {
        (0..self.vault.notes.len())
            .filter(|&i| i != f && self.sides(i).contains(&f))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traces_kin_paths_and_tensions() {
        let root = std::env::temp_dir().join(format!("lw-kin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let person = |name: &str, extra: &str| {
            w(
                &format!("docs/{name}.md"),
                &format!("---\ncomponents: [character]\n{extra}---\n"),
            );
        };
        w(
            "docs/Orien.md",
            "---\ncomponents: [house]\nrival_factions:\n  - \"[[Vadalis]]\"\n---\n",
        );
        w("docs/Vadalis.md", "---\ncomponents: [house]\n---\n");
        person("Old", "children:\n  - \"[[Ann]]\"\n  - \"[[Bo]]\"\n");
        person("Ann", "house: \"[[Orien]]\"\nchildren:\n  - \"[[Cy]]\"\n");
        person("Bo", "house: \"[[Orien]]\"\nspouse: \"[[Vi]]\"\n");
        person(
            "Vi",
            "house: \"[[Vadalis]]\"\nchildren:\n  - \"[[Di]]\"\nspouse: \"[[Bo]]\"\n",
        );
        person("Cy", "");
        person("Di", "parents:\n  - \"[[Bo]]\"\n");
        let v = Vault::open(&root).unwrap();
        let g = Graph::build(&v);
        let id = |n: &str| g.find(n).unwrap();
        let r = |a: &str, b: &str| g.relation(id(a), id(b)).map(|r| r.term);
        assert_eq!(r("Ann", "Bo").as_deref(), Some("sibling"));
        assert_eq!(r("Cy", "Di").as_deref(), Some("first cousin"));
        assert_eq!(r("Old", "Cy").as_deref(), Some("grandparent"));
        assert_eq!(r("Vi", "Ann").as_deref(), Some("sibling-in-law"));
        assert_eq!(r("Ann", "Vi").as_deref(), Some("sibling-in-law"));
        assert_eq!(r("Bo", "Cy").as_deref(), Some("aunt or uncle"));
        assert_eq!(r("Cy", "Bo").as_deref(), Some("niece or nephew"));
        assert_eq!(
            g.relation(id("Cy"), id("Di")).unwrap().through.as_deref(),
            Some("Old")
        );
        assert_eq!(r("Bo", "Vi").as_deref(), Some("partner"));
        assert!(
            g.ties(id("Cy"))
                .iter()
                .any(|t| t.dir == "derived" && t.field == "aunt or uncle" && t.note == "Bo")
        );
        let p = g.path(id("Cy"), id("Vadalis"), None).unwrap();
        assert_eq!(p.last().unwrap().to, "Vadalis");
        let t = g.tensions();
        assert!(
            t.iter().any(|x| x.tie == "spouse" && x.why.contains("Orien")),
            "{t:?}"
        );
        assert!(g.members(id("Orien")).contains(&id("Ann")));
    }
}
