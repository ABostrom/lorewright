//! Tracing ties between notes, for people and for agents reasoning about the world: who is whose kin,
//! how two notes are connected, who stands on which side, and where ties pull against each other.
//!
//! Everything here reads frontmatter links only (`house: "[[House Orien]]"`), both ways: a link from
//! A's `children` to B is also B's tie to A. Kin that is worked out (siblings, cousins, in-laws) and
//! never stored is marked `derived`. Read-only; every answer names the notes and fields it used.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;

use lorewright_core::note::links;
use lorewright_core::query;
use lorewright_core::vault::{Target, Vault};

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

/// Every frontmatter link in the vault, by note, both ways.
pub struct Graph<'v> {
    pub vault: &'v Vault,
    /// note -> (field, target)
    pub out: Vec<Vec<(String, usize)>>,
    /// note -> (field on the other note, the other note)
    pub inc: Vec<Vec<(String, usize)>>,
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
    /// What a is to b: "sibling", "grandparent", "first cousin once removed", "spouse",
    /// "spouse's sibling" (a is b's spouse's sibling), "sibling's spouse"...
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
            for (field, _) in &note.meta {
                for v in query::values(note, field) {
                    for t in links(&v) {
                        if let Some(Target::Note(j)) = vault.resolve(&t)
                            && j != i
                        {
                            let f = field.to_lowercase();
                            if !out[i].contains(&(f.clone(), j)) {
                                out[i].push((f.clone(), j));
                                inc[j].push((f, i));
                            }
                        }
                    }
                }
            }
        }
        Graph { vault, out, inc }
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

    /// Ancestors of `i` with their generation (1 = parent), nearest first, up to `depth`.
    fn ancestors(&self, i: usize, depth: usize) -> BTreeMap<usize, (usize, Vec<usize>)> {
        let mut seen: BTreeMap<usize, (usize, Vec<usize>)> = BTreeMap::new();
        seen.insert(i, (0, vec![i]));
        let mut q = VecDeque::from([i]);
        while let Some(x) = q.pop_front() {
            let (g, trail) = seen[&x].clone();
            if g >= depth {
                continue;
            }
            for p in self.parents(x) {
                if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(p) {
                    let mut tr = trail.clone();
                    tr.push(p);
                    e.insert((g + 1, tr));
                    q.push_back(p);
                }
            }
        }
        seen
    }

    /// How `a` is related to `b` by blood or marriage ("a is b's ..."), if they are.
    pub fn relation(&self, a: usize, b: usize) -> Option<Relation> {
        if a == b {
            return None;
        }
        if self.partners(a).contains(&b) {
            return Some(Relation {
                term: "spouse".into(),
                through: None,
                path: self.path(a, b, Some(&PARTNERS)).unwrap_or_default(),
            });
        }
        if let Some(r) = self.blood(a, b) {
            return Some(r);
        }
        // By marriage: a's partner is b's kin ("b's sibling's spouse"), or a is kin of b's partner
        // ("b's spouse's sibling").
        for p in self.partners(a) {
            if let Some(r) = self.blood(p, b) {
                let mut path = vec![self.hop(a, p, &PARTNERS)];
                path.extend(r.path);
                return Some(Relation {
                    term: format!("{}'s spouse", r.term),
                    through: r.through,
                    path,
                });
            }
        }
        for p in self.partners(b) {
            if let Some(r) = self.blood(a, p) {
                let mut path = r.path;
                path.push(self.hop(p, b, &PARTNERS));
                return Some(Relation {
                    term: format!("spouse's {}", r.term),
                    through: r.through,
                    path,
                });
            }
        }
        None
    }

    fn blood(&self, a: usize, b: usize) -> Option<Relation> {
        let up_a = self.ancestors(a, 8);
        let up_b = self.ancestors(b, 8);
        let (common, ga, gb) = up_a
            .iter()
            .filter_map(|(x, (ga, _))| up_b.get(x).map(|(gb, _)| (*x, *ga, *gb)))
            .min_by_key(|(_, ga, gb)| (ga + gb, *ga))?;
        let term = kin_term(ga, gb);
        let mut nodes = up_a[&common].1.clone();
        let mut down = up_b[&common].1.clone();
        down.pop();
        down.reverse();
        nodes.extend(down);
        let path = nodes
            .windows(2)
            .map(|w| {
                let up = self.parents(w[0]).contains(&w[1]);
                self.hop(w[0], w[1], if up { &PARENTS } else { &CHILDREN })
            })
            .collect();
        let through = (ga > 0 && gb > 0).then(|| self.name(common));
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
        let mut out = Vec::new();
        let mut done: BTreeSet<(usize, usize)> = BTreeSet::new();
        for a in 0..self.vault.notes.len() {
            let ties: Vec<(&str, Vec<usize>)> = vec![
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
                        out.push(Tension {
                            a: self.name(a),
                            b: self.name(b),
                            tie: tie.into(),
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

/// "a is b's ___", from a's and b's distance to their nearest shared ancestor.
pub fn kin_term(ga: usize, gb: usize) -> String {
    fn greats(n: usize) -> String {
        match n {
            0 => String::new(),
            1 => "great-".into(),
            n => format!("{n}x great-"),
        }
    }
    fn nth(n: usize) -> String {
        match n {
            1 => "first".into(),
            2 => "second".into(),
            3 => "third".into(),
            n => format!("{n}th"),
        }
    }
    match (ga, gb) {
        (0, 1) => "parent".into(),
        (0, 2) => "grandparent".into(),
        (0, n) => format!("{}grandparent", greats(n - 2)),
        (1, 0) => "child".into(),
        (2, 0) => "grandchild".into(),
        (n, 0) => format!("{}grandchild", greats(n - 2)),
        (1, 1) => "sibling".into(),
        (1, n) => format!("{}aunt or uncle", greats(n - 2).replace("great-", "grand-")),
        (n, 1) => format!("{}niece or nephew", greats(n - 2).replace("great-", "grand-")),
        (a, b) => {
            let cousin = nth(a.min(b) - 1);
            let removed = a.abs_diff(b);
            match removed {
                0 => format!("{cousin} cousin"),
                1 => format!("{cousin} cousin once removed"),
                2 => format!("{cousin} cousin twice removed"),
                r => format!("{cousin} cousin {r} times removed"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kin_terms() {
        assert_eq!(kin_term(1, 1), "sibling");
        assert_eq!(kin_term(0, 3), "great-grandparent");
        assert_eq!(kin_term(2, 2), "first cousin");
        assert_eq!(kin_term(2, 3), "first cousin once removed");
        assert_eq!(kin_term(1, 2), "aunt or uncle");
        assert_eq!(kin_term(2, 1), "niece or nephew");
        assert_eq!(kin_term(3, 3), "second cousin");
    }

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
        assert_eq!(r("Vi", "Ann").as_deref(), Some("sibling's spouse"));
        assert_eq!(r("Ann", "Vi").as_deref(), Some("spouse's sibling"));
        assert_eq!(r("Bo", "Vi").as_deref(), Some("spouse"));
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
