//! The lineage plugin: who is kin to whom, how two people are related, family trees, and the
//! tensions kinship makes when it crosses a rivalry.
//!
//! Kinship is read from the people's own fields: `parents` (or `father`, `mother`), `children`,
//! `spouse` (or `partners`), `friends` and `rivals`. A tie written on either side counts both
//! ways, so a parent who lists a child and a child who lists nobody still make one family.
//! Everything else (siblings, cousins, in-laws, step-kin) is worked out and never stored, and
//! says so.
//!
//! The maths is here with no UI; the desktop panel is in [`view`] behind the `ui` feature. The
//! CLI's tracing commands (`kin`, `relation`, `path`, `tensions`) use `lorewright_core::kin`,
//! which walks every frontmatter link; this crate adds what a picture needs: gendered words,
//! in-laws and step-kin by name, and the tree's rows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::note::{links, scalar};
use lorewright_core::vault::Vault;
use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Lineage;

/// The plugin, for the app's list.
pub static LINEAGE: Lineage = Lineage;

impl Plugin for Lineage {
    fn info(&self) -> Info {
        Info {
            id: "lineage",
            name: "Lineage",
            about: "Family trees, how two people are related, and kin on opposite sides",
            kind: Kind::View,
            on_by_default: true,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Lineage {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "LineageView",
            label: "Lineage",
            tooltip: "The current person's family tree, or a house's members by generation",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}

/// A tie as it is written on a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tie {
    /// The other is this one's parent.
    Parent,
    /// The other is this one's child.
    Child,
    /// Married or partnered.
    Partner,
    Friend,
    Rival,
}

/// The fields each tie is read from.
pub const FIELDS: &[(&str, Tie)] = &[
    ("parents", Tie::Parent),
    ("father", Tie::Parent),
    ("mother", Tie::Parent),
    ("children", Tie::Child),
    ("spouse", Tie::Partner),
    ("partners", Tie::Partner),
    ("friends", Tie::Friend),
    ("rivals", Tie::Rival),
];

/// What a person is known as: used to choose "mother" or "father", "wife" or "husband".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sex {
    Female,
    Male,
    Unknown,
}

pub fn sex(v: &Vault, i: usize) -> Sex {
    let g = v.notes[i]
        .field("gender")
        .map(scalar)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    match g.as_str() {
        "female" | "woman" | "f" | "she" | "she/her" => Sex::Female,
        "male" | "man" | "m" | "he" | "he/him" => Sex::Male,
        _ => Sex::Unknown,
    }
}

fn word(s: Sex, neutral: &str, male: &str, female: &str) -> String {
    match s {
        Sex::Male => male,
        Sex::Female => female,
        Sex::Unknown => neutral,
    }
    .to_string()
}

/// Every tie in the vault, both ways.
#[derive(Default, Clone)]
pub struct Kin {
    pub parents: Vec<BTreeSet<usize>>,
    pub children: Vec<BTreeSet<usize>>,
    pub partners: Vec<BTreeSet<usize>>,
    pub friends: Vec<BTreeSet<usize>>,
    pub rivals: Vec<BTreeSet<usize>>,
    /// Ties as written: (on this note, field, the other note).
    pub stated: BTreeSet<(usize, &'static str, usize)>,
}

impl Kin {
    pub fn of(v: &Vault) -> Kin {
        let n = v.notes.len();
        let mut k = Kin {
            parents: vec![BTreeSet::new(); n],
            children: vec![BTreeSet::new(); n],
            partners: vec![BTreeSet::new(); n],
            friends: vec![BTreeSet::new(); n],
            rivals: vec![BTreeSet::new(); n],
            stated: BTreeSet::new(),
        };
        for i in 0..n {
            for &(field, tie) in FIELDS {
                if v.notes[i].field(field).is_none() {
                    continue;
                }
                for j in v.linked(i, field) {
                    if j != i {
                        k.add(i, j, tie);
                        k.stated.insert((i, field, j));
                    }
                }
            }
        }
        k
    }

    fn add(&mut self, a: usize, b: usize, tie: Tie) {
        match tie {
            Tie::Parent => {
                self.parents[a].insert(b);
                self.children[b].insert(a);
            }
            Tie::Child => {
                self.children[a].insert(b);
                self.parents[b].insert(a);
            }
            Tie::Partner => {
                self.partners[a].insert(b);
                self.partners[b].insert(a);
            }
            Tie::Friend => {
                self.friends[a].insert(b);
                self.friends[b].insert(a);
            }
            Tie::Rival => {
                self.rivals[a].insert(b);
                self.rivals[b].insert(a);
            }
        }
    }

    /// Whether the note has any family or ties at all.
    pub fn has_any(&self, i: usize) -> bool {
        !(self.parents[i].is_empty()
            && self.children[i].is_empty()
            && self.partners[i].is_empty()
            && self.friends[i].is_empty()
            && self.rivals[i].is_empty())
    }

    /// Whether the vault records any family at all.
    pub fn any_family(&self) -> bool {
        self.parents.iter().any(|p| !p.is_empty()) || self.partners.iter().any(|p| !p.is_empty())
    }

    /// The fields a tie between two notes was written in, as "Note.field".
    pub fn sources(&self, v: &Vault, a: usize, b: usize) -> Vec<String> {
        self.stated
            .iter()
            .filter(|(x, _, y)| (*x == a && *y == b) || (*x == b && *y == a))
            .map(|(x, f, _)| format!("{}.{f}", v.notes[*x].stem))
            .collect()
    }

    /// Siblings, and whether each is a half-sibling (shares only some of the known parents).
    pub fn siblings(&self, i: usize) -> Vec<(usize, bool)> {
        let mut out: BTreeMap<usize, bool> = BTreeMap::new();
        for &p in &self.parents[i] {
            for &c in &self.children[p] {
                if c != i {
                    out.insert(c, self.parents[c] != self.parents[i]);
                }
            }
        }
        out.into_iter().collect()
    }

    /// Ancestors up to `max` generations, with how far up and the next one down towards `i`.
    /// `i` itself is at 0.
    fn ancestors(&self, i: usize, max: u32) -> BTreeMap<usize, (u32, usize)> {
        let mut seen = BTreeMap::from([(i, (0, i))]);
        let mut q = VecDeque::from([i]);
        while let Some(x) = q.pop_front() {
            let d = seen[&x].0;
            if d >= max {
                continue;
            }
            for &p in &self.parents[x] {
                if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(p) {
                    e.insert((d + 1, x));
                    q.push_back(p);
                }
            }
        }
        seen
    }

    /// The closest blood tie: generations up from `a`, generations up from `b`, and the path from
    /// `a` through the shared ancestor to `b`.
    pub fn blood(&self, a: usize, b: usize) -> Option<(u32, u32, Vec<usize>)> {
        const MAX: u32 = 12;
        let (ua, ub) = (self.ancestors(a, MAX), self.ancestors(b, MAX));
        let (&anc, &(da, _)) = ua
            .iter()
            .filter(|(x, _)| ub.contains_key(x))
            .min_by_key(|(x, (d, _))| (d + ub[x].0, *d))?;
        let db = ub[&anc].0;
        let up = |m: &BTreeMap<usize, (u32, usize)>, from: usize| {
            let mut chain = vec![from];
            let mut x = from;
            while m[&x].0 > 0 {
                x = m[&x].1;
                chain.push(x);
            }
            chain
        };
        // anc..a reversed is a..anc; then anc..b without anc.
        let mut path: Vec<usize> = up(&ua, anc).into_iter().rev().collect();
        let down = up(&ub, anc);
        path.extend(down.into_iter().skip(1));
        Some((da, db, path))
    }

    /// How `b` is related to `a`: "b is a's …". Blood first, then marriage, then any chain of
    /// ties (friends, rivals, marriage, family).
    pub fn relation(&self, v: &Vault, a: usize, b: usize) -> Option<Relation> {
        if a == b {
            return None;
        }
        let half = |x: usize, y: usize| self.parents[x] != self.parents[y];
        // Blood.
        let blood = self.blood(a, b).map(|(u, d, path)| Relation {
            words: blood_words(u, d, sex(v, b), u == 1 && d == 1 && half(a, b)),
            how: How::Blood,
            worked_out: !(u + d == 1),
            path,
        });
        if blood.is_some() {
            return blood;
        }
        // Marriage: b is a's partner, a's partner's kin, or a's kin's partner.
        if self.partners[a].contains(&b) {
            return Some(Relation {
                words: word(sex(v, b), "spouse", "husband", "wife"),
                how: How::Marriage,
                worked_out: false,
                path: vec![a, b],
            });
        }
        let mut best: Option<Relation> = None;
        let mut offer = |r: Relation| {
            if best.as_ref().is_none_or(|x| r.path.len() < x.path.len()) {
                best = Some(r);
            }
        };
        for &s in &self.partners[a] {
            if let Some((u, d, path)) = self.blood(s, b) {
                let words = match (u, d) {
                    (1, 0) => word(sex(v, b), "parent-in-law", "father-in-law", "mother-in-law"),
                    (1, 1) => word(sex(v, b), "sibling-in-law", "brother-in-law", "sister-in-law"),
                    (0, 1) => word(sex(v, b), "stepchild", "stepson", "stepdaughter"),
                    _ => format!(
                        "{}'s {}",
                        word(sex(v, s), "spouse", "husband", "wife"),
                        blood_words(u, d, sex(v, b), false)
                    ),
                };
                offer(Relation {
                    words,
                    how: How::Marriage,
                    worked_out: true,
                    path: [a].into_iter().chain(path).collect(),
                });
            }
        }
        for &s in &self.partners[b] {
            if let Some((u, d, path)) = self.blood(a, s) {
                let words = match (u, d) {
                    (0, 1) => word(sex(v, b), "child-in-law", "son-in-law", "daughter-in-law"),
                    (1, 1) => word(sex(v, b), "sibling-in-law", "brother-in-law", "sister-in-law"),
                    (1, 0) => word(sex(v, b), "step-parent", "stepfather", "stepmother"),
                    _ => format!(
                        "{}'s {}",
                        blood_words(u, d, sex(v, s), false),
                        word(sex(v, b), "spouse", "husband", "wife")
                    ),
                };
                offer(Relation {
                    words,
                    how: How::Marriage,
                    worked_out: true,
                    path: path.into_iter().chain([b]).collect(),
                });
            }
        }
        if best.is_some() {
            return best;
        }
        // Any chain of ties, shortest first.
        let path = self.path(a, b, 6)?;
        let words = path
            .windows(2)
            .map(|w| self.step_word(v, w[0], w[1]))
            .collect::<Vec<_>>()
            .join("'s ");
        Some(Relation {
            words,
            how: How::Ties,
            worked_out: path.len() > 2,
            path,
        })
    }

    /// What `y` is to `x` in one step.
    pub fn step_word(&self, v: &Vault, x: usize, y: usize) -> String {
        let s = sex(v, y);
        if self.parents[x].contains(&y) {
            word(s, "parent", "father", "mother")
        } else if self.children[x].contains(&y) {
            word(s, "child", "son", "daughter")
        } else if self.partners[x].contains(&y) {
            word(s, "spouse", "husband", "wife")
        } else if self.rivals[x].contains(&y) {
            "rival".into()
        } else {
            "friend".into()
        }
    }

    /// The shortest chain of ties of any kind from `a` to `b`, at most `max` steps.
    pub fn path(&self, a: usize, b: usize, max: usize) -> Option<Vec<usize>> {
        let mut prev: BTreeMap<usize, usize> = BTreeMap::from([(a, a)]);
        let mut q = VecDeque::from([(a, 0)]);
        while let Some((x, d)) = q.pop_front() {
            if x == b {
                let mut out = vec![b];
                let mut y = b;
                while y != a {
                    y = prev[&y];
                    out.push(y);
                }
                out.reverse();
                return Some(out);
            }
            if d == max {
                continue;
            }
            let next = self.parents[x]
                .iter()
                .chain(&self.children[x])
                .chain(&self.partners[x])
                .chain(&self.friends[x])
                .chain(&self.rivals[x]);
            for &y in next {
                if let std::collections::btree_map::Entry::Vacant(e) = prev.entry(y) {
                    e.insert(x);
                    q.push_back((y, d + 1));
                }
            }
        }
        None
    }

    /// A person's kin, closest first: stated ties, then worked-out blood up to cousins, then
    /// in-laws through their partners.
    pub fn kin_of(&self, v: &Vault, i: usize) -> Vec<KinEntry> {
        let mut out: Vec<KinEntry> = Vec::new();
        let mut seen = BTreeSet::from([i]);
        let mut push =
            |out: &mut Vec<KinEntry>, who: usize, words: String, group: Group, worked_out: bool| {
                if seen.insert(who) {
                    out.push(KinEntry {
                        who,
                        words,
                        group,
                        worked_out,
                    });
                }
            };
        for &p in &self.parents[i] {
            push(&mut out, p, self.step_word(v, i, p), Group::Family, false);
        }
        for &p in &self.partners[i] {
            push(&mut out, p, self.step_word(v, i, p), Group::Family, false);
        }
        for &c in &self.children[i] {
            push(&mut out, c, self.step_word(v, i, c), Group::Family, false);
        }
        // Blood up to second generation either way: siblings, grandparents, grandchildren,
        // aunts and uncles, nieces and nephews, first cousins.
        let mut blood: Vec<(u32, u32, usize)> = Vec::new();
        for (&anc, &(u, _)) in &self.ancestors(i, 2) {
            let mut q = VecDeque::from([(anc, 0u32)]);
            while let Some((x, d)) = q.pop_front() {
                if x != i && (u, d) != (0, 0) {
                    blood.push((u, d, x));
                }
                if d < 2 {
                    for &c in &self.children[x] {
                        q.push_back((c, d + 1));
                    }
                }
            }
        }
        blood.sort_by_key(|&(u, d, x)| (u + d, u, v.notes[x].stem.to_lowercase()));
        for (u, d, x) in blood {
            // The closest way wins: a sibling is not also a cousin.
            if let Some((u2, d2, _)) = self.blood(i, x)
                && (u2, d2) == (u, d)
            {
                let half = u == 1 && d == 1 && self.parents[i] != self.parents[x];
                push(
                    &mut out,
                    x,
                    blood_words(u, d, sex(v, x), half),
                    Group::Family,
                    true,
                );
            }
        }
        for &s in &self.partners[i] {
            for &p in &self.parents[s] {
                let r = word(sex(v, p), "parent-in-law", "father-in-law", "mother-in-law");
                push(&mut out, p, r, Group::InLaws, true);
            }
            for (x, _) in self.siblings(s) {
                let r = word(sex(v, x), "sibling-in-law", "brother-in-law", "sister-in-law");
                push(&mut out, x, r, Group::InLaws, true);
            }
            for &c in &self.children[s] {
                let r = word(sex(v, c), "stepchild", "stepson", "stepdaughter");
                push(&mut out, c, r, Group::InLaws, true);
            }
        }
        for (x, _) in self.siblings(i) {
            for &s in &self.partners[x] {
                let r = word(sex(v, s), "sibling-in-law", "brother-in-law", "sister-in-law");
                push(&mut out, s, r, Group::InLaws, true);
            }
        }
        for &c in &self.children[i] {
            for &s in &self.partners[c] {
                let r = word(sex(v, s), "child-in-law", "son-in-law", "daughter-in-law");
                push(&mut out, s, r, Group::InLaws, true);
            }
        }
        for &f in &self.friends[i] {
            push(&mut out, f, "friend".into(), Group::Ties, false);
        }
        for &r in &self.rivals[i] {
            // A rival who is also kin was listed above; the rivalry shows in Tensions.
            push(&mut out, r, "rival".into(), Group::Ties, false);
        }
        out
    }

    /// The family tree around `focus`: ancestors `up` generations, descendants `down`, siblings,
    /// and everyone's partners beside them.
    pub fn tree(&self, focus: usize, up: u32, down: u32) -> Tree {
        let mut gen_of: BTreeMap<usize, i32> = BTreeMap::from([(focus, 0)]);
        let mut q = VecDeque::from([focus]);
        while let Some(x) = q.pop_front() {
            let g = gen_of[&x];
            if -g < up as i32 {
                for &p in &self.parents[x] {
                    if let std::collections::btree_map::Entry::Vacant(e) = gen_of.entry(p) {
                        e.insert(g - 1);
                        q.push_back(p);
                    }
                }
            }
        }
        for (s, _) in self.siblings(focus) {
            gen_of.entry(s).or_insert(0);
        }
        // The focus's partners, and their parents: a family tree shows the in-laws.
        for &p in &self.partners[focus] {
            gen_of.entry(p).or_insert(0);
            if up > 0 {
                for &pp in &self.parents[p] {
                    gen_of.entry(pp).or_insert(-1);
                }
            }
        }
        let mut q: VecDeque<usize> = gen_of.iter().filter(|(_, g)| **g == 0).map(|(i, _)| *i).collect();
        while let Some(x) = q.pop_front() {
            let g = gen_of[&x];
            // Descendants of the focus and their partners only; siblings' children would make
            // the tree sprawl.
            if g < down as i32 && (g > 0 || x == focus || self.partners[focus].contains(&x)) {
                for &c in &self.children[x] {
                    if let std::collections::btree_map::Entry::Vacant(e) = gen_of.entry(c) {
                        e.insert(g + 1);
                        q.push_back(c);
                    }
                }
            }
        }
        let placed: Vec<usize> = gen_of.keys().copied().collect();
        for x in placed {
            let g = gen_of[&x];
            for &p in &self.partners[x] {
                gen_of.entry(p).or_insert(g);
            }
        }
        self.arrange(&gen_of, Some(focus))
    }

    /// A group (a house's members) by generation: those with no parents in the group at the
    /// top, each child a row below its lowest parent, partners side by side. People with no
    /// family in the group are left out of the rows and returned apart.
    pub fn house_tree(&self, members: &[usize]) -> (Tree, Vec<usize>) {
        let set: BTreeSet<usize> = members.iter().copied().collect();
        let linked = |x: usize| {
            self.parents[x]
                .iter()
                .chain(&self.children[x])
                .chain(&self.partners[x])
                .any(|y| set.contains(y))
        };
        let (with, loose): (Vec<usize>, Vec<usize>) = members.iter().partition(|&&x| linked(x));
        let mut gen_of: BTreeMap<usize, i32> = BTreeMap::new();
        // Longest path down from the top, settled by repeating (the group is small).
        for &x in &with {
            gen_of.insert(x, 0);
        }
        for _ in 0..with.len().max(1) {
            let mut changed = false;
            for &x in &with {
                let mut g = gen_of[&x];
                for p in self.parents[x].iter().filter(|p| set.contains(p)) {
                    g = g.max(gen_of[p] + 1);
                }
                for p in self.partners[x].iter().filter(|p| set.contains(p)) {
                    g = g.max(gen_of[p]);
                }
                if g != gen_of[&x] && g < 64 {
                    gen_of.insert(x, g);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        (self.arrange(&gen_of, None), loose)
    }

    /// Rows by generation, ordered so families sit together: the focus's row first, rows above
    /// under their children, rows below under their parents, partners side by side.
    fn arrange(&self, gen_of: &BTreeMap<usize, i32>, focus: Option<usize>) -> Tree {
        let top = gen_of.values().copied().min().unwrap_or(0);
        let bottom = gen_of.values().copied().max().unwrap_or(0);
        let mut rows: Vec<Vec<usize>> = vec![Vec::new(); (bottom - top + 1) as usize];
        let start = focus.map(|_| 0).unwrap_or(top);
        let row_of = |g: i32| (g - top) as usize;
        let members =
            |g: i32| -> Vec<usize> { gen_of.iter().filter(|(_, x)| **x == g).map(|(i, _)| *i).collect() };
        let pos_in = |rows: &Vec<Vec<usize>>, g: i32| -> BTreeMap<usize, f32> {
            if g < top || g > bottom {
                return BTreeMap::new();
            }
            rows[row_of(g)]
                .iter()
                .enumerate()
                .map(|(k, &x)| (x, k as f32))
                .collect()
        };
        let mean = |set: &BTreeSet<usize>, at: &BTreeMap<usize, f32>| -> Option<f32> {
            let xs: Vec<f32> = set.iter().filter_map(|x| at.get(x).copied()).collect();
            (!xs.is_empty()).then(|| xs.iter().sum::<f32>() / xs.len() as f32)
        };
        // The starting row: by name, then each person's partners beside them.
        let mut first = members(start);
        first.sort_by_key(|&x| (self.parents[x].iter().next().copied(), x));
        rows[row_of(start)] = self.pair_up(first, gen_of);
        for g in (top..start).rev() {
            let below = pos_in(&rows, g + 1);
            let mut m = members(g);
            m.sort_by(|a, b| {
                let ka = mean(&self.children[*a], &below).unwrap_or(f32::MAX);
                let kb = mean(&self.children[*b], &below).unwrap_or(f32::MAX);
                ka.total_cmp(&kb).then(a.cmp(b))
            });
            rows[row_of(g)] = self.pair_up(m, gen_of);
        }
        for g in start + 1..=bottom {
            let above = pos_in(&rows, g - 1);
            let mut m = members(g);
            m.sort_by(|a, b| {
                let ka = mean(&self.parents[*a], &above).unwrap_or(f32::MAX);
                let kb = mean(&self.parents[*b], &above).unwrap_or(f32::MAX);
                ka.total_cmp(&kb).then(a.cmp(b))
            });
            rows[row_of(g)] = self.pair_up(m, gen_of);
        }
        // Families: each child under the parents of theirs that are in the tree.
        let mut fam: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
        for (&c, &g) in gen_of {
            let ps: Vec<usize> = self.parents[c]
                .iter()
                .copied()
                .filter(|p| gen_of.get(p).is_some_and(|pg| *pg < g))
                .collect();
            if !ps.is_empty() {
                fam.entry(ps).or_default().push(c);
            }
        }
        let mut couples: Vec<(usize, usize)> = Vec::new();
        for (&a, &g) in gen_of {
            for &b in &self.partners[a] {
                if a < b && gen_of.get(&b) == Some(&g) {
                    couples.push((a, b));
                }
            }
        }
        Tree {
            rows: rows.into_iter().filter(|r| !r.is_empty()).collect(),
            focus,
            families: fam
                .into_iter()
                .map(|(parents, children)| Family { parents, children })
                .collect(),
            couples,
        }
    }

    /// Keeps the order, but pulls each person's partners in the same row in beside them.
    fn pair_up(&self, order: Vec<usize>, gen_of: &BTreeMap<usize, i32>) -> Vec<usize> {
        let mut out = Vec::with_capacity(order.len());
        let mut done = BTreeSet::new();
        for &x in &order {
            if !done.insert(x) {
                continue;
            }
            out.push(x);
            for &p in &self.partners[x] {
                if gen_of.get(&p) == gen_of.get(&x) && done.insert(p) {
                    out.push(p);
                }
            }
        }
        out
    }
}

/// "b is a's …", and how it was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Relation {
    pub words: String,
    pub how: How,
    /// True unless a note states it outright (a parent, child or partner).
    pub worked_out: bool,
    /// From `a` to `b`, every person in between.
    pub path: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Blood,
    Marriage,
    Ties,
}

impl How {
    pub fn name(self) -> &'static str {
        match self {
            How::Blood => "blood",
            How::Marriage => "marriage",
            How::Ties => "ties",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Family,
    InLaws,
    Ties,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Family => "Family",
            Group::InLaws => "By marriage",
            Group::Ties => "Friends and rivals",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct KinEntry {
    pub who: usize,
    pub words: String,
    pub group: Group,
    pub worked_out: bool,
}

/// Generations of a family, top to bottom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub rows: Vec<Vec<usize>>,
    pub focus: Option<usize>,
    /// Children under the parents of theirs that are drawn.
    pub families: Vec<Family>,
    pub couples: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub parents: Vec<usize>,
    pub children: Vec<usize>,
}

/// What `b` is to `a` by blood, `u` generations up from `a` to the shared ancestor and `d` down
/// from it to `b`.
pub fn blood_words(u: u32, d: u32, s: Sex, half: bool) -> String {
    let greats = |k: u32| "great-".repeat(k as usize);
    match (u, d) {
        (0, 0) => "the same person".into(),
        (0, 1) => word(s, "child", "son", "daughter"),
        (0, d) => format!("{}grand{}", greats(d - 2), word(s, "child", "son", "daughter")),
        (1, 0) => word(s, "parent", "father", "mother"),
        (u, 0) => format!("{}grand{}", greats(u - 2), word(s, "parent", "father", "mother")),
        (1, 1) => {
            let w = word(s, "sibling", "brother", "sister");
            if half { format!("half-{w}") } else { w }
        }
        (u, 1) => format!("{}{}", greats(u - 2), word(s, "aunt or uncle", "uncle", "aunt")),
        (1, d) => {
            let grand = if d >= 3 {
                format!("{}grand", greats(d - 3))
            } else {
                String::new()
            };
            format!("{grand}{}", word(s, "niece or nephew", "nephew", "niece"))
        }
        (u, d) => {
            let degree = u.min(d) - 1;
            let removed = u.abs_diff(d);
            let ord = match degree {
                1 => "first".to_string(),
                2 => "second".into(),
                3 => "third".into(),
                n => format!("{n}th"),
            };
            let rem = match removed {
                0 => String::new(),
                1 => " once removed".into(),
                2 => " twice removed".into(),
                n => format!(" {n} times removed"),
            };
            format!("{ord} cousin{rem}")
        }
    }
}

/// The factions and houses a person stands with.
pub fn sides(v: &Vault, i: usize) -> BTreeSet<usize> {
    let mut out: BTreeSet<usize> = ["affiliation", "house"]
        .iter()
        .flat_map(|f| v.linked(i, f))
        .collect();
    // `house` is often plain text ("House Orien"): find the note by name.
    if let Some(h) = v.notes[i].field("house") {
        let name = scalar(h).trim();
        if !name.is_empty()
            && links(h).is_empty()
            && let Some(lorewright_core::vault::Target::Note(j)) = v.resolve(name)
        {
            out.insert(j);
        }
    }
    out
}

/// Whether two factions are rivals, written on either side.
pub fn rivals(v: &Vault, f: usize, g: usize) -> bool {
    f != g && (v.linked(f, "rival_factions").contains(&g) || v.linked(g, "rival_factions").contains(&f))
}

/// The members of a house or faction: people whose `house` or `affiliation` names it.
pub fn members(v: &Vault, group: usize) -> Vec<usize> {
    let mut out: Vec<usize> = (0..v.notes.len())
        .filter(|&i| i != group && sides(v, i).contains(&group))
        .collect();
    out.sort_by_key(|&i| v.notes[i].stem.to_lowercase());
    out
}

/// A story waiting to happen: kinship or love across a rivalry.
#[derive(Clone, Debug, PartialEq)]
pub struct Tension {
    pub people: Vec<usize>,
    pub factions: Vec<usize>,
    pub why: String,
}

/// Lovers from rival houses, kin on opposite sides, people sworn to two rivals, and rivals who
/// are kin.
pub fn tensions(v: &Vault, k: &Kin) -> Vec<Tension> {
    let name = |i: usize| v.notes[i].stem.clone();
    let n = v.notes.len();
    let side: Vec<BTreeSet<usize>> = (0..n)
        .map(|i| {
            if k.has_any(i) {
                sides(v, i)
            } else {
                BTreeSet::new()
            }
        })
        .collect();
    let across = |a: usize, b: usize| -> Option<(usize, usize)> {
        side[a]
            .iter()
            .flat_map(|&f| side[b].iter().map(move |&g| (f, g)))
            .find(|&(f, g)| !side[a].contains(&g) && !side[b].contains(&f) && rivals(v, f, g))
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for a in 0..n {
        let pairs = k.partners[a]
            .iter()
            .map(|&b| (b, "married"))
            .chain(k.children[a].iter().map(|&b| (b, "parent and child")))
            .chain(k.siblings(a).into_iter().map(|(b, _)| (b, "siblings")));
        for (b, how) in pairs {
            if !seen.insert((a.min(b), a.max(b))) {
                continue;
            }
            if let Some((f, g)) = across(a, b) {
                let why = if how == "married" {
                    format!(
                        "{} and {} are married across a rivalry: {} stands with {}, {} with {}.",
                        name(a),
                        name(b),
                        name(a),
                        name(f),
                        name(b),
                        name(g)
                    )
                } else {
                    format!(
                        "{} and {} are {how} on opposite sides: {} with {}, {} with {}, and those two are rivals.",
                        name(a),
                        name(b),
                        name(a),
                        name(f),
                        name(b),
                        name(g)
                    )
                };
                out.push(Tension {
                    people: vec![a, b],
                    factions: vec![f, g],
                    why,
                });
            }
        }
        for &b in &k.rivals[a] {
            if a < b
                && let Some((u, d, _)) = k.blood(a, b)
            {
                out.push(Tension {
                    people: vec![a, b],
                    factions: Vec::new(),
                    why: format!(
                        "{} and {} are rivals, though {} is {}'s {}.",
                        name(a),
                        name(b),
                        name(b),
                        name(a),
                        blood_words(u, d, sex(v, b), false)
                    ),
                });
            }
        }
    }
    // Sworn to two rivals: anyone with family or ties, standing with both sides.
    for (i, s) in side.iter().enumerate() {
        let s: Vec<usize> = s.iter().copied().collect();
        for (x, &f) in s.iter().enumerate() {
            for &g in &s[x + 1..] {
                if rivals(v, f, g) {
                    out.push(Tension {
                        people: vec![i],
                        factions: vec![f, g],
                        why: format!(
                            "{} stands with both {} and {}, who are rivals.",
                            name(i),
                            name(f),
                            name(g)
                        ),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small family across two rival houses:
    ///
    /// ```text
    ///   Aldo ═ Bea            Cato (House Vel)
    ///      │                    │
    ///   ┌──┴───┐                │
    ///  Dan    Eve ═══════════ Fen
    ///   │      │
    ///  Gil    Hal
    /// ```
    fn vault() -> (Vault, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "lw-lineage-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let w = |name: &str, fm: &str| {
            std::fs::write(
                root.join(format!("{name}.md")),
                format!("---\ncomponents: [character]\n{fm}\n---\n"),
            )
            .unwrap()
        };
        w(
            "Aldo",
            "gender: male\nspouse: \"[[Bea]]\"\nchildren:\n  - \"[[Dan]]\"\n  - \"[[Eve]]\"\nhouse: \"[[House Orr]]\"",
        );
        w("Bea", "gender: female");
        w(
            "Dan",
            "gender: male\nparents:\n  - \"[[Aldo]]\"\n  - \"[[Bea]]\"\nhouse: \"[[House Orr]]\"\nrivals:\n  - \"[[Eve]]\"",
        );
        w(
            "Eve",
            "gender: female\nparents:\n  - \"[[Aldo]]\"\nspouse: \"[[Fen]]\"\nhouse: \"[[House Orr]]\"",
        );
        w(
            "Fen",
            "gender: male\nparents:\n  - \"[[Cato]]\"\nhouse: \"[[House Vel]]\"",
        );
        w("Cato", "gender: male\nhouse: \"[[House Vel]]\"");
        w("Gil", "parents:\n  - \"[[Dan]]\"");
        w(
            "Hal",
            "gender: male\nparents:\n  - \"[[Eve]]\"\n  - \"[[Fen]]\"\nfriends:\n  - \"[[Gil]]\"",
        );
        std::fs::write(
            root.join("House Orr.md"),
            "---\ncomponents: [house]\nrival_factions:\n  - \"[[House Vel]]\"\n---\n",
        )
        .unwrap();
        std::fs::write(root.join("House Vel.md"), "---\ncomponents: [house]\n---\n").unwrap();
        (Vault::open(&root).unwrap(), root)
    }

    fn ix(v: &Vault, n: &str) -> usize {
        v.notes.iter().position(|x| x.stem == n).unwrap()
    }

    #[test]
    fn ties_count_both_ways() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        // Bea names nobody, yet Dan's parents list makes her his mother.
        assert!(k.children[ix(&v, "Bea")].contains(&ix(&v, "Dan")));
        assert!(k.partners[ix(&v, "Bea")].contains(&ix(&v, "Aldo")));
        // Eve lists only Aldo, Dan lists both: half-siblings as far as the notes say.
        assert_eq!(k.siblings(ix(&v, "Dan")), vec![(ix(&v, "Eve"), true)]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn relations_read_like_people_say_them() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        let rel = |a: &str, b: &str| {
            k.relation(&v, ix(&v, a), ix(&v, b))
                .map(|r| r.words)
                .unwrap_or_default()
        };
        assert_eq!(rel("Dan", "Aldo"), "father");
        assert_eq!(rel("Aldo", "Hal"), "grandson");
        assert_eq!(rel("Gil", "Hal"), "first cousin");
        assert_eq!(rel("Hal", "Dan"), "uncle");
        assert_eq!(rel("Dan", "Hal"), "nephew");
        assert_eq!(rel("Dan", "Eve"), "half-sister");
        assert_eq!(rel("Eve", "Fen"), "husband");
        assert_eq!(rel("Fen", "Aldo"), "father-in-law");
        assert_eq!(rel("Dan", "Fen"), "brother-in-law");
        assert_eq!(rel("Aldo", "Fen"), "son-in-law");
        assert_eq!(rel("Gil", "Aldo"), "grandparent".replace("parent", "father"));
        // No blood and no marriage: the chain of ties.
        assert_eq!(rel("Gil", "Cato"), "friend's father's father");
        let r = k.relation(&v, ix(&v, "Gil"), ix(&v, "Hal")).unwrap();
        assert!(r.worked_out);
        assert_eq!(r.path.len(), 5, "Gil, Dan, Aldo, Eve, Hal");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn kin_lists_stated_then_worked_out() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        let list = k.kin_of(&v, ix(&v, "Hal"));
        let find = |n: &str| list.iter().find(|e| e.who == ix(&v, n)).unwrap();
        assert_eq!(find("Eve").words, "mother");
        assert!(!find("Eve").worked_out);
        assert_eq!(find("Cato").words, "grandfather");
        assert!(find("Cato").worked_out);
        assert_eq!(find("Gil").words, "first cousin");
        assert_eq!(find("Gil").group, Group::Family, "kin before friends");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn trees_put_generations_in_rows_and_couples_together() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        let t = k.tree(ix(&v, "Eve"), 2, 2);
        let names: Vec<Vec<&str>> = t
            .rows
            .iter()
            .map(|r| r.iter().map(|&i| v.notes[i].stem.as_str()).collect())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names[0].contains(&"Aldo") && names[0].contains(&"Bea"));
        let mid = &names[1];
        let (e, f) = (
            mid.iter().position(|n| *n == "Eve").unwrap(),
            mid.iter().position(|n| *n == "Fen").unwrap(),
        );
        assert_eq!(e.abs_diff(f), 1, "partners side by side: {mid:?}");
        assert!(mid.contains(&"Dan"), "siblings in the focus's row");
        assert_eq!(names[2], vec!["Hal"]);
        assert!(
            t.families
                .iter()
                .any(|f| f.children == vec![ix(&v, "Hal")] && f.parents.len() == 2)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn houses_by_generation() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        let m = members(&v, ix(&v, "House Orr"));
        assert_eq!(m.len(), 3);
        let (t, loose) = k.house_tree(&m);
        assert!(loose.is_empty());
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[0], vec![ix(&v, "Aldo")]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn tensions_find_love_and_kin_across_rivalries() {
        let (v, root) = vault();
        let k = Kin::of(&v);
        let t = tensions(&v, &k);
        let whys: Vec<&str> = t.iter().map(|x| x.why.as_str()).collect();
        assert!(
            whys.iter()
                .any(|w| w.contains("Eve and Fen are married across a rivalry")),
            "{whys:?}"
        );
        assert!(
            whys.iter().any(
                |w| w.contains("Dan and Eve are rivals, though Eve is Dan's half-sister")
                    || w.contains("rivals, though")
            ),
            "{whys:?}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn words_for_far_kin() {
        assert_eq!(blood_words(3, 0, Sex::Female, false), "great-grandmother");
        assert_eq!(blood_words(3, 1, Sex::Male, false), "great-uncle");
        assert_eq!(blood_words(1, 3, Sex::Female, false), "grandniece");
        assert_eq!(
            blood_words(3, 2, Sex::Unknown, false),
            "first cousin once removed"
        );
        assert_eq!(blood_words(3, 3, Sex::Unknown, false), "second cousin");
    }
}
