//! Every claim against everybody who holds something of one: what the Who knows what panel and its
//! commands show.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use lorewright_core::vault::Vault;

use crate::model::{Belief, Case, Claim, Form, Holder, Knowledge, Stance, Truth};

/// The vault's claims with every stance on them joined, so that a cell is a look-up.
pub struct Grid {
    pub k: Knowledge,
    own: Vec<BTreeMap<Holder, Stance>>,
    mixed: Vec<Vec<Holder>>,
    /// Each claim's key, the same for as long as the note calls it the same.
    keys: Vec<String>,
}

/// Somebody who holds something, and the groups they take common beliefs from.
#[derive(Clone, Debug)]
pub struct Person {
    pub holder: Holder,
    pub name: String,
    pub groups: Vec<usize>,
}

/// What one person or group holds of one claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub stance: Stance,
    pub case: Case,
    /// The group it comes from, when it isn't their own.
    pub via: Option<usize>,
    /// Written both as believing it and as knowing it false.
    pub mixed: bool,
}

/// Which claims to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    All,
    Lies,
    FalseBeliefs,
    Doubted,
    Secret,
    Open,
    /// Nobody holds anything of it.
    Unheard,
}

impl Kind {
    pub const ALL: [(Kind, &'static str, &'static str); 7] = [
        (Kind::All, "all", "Every claim"),
        (Kind::Lies, "lies", "Lies"),
        (Kind::FalseBeliefs, "false", "False beliefs"),
        (Kind::Doubted, "doubted", "Doubted"),
        (Kind::Secret, "secret", "Secrets"),
        (Kind::Open, "open", "Open questions"),
        (Kind::Unheard, "unheard", "Known to nobody"),
    ];

    pub fn from_word(word: &str) -> Option<Kind> {
        Kind::ALL.iter().find(|(_, w, _)| *w == word).map(|(k, ..)| *k)
    }

    pub fn word(self) -> &'static str {
        Kind::ALL
            .iter()
            .find(|(k, ..)| *k == self)
            .map_or("", |(_, w, _)| w)
    }
}

impl Cell {
    /// What they do with it, in a word or two: `lies`, `knows`, `believes` what isn't known to be so.
    pub fn word(&self, truth: Truth) -> &'static str {
        if self.mixed {
            return "mixed";
        }
        let s = self.stance;
        match (s.tells, s.belief) {
            (true, Belief::KnowsFalse) => "lies",
            (true, Belief::Doubts) => "tells, doubts",
            (true, _) if s.deceive => "misleads",
            (true, _) => "tells",
            (_, Belief::Believes) if truth == Truth::True => "knows",
            (_, Belief::Believes) => "believes",
            (_, Belief::Doubts) => "doubts",
            (_, Belief::KnowsFalse) if truth == Truth::False => "knows it's false",
            (_, Belief::KnowsFalse) => "says it's false",
            (_, Belief::Unaware) => "hasn't heard",
        }
    }

    pub fn is_unaware(&self) -> bool {
        self.stance == Stance::UNAWARE
    }
}

/// What a claim says: its title, or else the start of its text.
pub fn title(c: &Claim, v: &Vault) -> String {
    let said = crate::title_or_text(c);
    if said.is_empty() { c.key(v) } else { said }
}

impl Grid {
    pub fn of(v: &Vault) -> Grid {
        let k = Knowledge::of(v);
        let (own, mixed) = (0..k.claims.len()).map(|c| k.stances(c)).unzip();
        let mut taken = HashSet::new();
        let keys = (k.claims.iter())
            .map(|c| {
                let rel = &v.notes[c.note].rel;
                let named = match (&c.id, c.form) {
                    (Some(id), _) => format!("{rel}#^{}", id.to_lowercase()),
                    (None, Form::Note) => rel.clone(),
                    (None, _) => format!("{rel}#{}", c.title),
                };
                // Two that are called the same are told apart by where they are.
                match taken.insert(named.clone()) {
                    true => named,
                    false => format!("{named}#{}", c.line),
                }
            })
            .collect();
        Grid { k, own, mixed, keys }
    }

    pub fn key(&self, ci: usize) -> &str {
        &self.keys[ci]
    }

    pub fn by_key(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }

    pub fn person(&self, v: &Vault, holder: Holder) -> Person {
        Person {
            name: holder.name(v),
            groups: match holder {
                Holder::Note(i) => Knowledge::sources(v, i),
                Holder::Name(_) => Vec::new(),
            },
            holder,
        }
    }

    /// Everybody with a stance of their own on one of these claims, by name. `members` too: those who
    /// only hold what their groups teach.
    pub fn people(&self, v: &Vault, claims: &[usize], members: bool) -> Vec<Person> {
        let own: BTreeSet<&Holder> = claims.iter().flat_map(|&c| self.own[c].keys()).collect();
        let mut out: Vec<Person> = own.iter().map(|h| self.person(v, (*h).clone())).collect();
        if members {
            let all = (0..v.notes.len()).map(Holder::Note).filter(|h| !own.contains(h));
            let taught = |g: &usize| own.contains(&Holder::Note(*g));
            out.extend(
                all.map(|h| self.person(v, h))
                    .filter(|p| p.groups.iter().any(taught)),
            );
        }
        out.sort_by_cached_key(|p| (p.name.to_lowercase(), p.holder.clone()));
        out
    }

    pub fn cell(&self, ci: usize, p: &Person) -> Cell {
        let own = self.own[ci].get(&p.holder).map(|s| (*s, None));
        let taught = || {
            p.groups.iter().find_map(|g| {
                let s = self.own[ci].get(&Holder::Note(*g))?;
                Some((s.as_taught(), Some(*g)))
            })
        };
        let (stance, via) = own.or_else(taught).unwrap_or((Stance::UNAWARE, None));
        Cell {
            stance,
            case: Case::of(self.k.claims[ci].truth, stance),
            via,
            mixed: self.mixed[ci].contains(&p.holder),
        }
    }

    /// Whether somebody has a stance of their own on it.
    pub fn has_own(&self, ci: usize, h: &Holder) -> bool {
        self.own[ci].contains_key(h)
    }

    /// Everybody with a stance of their own on one claim, by name.
    pub fn holders(&self, v: &Vault, ci: usize) -> Vec<(Person, Cell)> {
        let people = self.people(v, &[ci], false).into_iter();
        people
            .map(|p| {
                let cell = self.cell(ci, &p);
                (p, cell)
            })
            .collect()
    }

    /// Whether a claim is one of this kind, going by what is written of it.
    pub fn is(&self, ci: usize, kind: Kind) -> bool {
        let c = &self.k.claims[ci];
        let any = |f: &dyn Fn(Case) -> bool| self.own[ci].values().any(|s| f(Case::of(c.truth, *s)));
        match kind {
            Kind::All => true,
            Kind::Lies => any(&|c| c == Case::Lie),
            Kind::FalseBeliefs => any(&Case::is_false_held),
            Kind::Doubted => any(&|c| c == Case::Doubted),
            Kind::Secret => c.secret(),
            Kind::Open => c.truth == Truth::Open,
            Kind::Unheard => !any(&|c| c != Case::Unaware),
        }
    }

    /// The claims in reading order: by note, then from the top.
    pub fn in_order(&self, v: &Vault) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.k.claims.len()).collect();
        let place = |c: &Claim| (v.notes[c.note].stem.to_lowercase(), c.note, c.line);
        all.sort_by_cached_key(|&c| place(&self.k.claims[c]));
        all
    }
}

/// How what one person holds is set out: under which heading each claim goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Wrong,
    Lies,
    Knows,
    Doubts,
    Unsettled,
    Unaware,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Part::Wrong,
        Part::Lies,
        Part::Knows,
        Part::Doubts,
        Part::Unsettled,
        Part::Unaware,
    ];

    pub fn of(cell: &Cell) -> Part {
        match cell.case {
            Case::FalseBelief => Part::Wrong,
            Case::Lie | Case::AccidentalTruth | Case::DeceptiveTruth => Part::Lies,
            Case::Truth | Case::SeesThrough => Part::Knows,
            Case::Doubted => Part::Doubts,
            Case::Partly | Case::Account => Part::Unsettled,
            Case::Unaware => Part::Unaware,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Part::Wrong => "Believes, and is wrong",
            Part::Lies => "Tells to mislead",
            Part::Knows => "Knows",
            Part::Doubts => "Doubts",
            Part::Unsettled => "Holds, and it's unsettled",
            Part::Unaware => "Hasn't heard",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Part::Wrong => "wrong",
            Part::Lies => "misleads",
            Part::Knows => "knows",
            Part::Doubts => "doubts",
            Part::Unsettled => "unsettled",
            Part::Unaware => "unaware",
        }
    }
}
