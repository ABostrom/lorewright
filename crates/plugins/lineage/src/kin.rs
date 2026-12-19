//! Kinship from the fields notes actually hold: `parents` and `children` (either side of the
//! pair is enough), and `spouse` / `partners`. Everything else (siblings, grandparents, cousins,
//! how two people are related) is worked out, never stored.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::note::scalar;
use lorewright_core::vault::Vault;

/// Fields that name a person's parents.
pub const PARENTS: &[&str] = &["parents", "father", "mother"];
/// Fields that name a person's children.
pub const CHILDREN: &[&str] = &["children"];
/// Fields that name a person's partners.
pub const PARTNERS: &[&str] = &["spouse", "partners"];

/// Who is whose parent and partner, both ways, for the whole vault.
#[derive(Default)]
pub struct Family {
    parents: Vec<BTreeSet<usize>>,
    children: Vec<BTreeSet<usize>>,
    partners: Vec<BTreeSet<usize>>,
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
    pub fn of(v: &Vault) -> Self {
        let n = v.notes.len();
        let mut f = Family {
            parents: vec![BTreeSet::new(); n],
            children: vec![BTreeSet::new(); n],
            partners: vec![BTreeSet::new(); n],
        };
        for i in 0..n {
            for field in PARENTS {
                for p in v.linked(i, field) {
                    if p != i {
                        f.parents[i].insert(p);
                        f.children[p].insert(i);
                    }
                }
            }
            for field in CHILDREN {
                for c in v.linked(i, field) {
                    if c != i {
                        f.children[i].insert(c);
                        f.parents[c].insert(i);
                    }
                }
            }
            for field in PARTNERS {
                for p in v.linked(i, field) {
                    if p != i {
                        f.partners[i].insert(p);
                        f.partners[p].insert(i);
                    }
                }
            }
        }
        f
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

/// The word for a man or a woman where the note says which, else the plain one.
fn gendered(v: &Vault, i: usize, plain: &str, man: &str, woman: &str) -> String {
    let g = v.notes[i]
        .field("gender")
        .map(|g| scalar(g).trim().to_lowercase())
        .unwrap_or_default();
    match g.as_str() {
        "male" | "man" | "m" => man.into(),
        "female" | "woman" | "f" => woman.into(),
        _ => plain.into(),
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

/// What `b` is to `a` when `b` is `down` generations below the common ancestor and `a` is `up`.
fn blood_word(v: &Vault, b: usize, up: usize, down: usize) -> String {
    let g = |plain: &str, man: &str, woman: &str| gendered(v, b, plain, man, woman);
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
        (u, 1) => {
            let base = g("parent's sibling", "uncle", "aunt");
            match u {
                2 => base,
                u => format!("{}{}", greats(u - 2), base),
            }
        }
        (1, d) => {
            let base = g("sibling's child", "nephew", "niece");
            match d {
                2 => base,
                d => format!("{}{}", greats(d - 2), base),
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A small family:
    ///
    /// ```text
    ///   Aldo + Bea          Cato
    ///      |    \\            |
    ///    Dara   Esk + Fen   Gil (Cato's, with Bea)
    ///      |          |
    ///    Hale        Ira
    /// ```
    fn family() -> (Vault, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("lw-kin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let notes = [
            (
                "Aldo",
                "gender: male\nspouse: \"[[Bea]]\"\nchildren:\n  - \"[[Dara]]\"\n  - \"[[Esk]]\"",
            ),
            ("Bea", "gender: female"),
            ("Cato", "gender: male"),
            (
                "Dara",
                "gender: female\nparents:\n  - \"[[Aldo]]\"\n  - \"[[Bea]]\"",
            ),
            ("Esk", "gender: male\nparents:\n  - \"[[Bea]]\""),
            ("Fen", "gender: female\nspouse: \"[[Esk]]\""),
            ("Gil", "parents:\n  - \"[[Cato]]\"\n  - \"[[Bea]]\""),
            ("Hale", "gender: male\nparents:\n  - \"[[Dara]]\""),
            (
                "Ira",
                "gender: female\nparents:\n  - \"[[Esk]]\"\n  - \"[[Fen]]\"",
            ),
        ];
        for (name, fm) in notes {
            std::fs::write(
                root.join(format!("{name}.md")),
                format!("---\ncomponents: [character]\n{fm}\n---\n"),
            )
            .unwrap();
        }
        (Vault::open(&root).unwrap(), root)
    }

    #[test]
    fn works_out_kin() {
        let (v, root) = family();
        let f = Family::of(&v);
        let ix = |n: &str| v.notes.iter().position(|x| x.stem == n).unwrap();
        let rel = |a: &str, b: &str| f.relation(&v, ix(a), ix(b)).unwrap_or_default();

        assert_eq!(
            f.parents(ix("Esk")).len(),
            2,
            "Aldo's children list counts for Esk"
        );
        let (full, half) = f.siblings(ix("Dara"));
        assert_eq!(full, [ix("Esk")]);
        assert_eq!(half, [ix("Gil")]);

        assert_eq!(rel("Dara", "Aldo"), "father");
        assert_eq!(rel("Hale", "Bea"), "grandmother");
        assert_eq!(rel("Aldo", "Hale"), "grandson");
        assert_eq!(rel("Dara", "Esk"), "brother");
        assert_eq!(rel("Dara", "Gil"), "half-sibling");
        assert_eq!(rel("Hale", "Esk"), "uncle");
        assert_eq!(rel("Esk", "Hale"), "nephew");
        assert_eq!(rel("Hale", "Ira"), "first cousin");
        assert_eq!(rel("Esk", "Fen"), "wife");
        assert_eq!(rel("Fen", "Hale"), "husband's nephew");
        assert_eq!(rel("Hale", "Fen"), "uncle Esk's wife");
        assert_eq!(rel("Hale", "Cato"), "");

        let path = f.path(ix("Hale"), ix("Fen")).unwrap();
        let words: Vec<(&str, &str)> = path
            .iter()
            .map(|(s, i)| (s.word(), v.notes[*i].stem.as_str()))
            .collect();
        assert_eq!(words.len(), 4, "{words:?}");
        assert_eq!(words.last().unwrap().1, "Fen");
        let _ = std::fs::remove_dir_all(root);
    }
}
