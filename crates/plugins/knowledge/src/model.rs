//! The knowledge model: claims, their truth, and each holder's stance on them.
//!
//! Plain text in a note is true and needs no marking. Only the less common cases are written down,
//! as callouts with a block id (`^like-this`), or as their own notes with the `claim` component:
//!
//! ```markdown
//! > [!claim] Kip chose betrayal freely ^kip-chose
//! > truth:: false
//! > told_by:: [[War Council]] (lie)
//! > believed_by:: [[Lowland scholars]]
//! > The court histories say Kip sought the throne for himself.
//! ```
//!
//! `[!truth]` is a claim that is true (and a secret by default), `[!claim]` carries `truth::`, and
//! `[!account]` is another telling of the note: field overrides and retold sections, false unless
//! it says otherwise. A holder's note can list stances too (`tells:`, `believes:`, `knows:`,
//! `doubts:`, `knows_false:`), each item a link to a claim with an optional stance in brackets.
//!
//! The cases (lie, false belief, accidental truth...) are never written by hand: they are worked out
//! from the claim's truth and the holder's stance, so changing the truth relabels everything.

use std::collections::{BTreeMap, HashMap};

use lorewright_core::fm::list_items;
use lorewright_core::note::scalar;
use lorewright_core::vault::{Target, Vault};

/// Is the claim so?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Partly,
    /// Deliberately unsettled: never shown as true or false, and nothing asks for an answer.
    Open,
}

impl Truth {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_lowercase().as_str() {
            "true" | "yes" => Truth::True,
            "false" | "no" => Truth::False,
            "partly" | "partial" | "partly true" => Truth::Partly,
            "open" | "unknown" | "unsettled" => Truth::Open,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Truth::True => "true",
            Truth::False => "false",
            Truth::Partly => "partly",
            Truth::Open => "open",
        }
    }
}

/// Does the holder think it's so?
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Belief {
    Unaware,
    Believes,
    Doubts,
    KnowsFalse,
}

impl Belief {
    pub fn word(self) -> &'static str {
        match self {
            Belief::Unaware => "unaware",
            Belief::Believes => "believes",
            Belief::Doubts => "doubts",
            Belief::KnowsFalse => "knows false",
        }
    }
}

/// One holder's relation to one claim: what they think of it, and whether (and why) they tell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stance {
    pub belief: Belief,
    pub tells: bool,
    /// Told to mislead. With a false claim the holder knows is false, a lie; with a true one, a
    /// deceptive truth.
    pub deceive: bool,
}

impl Stance {
    pub const UNAWARE: Stance = Stance {
        belief: Belief::Unaware,
        tells: false,
        deceive: false,
    };

    /// What a member takes from a group that holds this: a group telling a claim doesn't make every
    /// member a teller.
    pub fn as_taught(self) -> Stance {
        Stance {
            tells: false,
            deceive: false,
            ..self
        }
    }

    /// The stance a bracketed word gives (`(lie)`, `(believes)`, `(doubts)`...), on top of `base`.
    /// None for a word it doesn't know.
    pub fn with_word(mut self, word: &str) -> Option<Stance> {
        match word.trim().to_lowercase().replace(['-', '_'], " ").as_str() {
            "lie" | "lies" | "lying" => {
                self.belief = Belief::KnowsFalse;
                self.tells = true;
                self.deceive = true;
            }
            "believes" | "belief" | "sincere" | "knows" => self.belief = Belief::Believes,
            "doubts" | "doubt" | "suspects" => self.belief = Belief::Doubts,
            "knows false" | "disbelieves" | "denies" => self.belief = Belief::KnowsFalse,
            "deceives" | "to deceive" | "deceive" | "misleads" => {
                self.tells = true;
                self.deceive = true;
                if self.belief == Belief::Unaware {
                    self.belief = Belief::Believes;
                }
            }
            "tells" => self.tells = true,
            "unaware" => self.belief = Belief::Unaware,
            _ => return None,
        }
        Some(self)
    }

    /// Two stances on one claim from different places, joined. `None` when they disagree about
    /// what the holder thinks (believes it in one place, knows it false in another).
    pub fn join(self, other: Stance) -> Option<Stance> {
        let belief = match (self.belief, other.belief) {
            (a, b) if a == b => a,
            (Belief::Unaware, b) | (b, Belief::Unaware) => b,
            // Telling a lie "sincerely" and doubting it are close enough to keep the stronger.
            (Belief::Doubts, b) | (b, Belief::Doubts) => b,
            _ => return None,
        };
        Some(Stance {
            belief,
            tells: self.tells || other.tells,
            deceive: self.deceive || other.deceive,
        })
    }

    pub fn words(self) -> String {
        let mut w = Vec::new();
        if self.tells {
            w.push(if self.deceive { "tells to deceive" } else { "tells" });
        }
        w.push(self.belief.word());
        w.join(", ")
    }
}

/// What a holder's stance on a claim adds up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// Tells it, knows it's false, and it is.
    Lie,
    /// Tells or believes it, sincerely, and it's false.
    FalseBelief,
    Truth,
    /// Tells it as a lie, but it's true after all.
    AccidentalTruth,
    /// True words told to leave a false impression.
    DeceptiveTruth,
    /// Knows a false claim is false (or a true one is true, by not doubting it).
    SeesThrough,
    /// Doubts it.
    Doubted,
    /// The claim is only partly true.
    Partly,
    /// The claim's truth is unsettled: a telling, never true or false.
    Account,
    Unaware,
}

impl Case {
    pub fn of(truth: Truth, s: Stance) -> Case {
        use Belief::*;
        if s.belief == Unaware && !s.tells {
            return Case::Unaware;
        }
        match truth {
            Truth::Open => Case::Account,
            Truth::Partly => Case::Partly,
            Truth::False => match s.belief {
                KnowsFalse if s.tells => Case::Lie,
                KnowsFalse => Case::SeesThrough,
                Doubts if !s.tells => Case::Doubted,
                _ => Case::FalseBelief,
            },
            Truth::True => match s.belief {
                KnowsFalse if s.tells => Case::AccidentalTruth,
                KnowsFalse | Doubts => Case::Doubted,
                _ if s.deceive => Case::DeceptiveTruth,
                _ => Case::Truth,
            },
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Case::Lie => "lie",
            Case::FalseBelief => "false belief",
            Case::Truth => "truth",
            Case::AccidentalTruth => "accidental truth",
            Case::DeceptiveTruth => "deceptive truth",
            Case::SeesThrough => "sees through it",
            Case::Doubted => "doubted",
            Case::Partly => "partly true",
            Case::Account => "account",
            Case::Unaware => "unaware",
        }
    }

    /// Believes something that isn't so.
    pub fn is_false_held(self) -> bool {
        matches!(self, Case::FalseBelief)
    }
}

/// How the claim is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `[!truth]`
    Truth,
    /// `[!claim]`
    Claim,
    /// `[!account]`: another telling of the note it sits in.
    Account,
    /// A note with the `claim` (or `account`) component.
    Note,
}

/// Where a holder's stance was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum From {
    /// On the claim (`told_by::`, `believed_by::`).
    Claim,
    /// On the holder's own note (`tells:`, `believes:`...).
    Holder,
}

/// One holder's stance as written, before inheritance.
#[derive(Debug, Clone)]
pub struct Held {
    pub holder: Holder,
    pub stance: Stance,
    pub from: From,
}

/// A holder: a note, or a name with no note yet (kept, so nothing written is dropped).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Holder {
    Note(usize),
    Name(String),
}

impl Holder {
    pub fn name(&self, v: &Vault) -> String {
        match self {
            Holder::Note(i) => v.notes[*i].stem.clone(),
            Holder::Name(n) => n.clone(),
        }
    }
}

/// One claim.
#[derive(Debug, Clone)]
pub struct Claim {
    /// The note it's written in (for a claim note, the note itself).
    pub note: usize,
    /// Its block id, `None` for a claim note or a callout without one.
    pub id: Option<String>,
    pub title: String,
    pub form: Form,
    pub truth: Truth,
    /// A `truth::` value that isn't one of the four, kept for the checker.
    pub bad_truth: Option<String>,
    /// The callout's text, without the field lines.
    pub text: String,
    /// An account's field overrides and other `key:: value` lines, in order.
    pub fields: Vec<(String, String)>,
    pub held: Vec<Held>,
    /// The body lines the callout covers, `line..end` (both 0 for a claim note).
    pub line: usize,
    pub end: usize,
}

impl Claim {
    /// How a link names it: `Note#^id`, or the note's name.
    pub fn key(&self, v: &Vault) -> String {
        let stem = &v.notes[self.note].stem;
        match &self.id {
            Some(id) => format!("{stem}#^{id}"),
            None if self.form == Form::Note => stem.clone(),
            None => format!("{stem} \"{}\"", self.title),
        }
    }

    /// A `[!truth]` callout is GM-only unless it says otherwise.
    pub fn secret(&self) -> bool {
        match self.field("secret").map(|s| s.to_lowercase()) {
            Some(s) => s == "true" || s == "yes",
            None => self.form == Form::Truth,
        }
    }

    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Every claim in the vault and every stance on them.
pub struct Knowledge {
    pub claims: Vec<Claim>,
    by_key: HashMap<(usize, String), usize>,
    /// Stances written on holders' notes that point at no claim: (holder note, field, link).
    pub dangling: Vec<(usize, String, String)>,
}

/// Fields on a claim that list holders, and the stance each gives before any bracketed word.
pub(crate) const CLAIM_FIELDS: &[(&str, Stance)] = &[
    (
        "told_by",
        Stance {
            belief: Belief::Believes,
            tells: true,
            deceive: false,
        },
    ),
    (
        "believed_by",
        Stance {
            belief: Belief::Believes,
            tells: false,
            deceive: false,
        },
    ),
    (
        "doubted_by",
        Stance {
            belief: Belief::Doubts,
            tells: false,
            deceive: false,
        },
    ),
    (
        "known_false_by",
        Stance {
            belief: Belief::KnowsFalse,
            tells: false,
            deceive: false,
        },
    ),
];

/// Fields on a holder's note that list claims.
pub const HOLDER_FIELDS: &[(&str, Stance)] = &[
    (
        "tells",
        Stance {
            belief: Belief::Believes,
            tells: true,
            deceive: false,
        },
    ),
    (
        "believes",
        Stance {
            belief: Belief::Believes,
            tells: false,
            deceive: false,
        },
    ),
    (
        "knows",
        Stance {
            belief: Belief::Believes,
            tells: false,
            deceive: false,
        },
    ),
    (
        "doubts",
        Stance {
            belief: Belief::Doubts,
            tells: false,
            deceive: false,
        },
    ),
    (
        "knows_false",
        Stance {
            belief: Belief::KnowsFalse,
            tells: false,
            deceive: false,
        },
    ),
];

/// Fields a holder takes common beliefs from: what every member of a faction or race is taught.
pub const INHERIT_FIELDS: &[&str] = &["affiliation", "race", "culture"];

/// `[[Target#^id|text]] (word)` pieces of one field item or `::` value: (target, word).
pub fn linked_items(raw: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(s) = rest.find("[[") {
        let after = &rest[s + 2..];
        let Some(e) = after.find("]]") else { break };
        let inner = &after[..e];
        let target = inner.split('|').next().unwrap_or("").trim().to_string();
        rest = &after[e + 2..];
        let tail = rest.trim_start_matches([' ', '"', '\'']);
        let word = tail
            .strip_prefix('(')
            .and_then(|t| t.find(')').map(|j| t[..j].trim().to_string()));
        if !target.is_empty() {
            out.push((target, word));
        }
    }
    out
}

/// A link target split into note and block id: `Kip#^kip-turned` -> (`Kip`, Some(`kip-turned`)).
pub fn split_target(t: &str) -> (&str, Option<&str>) {
    match t.split_once('#') {
        Some((n, b)) => (n.trim(), b.trim().strip_prefix('^').map(str::trim)),
        None => (t.trim(), None),
    }
}

pub(crate) fn holder(v: &Vault, name: &str) -> Holder {
    match v.resolve(split_target(name).0) {
        Some(Target::Note(i)) => Holder::Note(i),
        _ => Holder::Name(name.to_string()),
    }
}

/// `> ` stripped from a callout line, or None for a line outside one.
pub(crate) fn quoted(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let t = t.strip_prefix('>')?;
    Some(t.strip_prefix(' ').unwrap_or(t))
}

/// A trailing ` ^block-id` on a line: (line without it, id).
fn block_id(line: &str) -> (&str, Option<String>) {
    let t = line.trim_end();
    if let Some(i) = t.rfind(" ^").or_else(|| t.starts_with('^').then_some(0)) {
        let id = t[i..].trim().trim_start_matches('^');
        if !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return (t[..i].trim_end(), Some(id.to_string()));
        }
    }
    (t, None)
}

/// `key:: value` (Dataview style), or None.
pub(crate) fn field_line(line: &str) -> Option<(String, String)> {
    let (k, val) = line.split_once("::")?;
    let k = k.trim();
    if k.is_empty()
        || !k
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == ' ')
    {
        return None;
    }
    Some((k.replace([' ', '-'], "_").to_lowercase(), val.trim().to_string()))
}

/// The claim callouts in one note body.
fn callouts(v: &Vault, note: usize) -> Vec<Claim> {
    let lines: Vec<&str> = v.notes[note].body.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(head) = quoted(lines[i]) else {
            i += 1;
            continue;
        };
        let head = head.trim_start();
        let form = [
            ("[!truth]", Form::Truth),
            ("[!claim]", Form::Claim),
            ("[!account]", Form::Account),
        ]
        .into_iter()
        .find(|(tag, _)| head.to_lowercase().starts_with(tag));
        let Some((tag, form)) = form else {
            i += 1;
            continue;
        };
        let start = i;
        let title = head[tag.len()..].trim_start_matches(['+', '-']).trim();
        let (title, mut id) = block_id(title);
        let title = title.to_string();
        let mut text = Vec::new();
        let mut fields = Vec::new();
        i += 1;
        while i < lines.len()
            && let Some(l) = quoted(lines[i])
        {
            let (l, bid) = block_id(l);
            if bid.is_some() && id.is_none() {
                id = bid;
            }
            match field_line(l) {
                Some(f) => fields.push(f),
                None if !l.trim().is_empty() || !text.is_empty() => text.push(l.to_string()),
                None => {}
            }
            i += 1;
        }
        // A callout's id may be on its own line just after it.
        if id.is_none()
            && let Some(l) = lines.get(i)
            && let (rest, Some(bid)) = block_id(l)
            && rest.is_empty()
        {
            id = Some(bid);
            i += 1;
        }
        while text.last().is_some_and(|t: &String| t.trim().is_empty()) {
            text.pop();
        }
        let mut c = make_claim(v, note, id, title, form, fields, text.join("\n"), start);
        c.end = i;
        out.push(c);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn make_claim(
    v: &Vault,
    note: usize,
    id: Option<String>,
    title: String,
    form: Form,
    fields: Vec<(String, String)>,
    text: String,
    line: usize,
) -> Claim {
    let written = fields
        .iter()
        .find(|(k, _)| k == "truth")
        .map(|(_, t)| scalar(t).to_string());
    let default = match form {
        Form::Truth => Truth::True,
        Form::Account => Truth::False,
        Form::Claim | Form::Note => Truth::True,
    };
    let (truth, bad_truth) = match written.as_deref().map(|t| (t, Truth::parse(t))) {
        Some((_, Some(t))) => (t, None),
        Some((t, None)) => (default, Some(t.to_string())),
        None => (default, None),
    };
    let mut held = Vec::new();
    for (key, base) in CLAIM_FIELDS {
        for (k, val) in &fields {
            if k != key {
                continue;
            }
            for (target, word) in linked_items(val) {
                let stance = word.as_deref().and_then(|w| base.with_word(w)).unwrap_or(*base);
                held.push(Held {
                    holder: holder(v, &target),
                    stance,
                    from: From::Claim,
                });
            }
        }
    }
    Claim {
        note,
        id,
        title,
        form,
        truth,
        bad_truth,
        text,
        fields,
        held,
        line,
        end: line,
    }
}

/// A claim note's frontmatter, as `key:: value` pairs (list fields joined back into one value).
fn note_fields(n: &lorewright_core::Note) -> Vec<(String, String)> {
    n.meta
        .iter()
        .map(|(k, val)| {
            let items = list_items(val);
            let joined = if items.len() > 1 {
                items.join(", ")
            } else {
                scalar(val).to_string()
            };
            (k.clone(), joined)
        })
        .collect()
}

impl Knowledge {
    /// Links that are true but kept secret: each `field:: [[Note]]` line, for one of `fields`,
    /// inside a `[!truth]` (or a true, secret `[!claim]`) callout. (The note it's written in, the
    /// field, the note it links.) The lineage plugin reads secret parents and partners this way.
    pub fn secret_links(&self, v: &Vault, fields: &[&str]) -> Vec<(usize, String, usize)> {
        let mut out = Vec::new();
        for c in &self.claims {
            if !matches!(c.form, Form::Truth | Form::Claim) || c.truth != Truth::True || !c.secret() {
                continue;
            }
            for (k, val) in &c.fields {
                if !fields.contains(&k.as_str()) {
                    continue;
                }
                for (t, _) in linked_items(val) {
                    if let Some(Target::Note(j)) = v.resolve(split_target(&t).0)
                        && j != c.note
                    {
                        out.push((c.note, k.clone(), j));
                    }
                }
            }
        }
        out
    }

    pub fn of(v: &Vault) -> Self {
        let mut claims = Vec::new();
        for (i, n) in v.notes.iter().enumerate() {
            if n.traits.iter().any(|c| c == "claim" || c == "account") {
                let form = Form::Note;
                let mut c = make_claim(v, i, None, n.stem.clone(), form, note_fields(n), String::new(), 0);
                if n.traits.iter().all(|c| c != "claim") && n.field("truth").is_none() {
                    c.truth = Truth::False;
                }
                claims.push(c);
            }
            claims.extend(callouts(v, i));
        }
        let mut by_key = HashMap::new();
        for (ci, c) in claims.iter().enumerate() {
            let key = match &c.id {
                Some(id) => id.to_lowercase(),
                None if c.form == Form::Note => String::new(),
                None => continue,
            };
            by_key.entry((c.note, key)).or_insert(ci);
        }
        let mut k = Knowledge {
            claims,
            by_key,
            dangling: Vec::new(),
        };
        // Stances written on the holders' own notes.
        for (hi, n) in v.notes.iter().enumerate() {
            for (key, base) in HOLDER_FIELDS {
                let Some(raw) = n.field(key) else { continue };
                for (target, word) in linked_items(raw) {
                    let stance = word.as_deref().and_then(|w| base.with_word(w)).unwrap_or(*base);
                    match k.find(v, &target) {
                        Some(ci) => k.claims[ci].held.push(Held {
                            holder: Holder::Note(hi),
                            stance,
                            from: From::Holder,
                        }),
                        None => k.dangling.push((hi, key.to_string(), target)),
                    }
                }
            }
        }
        k
    }

    /// A claim by how a link names it: `Note#^id`, a claim note's name, or `^id` alone when only
    /// one claim has it.
    pub fn find(&self, v: &Vault, target: &str) -> Option<usize> {
        let (note, id) = split_target(target);
        if note.is_empty() || note.starts_with('^') {
            let id = id.or(note.strip_prefix('^'))?.to_lowercase();
            let hits: Vec<usize> = self
                .by_key
                .iter()
                .filter(|((_, k), _)| *k == id)
                .map(|(_, &c)| c)
                .collect();
            return (hits.len() == 1).then(|| hits[0]);
        }
        let Some(Target::Note(n)) = v.resolve(note) else {
            return None;
        };
        self.by_key
            .get(&(n, id.map(str::to_lowercase).unwrap_or_default()))
            .copied()
    }

    /// The claims written in one note.
    pub fn on(&self, note: usize) -> Vec<usize> {
        (0..self.claims.len())
            .filter(|&c| self.claims[c].note == note)
            .collect()
    }

    /// Each holder's stance on a claim as written, joined across places. Holders whose stances
    /// disagree come back in the second list.
    pub fn stances(&self, claim: usize) -> (BTreeMap<Holder, Stance>, Vec<Holder>) {
        let mut out: BTreeMap<Holder, Stance> = BTreeMap::new();
        let mut clashes = Vec::new();
        for h in &self.claims[claim].held {
            match out.get(&h.holder) {
                Some(s) => match s.join(h.stance) {
                    Some(j) => {
                        out.insert(h.holder.clone(), j);
                    }
                    None => {
                        if !clashes.contains(&h.holder) {
                            clashes.push(h.holder.clone());
                        }
                    }
                },
                None => {
                    out.insert(h.holder.clone(), h.stance);
                }
            }
        }
        (out, clashes)
    }

    /// The groups a holder takes common beliefs from, nearest first (affiliation, race, culture,
    /// and theirs in turn).
    pub fn sources(v: &Vault, holder: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut queue = vec![holder];
        while let Some(h) = queue.pop() {
            for f in INHERIT_FIELDS {
                for g in v.linked(h, f) {
                    if g != holder && !out.contains(&g) {
                        out.push(g);
                        queue.insert(0, g);
                    }
                }
            }
        }
        out
    }

    /// A holder's stance on a claim, taking their groups' common beliefs where they have no
    /// stance of their own. The second value is the group it came from, if any.
    pub fn stance_of(&self, v: &Vault, holder: &Holder, claim: usize) -> (Stance, Option<usize>) {
        let (own, _) = self.stances(claim);
        if let Some(s) = own.get(holder) {
            return (*s, None);
        }
        if let Holder::Note(h) = holder {
            for g in Self::sources(v, *h) {
                if let Some(s) = own.get(&Holder::Note(g)) {
                    return (s.as_taught(), Some(g));
                }
            }
        }
        (Stance::UNAWARE, None)
    }

    /// Every claim a holder has a stance on (their own or inherited), with that stance.
    pub fn world_view(&self, v: &Vault, holder: &Holder) -> Vec<(usize, Stance, Option<usize>)> {
        (0..self.claims.len())
            .filter_map(|c| {
                let (s, via) = self.stance_of(v, holder, c);
                (s != Stance::UNAWARE).then_some((c, s, via))
            })
            .collect()
    }
}
