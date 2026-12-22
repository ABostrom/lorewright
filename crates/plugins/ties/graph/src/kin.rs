//! Kinship: who is whose parent, child and partner (read from a [`Graph`]'s links, either side of a
//! pair), held as sets for fast walking, and everything worked out from them: siblings, cousins,
//! in-laws, step-kin, and how two people are related in words ("stepdaughter", "great-aunt",
//! "first cousin once removed"). The CLI's `relation` and the Lineage plugin's Family panel both
//! read their kinship from here.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::note::scalar;
use lorewright_core::vault::Vault;

use crate::graph::{CHILDREN, Graph, PARENTS, PARTNERS};

/// Who is whose parent and partner, both ways, for the whole vault.
#[derive(Default)]
pub struct Family {
    parents: Vec<BTreeSet<usize>>,
    children: Vec<BTreeSet<usize>>,
    partners: Vec<BTreeSet<usize>>,
    /// Ties known only from a secret (see [`Family::add_secret`]), as (lower, higher) note pairs.
    secret: BTreeSet<(usize, usize)>,
}

/// How one person is related to the next, on a [`Family::path`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Parent,
    Child,
    Partner,
}

impl Step {
    pub fn word(self) -> &'static str {
        match self {
            Step::Parent => "parent",
            Step::Child => "child",
            Step::Partner => "partner",
        }
    }
}

impl Family {
    /// The whole vault's families, from the open frontmatter links.
    pub fn of(v: &Vault) -> Self {
        Self::from_graph(&Graph::build(v))
    }

    /// The families held in a [`Graph`]'s parent, child and partner links.
    pub fn from_graph(g: &Graph) -> Self {
        let n = g.vault.notes.len();
        let mut f = Family::none(n);
        for i in 0..n {
            f.parents[i].extend(g.parents(i));
            f.children[i].extend(g.children(i));
            f.partners[i].extend(g.partners(i));
        }
        f
    }

    /// No families yet, for a vault of `n` notes: add the ties one by one.
    pub fn none(n: usize) -> Self {
        Family {
            parents: vec![BTreeSet::new(); n],
            children: vec![BTreeSet::new(); n],
            partners: vec![BTreeSet::new(); n],
            secret: BTreeSet::new(),
        }
    }

    /// Add a parent; false when they were known already.
    pub fn add_parent(&mut self, child: usize, parent: usize) -> bool {
        self.children[parent].insert(child);
        self.parents[child].insert(parent)
    }

    /// Add two people as partners; false when they were known already.
    pub fn add_partners(&mut self, a: usize, b: usize) -> bool {
        self.partners[a].insert(b);
        self.partners[b].insert(a)
    }

    /// Add a tie known only from a secret (`parents:: [[X]]` inside a `[!truth]` callout): `i`'s
    /// `field` (one of [`PARENTS`], [`CHILDREN`] or [`PARTNERS`]) names `j`. It counts like any
    /// other tie, and is marked secret unless the open fields already state it.
    pub fn add_secret(&mut self, i: usize, field: &str, j: usize) {
        let new = if PARENTS.contains(&field) {
            self.add_parent(i, j)
        } else if CHILDREN.contains(&field) {
            self.add_parent(j, i)
        } else if PARTNERS.contains(&field) {
            self.add_partners(i, j)
        } else {
            return;
        };
        if new {
            self.secret.insert((i.min(j), i.max(j)));
        }
    }

    /// Is the tie between these two (a parent, child or partner link) a secret one?
    pub fn is_secret(&self, a: usize, b: usize) -> bool {
        self.secret.contains(&(a.min(b), a.max(b)))
    }

    /// Does the nearest way from `a` to `b` go through a secret tie? Their kinship is then itself
    /// a secret.
    pub fn secret_between(&self, a: usize, b: usize) -> bool {
        if self.secret.is_empty() {
            return false;
        }
        let Some(path) = self.path(a, b) else {
            return false;
        };
        let mut at = a;
        path.iter().any(|&(_, next)| {
            let s = self.is_secret(at, next);
            at = next;
            s
        })
    }

    /// How many notes it was worked out for.
    pub fn len(&self) -> usize {
        self.parents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parents.is_empty()
    }

    /// Anyone in a family at all.
    pub fn has_kin(&self, i: usize) -> bool {
        !(self.parents[i].is_empty() && self.children[i].is_empty() && self.partners[i].is_empty())
    }

    pub fn parents(&self, i: usize) -> &BTreeSet<usize> {
        &self.parents[i]
    }
    pub fn children(&self, i: usize) -> &BTreeSet<usize> {
        &self.children[i]
    }
    pub fn partners(&self, i: usize) -> &BTreeSet<usize> {
        &self.partners[i]
    }

    /// Siblings sharing every known parent, and half-siblings sharing some.
    pub fn siblings(&self, i: usize) -> (Vec<usize>, Vec<usize>) {
        let mine = &self.parents[i];
        let mut seen = BTreeSet::new();
        let (mut full, mut half) = (Vec::new(), Vec::new());
        for &p in mine {
            for &s in &self.children[p] {
                if s == i || !seen.insert(s) {
                    continue;
                }
                if self.parents[s] == *mine {
                    full.push(s);
                } else {
                    half.push(s);
                }
            }
        }
        (full, half)
    }

    /// Everyone `steps` generations up (`up`) or down, nearest first.
    pub fn generation(&self, i: usize, steps: usize, up: bool) -> BTreeSet<usize> {
        let mut now = BTreeSet::from([i]);
        for _ in 0..steps {
            now = now
                .iter()
                .flat_map(|&j| if up { &self.parents[j] } else { &self.children[j] })
                .copied()
                .collect();
        }
        now
    }

    /// Every ancestor with how many generations up it is (nearest count wins).
    fn ancestors(&self, i: usize) -> BTreeMap<usize, usize> {
        let mut out = BTreeMap::from([(i, 0)]);
        let mut queue = VecDeque::from([i]);
        while let Some(j) = queue.pop_front() {
            let d = out[&j];
            for &p in &self.parents[j] {
                if let std::collections::btree_map::Entry::Vacant(e) = out.entry(p) {
                    e.insert(d + 1);
                    queue.push_back(p);
                }
            }
        }
        out
    }

    /// The nearest common ancestor of two people: (it, generations up from `a`, from `b`).
    pub fn common_ancestor(&self, a: usize, b: usize) -> Option<(usize, usize, usize)> {
        let up_a = self.ancestors(a);
        let up_b = self.ancestors(b);
        up_a.iter()
            .filter_map(|(&k, &da)| up_b.get(&k).map(|&db| (k, da, db)))
            .min_by_key(|&(k, da, db)| (da + db, da.max(db), k))
    }

    /// The shortest chain of parent, child and partner steps from `a` to `b`.
    pub fn path(&self, a: usize, b: usize) -> Option<Vec<(Step, usize)>> {
        let mut prev: BTreeMap<usize, (usize, Step)> = BTreeMap::new();
        let mut queue = VecDeque::from([a]);
        let mut seen = BTreeSet::from([a]);
        while let Some(j) = queue.pop_front() {
            if j == b {
                let mut out = Vec::new();
                let mut at = b;
                while at != a {
                    let (from, step) = prev[&at];
                    out.push((step, at));
                    at = from;
                }
                out.reverse();
                return Some(out);
            }
            let next = self.parents[j]
                .iter()
                .map(|&k| (k, Step::Parent))
                .chain(self.children[j].iter().map(|&k| (k, Step::Child)))
                .chain(self.partners[j].iter().map(|&k| (k, Step::Partner)));
            for (k, step) in next {
                if seen.insert(k) {
                    prev.insert(k, (j, step));
                    queue.push_back(k);
                }
            }
        }
        None
    }

    /// What `b` is to `a`, in words ("first cousin once removed"), by blood or by one partner.
    pub fn relation(&self, v: &Vault, a: usize, b: usize) -> Option<String> {
        if a == b {
            return Some("the same person".into());
        }
        if self.partners[a].contains(&b) {
            return Some(gendered(v, b, "partner", "husband", "wife"));
        }
        if let Some((_, up, down)) = self.common_ancestor(a, b) {
            let half = up >= 1 && down >= 1 && {
                // Half kin share one parent of the common line, not both.
                let pa = self.line_parents(a, up);
                let pb = self.line_parents(b, down);
                pa.intersection(&pb).count() == 1 && pa.len().max(pb.len()) > 1
            };
            let word = blood_word(v, b, up, down);
            return Some(if half { format!("half-{word}") } else { word });
        }
        if let Some(word) = self.in_law_or_step(v, a, b) {
            return Some(word);
        }
        // By marriage: one partner step at either end. Read as "b is a's ...".
        for &p in &self.partners[a] {
            if let Some((_, up, down)) = self.common_ancestor(p, b) {
                let partner = gendered(v, p, "partner", "husband", "wife");
                return Some(format!("{partner}'s {}", blood_word(v, b, up, down)));
            }
        }
        for &p in &self.partners[b] {
            if let Some((_, up, down)) = self.common_ancestor(a, p) {
                let role = gendered(v, b, "partner", "husband", "wife");
                return Some(format!("{} {}'s {role}", blood_word(v, p, up, down), stem(v, p)));
            }
        }
        None
    }

    /// The kin by marriage that have names of their own: in-laws (a partner's parents and
    /// siblings, a child's or sibling's partner) and step-kin (a partner's children, a parent's
    /// partner, that partner's children). Blood kin are worked out before this, so a half-sibling
    /// never reads as a stepsibling.
    fn in_law_or_step(&self, v: &Vault, a: usize, b: usize) -> Option<String> {
        let g = |plain: &str, man: &str, woman: &str| gendered(v, b, plain, man, woman);
        let is_sibling = |x: usize, y: usize| {
            let (full, half) = self.siblings(x);
            full.contains(&y) || half.contains(&y)
        };
        for &p in &self.partners[a] {
            if self.parents[p].contains(&b) {
                return Some(g("parent-in-law", "father-in-law", "mother-in-law"));
            }
            if self.children[p].contains(&b) && !self.children[a].contains(&b) {
                return Some(g("stepchild", "stepson", "stepdaughter"));
            }
            if is_sibling(p, b) {
                return Some(g("sibling-in-law", "brother-in-law", "sister-in-law"));
            }
        }
        if self.children[a].iter().any(|&c| self.partners[c].contains(&b)) {
            return Some(g("child-in-law", "son-in-law", "daughter-in-law"));
        }
        let (full, half) = self.siblings(a);
        if full.iter().chain(&half).any(|&s| self.partners[s].contains(&b)) {
            return Some(g("sibling-in-law", "brother-in-law", "sister-in-law"));
        }
        for &p in &self.parents[a] {
            if self.partners[p].contains(&b) && !self.parents[a].contains(&b) {
                return Some(g("step-parent", "stepfather", "stepmother"));
            }
            for &q in &self.partners[p] {
                if !self.parents[a].contains(&q) && self.children[q].contains(&b) {
                    return Some(g("stepsibling", "stepbrother", "stepsister"));
                }
            }
        }
        None
    }

    /// Everyone within `steps` parent, child or partner links of `i` (`i` itself included), with
    /// how many links away they are.
    pub fn near(&self, i: usize, steps: usize) -> BTreeMap<usize, usize> {
        let mut dist = BTreeMap::from([(i, 0usize)]);
        let mut queue = VecDeque::from([i]);
        while let Some(j) = queue.pop_front() {
            let d = dist[&j];
            if d == steps {
                continue;
            }
            for &k in self.parents[j]
                .iter()
                .chain(&self.children[j])
                .chain(&self.partners[j])
            {
                if let std::collections::btree_map::Entry::Vacant(e) = dist.entry(k) {
                    e.insert(d + 1);
                    queue.push_back(k);
                }
            }
        }
        dist
    }

    /// Everyone related to `i` by blood or marriage within `steps` parent, child or partner steps,
    /// with what they are to `i`, nearest first.
    pub fn kin_list(&self, v: &Vault, i: usize, steps: usize) -> Vec<(usize, String)> {
        let dist = self.near(i, steps);
        let mut out: Vec<(usize, usize, String)> = dist
            .into_iter()
            .filter(|&(k, _)| k != i)
            .filter_map(|(k, d)| self.relation(v, i, k).map(|w| (d, k, self.marked(i, k, w))))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(stem(v, a.1).cmp(stem(v, b.1))));
        out.into_iter().map(|(_, k, w)| (k, w)).collect()
    }

    /// `word`, with "(secret)" after it when the kinship runs through a secret tie.
    pub fn marked(&self, a: usize, b: usize, word: String) -> String {
        if self.secret_between(a, b) {
            format!("{word} (secret)")
        } else {
            word
        }
    }

    /// The parents through which a person reaches the generation `up` above (for half kin).
    fn line_parents(&self, i: usize, up: usize) -> BTreeSet<usize> {
        if up == 0 {
            return BTreeSet::new();
        }
        self.generation(i, up, true)
    }
}

fn stem(v: &Vault, i: usize) -> &str {
    &v.notes[i].stem
}

/// What a note's `gender` field says, if anything.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sex {
    Man,
    Woman,
    Unsaid,
}

fn sex(v: &Vault, i: usize) -> Sex {
    let g = v.notes[i]
        .field("gender")
        .map(|g| scalar(g).trim().to_lowercase())
        .unwrap_or_default();
    match g.as_str() {
        "male" | "man" | "m" => Sex::Man,
        "female" | "woman" | "f" => Sex::Woman,
        _ => Sex::Unsaid,
    }
}

/// The word for a man or a woman where the note says which, else the plain one.
fn gendered(v: &Vault, i: usize, plain: &str, man: &str, woman: &str) -> String {
    match sex(v, i) {
        Sex::Man => man.into(),
        Sex::Woman => woman.into(),
        Sex::Unsaid => plain.into(),
    }
}

fn greats(n: usize) -> String {
    "great-".repeat(n)
}

fn ordinal(n: usize) -> String {
    match n {
        1 => "first".into(),
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        n => format!("{n}th"),
    }
}

/// What `b` is to `a` when `b` is `down` generations below their common ancestor and `a` is `up`.
/// Gendered where `b`'s note says ("great-aunt"), else plain ("great-aunt or great-uncle").
pub fn blood_word(v: &Vault, b: usize, up: usize, down: usize) -> String {
    let s = sex(v, b);
    let g = |plain: &str, man: &str, woman: &str| gendered(v, b, plain, man, woman);
    // A pair of words ("aunt or uncle") takes its prefix on both.
    let pair = |pre: &str, woman: &str, man: &str| match s {
        Sex::Man => format!("{pre}{man}"),
        Sex::Woman => format!("{pre}{woman}"),
        Sex::Unsaid => format!("{pre}{woman} or {pre}{man}"),
    };
    match (up, down) {
        (0, 0) => "the same person".into(),
        (u, 0) => {
            let base = g("parent", "father", "mother");
            match u {
                1 => base,
                u => format!("{}grand{}", greats(u - 2), base),
            }
        }
        (0, d) => {
            let base = g("child", "son", "daughter");
            match d {
                1 => base,
                d => format!("{}grand{}", greats(d - 2), base),
            }
        }
        (1, 1) => g("sibling", "brother", "sister"),
        (u, 1) => pair(&greats(u - 2), "aunt", "uncle"),
        (1, d) => pair(&greats(d - 2), "niece", "nephew"),
        (u, d) => {
            let degree = u.min(d) - 1;
            let removed = u.abs_diff(d);
            let times = match removed {
                0 => String::new(),
                1 => " once removed".into(),
                2 => " twice removed".into(),
                r => format!(" {r} times removed"),
            };
            format!("{} cousin{times}", ordinal(degree))
        }
    }
}
