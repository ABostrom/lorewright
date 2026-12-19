//! The Family panel's kinship: the core's family links ([`lorewright_ties::graph::Graph`]: which
//! fields hold parents, children and partners, read either side of a pair) held as sets for fast
//! walking, plus the gendered words the panel shows ("stepdaughter", "great-aunt"). Everything
//! beyond the stored links (siblings, cousins, how two people are related) is worked out.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::note::scalar;
use lorewright_core::vault::Vault;

/// Who is whose parent and partner, both ways, for the whole vault.
#[derive(Default)]
pub struct Family {
    parents: Vec<BTreeSet<usize>>,
    children: Vec<BTreeSet<usize>>,
    partners: Vec<BTreeSet<usize>>,
    /// Ties known only from a secret truth (`parents:: [[X]]` in a `[!truth]` callout), as
    /// (lower, higher) note pairs. They count like any other tie, and are marked secret.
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
    pub fn of(v: &Vault) -> Self {
        let n = v.notes.len();
        let mut f = Family {
            parents: vec![BTreeSet::new(); n],
            children: vec![BTreeSet::new(); n],
            partners: vec![BTreeSet::new(); n],
            secret: BTreeSet::new(),
        };
        let g = lorewright_ties::graph::Graph::build(v);
        for i in 0..n {
            f.parents[i].extend(g.parents(i));
            f.children[i].extend(g.children(i));
            f.partners[i].extend(g.partners(i));
        }
        // Secret ties from the knowledge plugin's model: true, but kept from most eyes.
        use lorewright_ties::graph::{CHILDREN, PARENTS, PARTNERS};
        let fields: Vec<&str> = PARENTS
            .iter()
            .chain(&CHILDREN)
            .chain(&PARTNERS)
            .copied()
            .collect();
        let k = lorewright_knowledge::model::Knowledge::of(v);
        for (i, field, j) in k.secret_links(v, &fields) {
            let f_ = field.as_str();
            let known = if PARENTS.contains(&f_) {
                !f.parents[i].insert(j) | !f.children[j].insert(i)
            } else if CHILDREN.contains(&f_) {
                !f.children[i].insert(j) | !f.parents[j].insert(i)
            } else {
                !f.partners[i].insert(j) | !f.partners[j].insert(i)
            };
            // A tie the open fields already state isn't a secret.
            if !known {
                f.secret.insert((i.min(j), i.max(j)));
            }
        }
        f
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

    /// Everyone related to `i` by blood or marriage within `steps` parent, child or partner steps,
    /// with what they are to `i`, nearest first.
    pub fn kin_list(&self, v: &Vault, i: usize, steps: usize) -> Vec<(usize, String)> {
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

/// A family chart in Mermaid, which Obsidian draws inside a ```` ```mermaid ```` block: everyone
/// within `steps` parent, child or partner links of `i`, couples joined at a small dot their
/// children hang from. Secret ties (from `[!truth]` callouts) are dotted and labelled. Each name
/// is a link to its note in Obsidian.
pub fn mermaid(f: &Family, v: &Vault, i: usize, steps: usize) -> String {
    // Who's in it: a walk of `steps` links out.
    let mut depth: BTreeMap<usize, usize> = BTreeMap::from([(i, 0)]);
    let mut queue = VecDeque::from([i]);
    while let Some(j) = queue.pop_front() {
        let d = depth[&j];
        if d == steps {
            continue;
        }
        for &k in f.parents[j].iter().chain(&f.children[j]).chain(&f.partners[j]) {
            if let std::collections::btree_map::Entry::Vacant(e) = depth.entry(k) {
                e.insert(d + 1);
                queue.push_back(k);
            }
        }
    }
    let label = |k: usize| stem(v, k).replace('"', "#quot;");
    let mut out = String::from("flowchart TD\n");
    for &k in depth.keys() {
        out.push_str(&format!("    n{k}[\"{}\"]\n", label(k)));
    }
    // A dot for each couple: partners, and any two who share a child.
    let mut couples: BTreeSet<(usize, usize)> = BTreeSet::new();
    for &a in depth.keys() {
        for &b in &f.partners[a] {
            if a < b && depth.contains_key(&b) {
                couples.insert((a, b));
            }
        }
    }
    let mut lines = Vec::new();
    for &c in depth.keys() {
        let ps: Vec<usize> = f.parents[c]
            .iter()
            .copied()
            .filter(|p| depth.contains_key(p))
            .collect();
        let open = ps.iter().all(|&p| !f.is_secret(p, c));
        if let ([a, b], true) = (&ps[..], open) {
            let (a, b) = (*a, *b);
            couples.insert((a.min(b), a.max(b)));
            lines.push(format!("    u{}_{} --> n{c}", a.min(b), a.max(b)));
        } else {
            for p in ps {
                // A secret parent: a dotted, labelled line.
                lines.push(if f.is_secret(p, c) {
                    format!("    n{p} -. secret .-> n{c}")
                } else {
                    format!("    n{p} --> n{c}")
                });
            }
        }
    }
    for &(a, b) in &couples {
        let tie = if f.is_secret(a, b) {
            "-. secret .-"
        } else if f.partners[a].contains(&b) {
            "---"
        } else {
            "-.-"
        };
        out.push_str(&format!(
            "    u{a}_{b}(( ))\n    n{a} {tie} u{a}_{b}\n    n{b} {tie} u{a}_{b}\n"
        ));
    }
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    let ids: Vec<String> = depth.keys().map(|k| format!("n{k}")).collect();
    out.push_str(&format!("    class {} internal-link\n", ids.join(",")));
    out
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

/// The Kin list's sections, in the order they are shown.
pub const KIN_GROUPS: [&str; 6] = [
    "Partners",
    "Parents and grandparents",
    "Brothers and sisters",
    "Children and grandchildren",
    "Wider family",
    "By marriage",
];

/// Which of [`KIN_GROUPS`] a relation word belongs in: "granddaughter" with the children,
/// "great-aunt" in the wider family, in-laws, step-kin and "wife's cousin" by marriage.
pub fn kin_group(word: &str) -> &'static str {
    let w = word.trim_end_matches(" (secret)").trim_start_matches("half-");
    let ends = |xs: &[&str]| xs.iter().any(|x| w.ends_with(x));
    if w.contains("-in-law")
        || w.starts_with("step")
        || w.contains("'s ")
        || w.contains(' ') && ends(&["husband", "wife", "partner"])
    {
        "By marriage"
    } else if matches!(w, "husband" | "wife" | "partner") {
        "Partners"
    } else if ends(&["parent", "father", "mother"]) {
        "Parents and grandparents"
    } else if ends(&["child", "son", "daughter"]) {
        "Children and grandchildren"
    } else if matches!(w, "sibling" | "brother" | "sister") {
        "Brothers and sisters"
    } else {
        "Wider family"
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
            ("Jon", "gender: male\nparents:\n  - \"[[Fen]]\""),
            ("Kai", "gender: male\nspouse: \"[[Dara]]\""),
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
        // Named in-laws and step-kin.
        assert_eq!(rel("Kai", "Aldo"), "father-in-law");
        assert_eq!(rel("Aldo", "Kai"), "son-in-law");
        assert_eq!(rel("Kai", "Esk"), "brother-in-law");
        assert_eq!(rel("Esk", "Kai"), "brother-in-law");
        assert_eq!(rel("Esk", "Jon"), "stepson");
        assert_eq!(rel("Jon", "Esk"), "stepfather");
        assert_eq!(rel("Ira", "Jon"), "half-brother");
        let kin: Vec<String> = f
            .kin_list(&v, ix("Esk"), 2)
            .into_iter()
            .map(|(k, w)| format!("{} {w}", v.notes[k].stem))
            .collect();
        assert!(kin.contains(&"Fen wife".to_string()), "{kin:?}");
        assert!(kin.contains(&"Jon stepson".to_string()), "{kin:?}");
        assert!(kin.contains(&"Dara sister".to_string()), "{kin:?}");

        let path = f.path(ix("Hale"), ix("Fen")).unwrap();
        let words: Vec<(&str, &str)> = path
            .iter()
            .map(|(s, i)| (s.word(), v.notes[*i].stem.as_str()))
            .collect();
        assert_eq!(words.len(), 4, "{words:?}");
        assert_eq!(words.last().unwrap().1, "Fen");

        // The Mermaid chart: Esk and Fen joined at a dot Ira hangs from, Hale under Dara alone.
        let m = mermaid(&f, &v, ix("Esk"), 2);
        let (esk, fen, ira, dara, hale) = (ix("Esk"), ix("Fen"), ix("Ira"), ix("Dara"), ix("Hale"));
        let (a, b) = (esk.min(fen), esk.max(fen));
        assert!(m.starts_with("flowchart TD\n"), "{m}");
        assert!(m.contains(&format!("n{esk}[\"Esk\"]")), "{m}");
        assert!(m.contains(&format!("n{a} --- u{a}_{b}")), "{m}");
        assert!(m.contains(&format!("u{a}_{b} --> n{ira}")), "{m}");
        assert!(
            !m.contains(&format!("n{hale}[")),
            "Hale is three links from Esk: {m}"
        );
        assert!(m.contains(&format!("n{dara}[")), "{m}");
        assert!(m.contains("internal-link"), "{m}");

        // A secret: Cato is Kai's father, written only in a [!truth] callout on Kai.
        std::fs::write(
            root.join("Kai.md"),
            "---\ncomponents: [character]\ngender: male\nspouse: \"[[Dara]]\"\n---\n\
             > [!truth] His real father\n> parents:: [[Cato]]\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let f = Family::of(&v);
        let (kai, cato, gil, dara) = (ix("Kai"), ix("Cato"), ix("Gil"), ix("Dara"));
        assert!(f.parents(kai).contains(&cato));
        assert!(f.is_secret(kai, cato));
        assert!(!f.is_secret(kai, dara), "the marriage is open");
        assert_eq!(f.marked(kai, cato, "father".into()), "father (secret)");
        assert!(
            f.secret_between(kai, gil),
            "Gil is Kai's half-brother through the secret"
        );
        assert!(!f.secret_between(kai, dara));
        let m = mermaid(&f, &v, kai, 1);
        assert!(m.contains(&format!("n{cato} -. secret .-> n{kai}")), "{m}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn kin_groups() {
        for (w, g) in [
            ("wife", "Partners"),
            ("great-grandmother", "Parents and grandparents"),
            ("half-brother", "Brothers and sisters"),
            ("granddaughter (secret)", "Children and grandchildren"),
            ("first cousin once removed", "Wider family"),
            ("great-aunt", "Wider family"),
            ("daughter-in-law", "By marriage"),
            ("stepson", "By marriage"),
            ("wife's first cousin", "By marriage"),
            ("niece Ivy's husband", "By marriage"),
        ] {
            assert_eq!(kin_group(w), g, "{w}");
        }
    }
}
