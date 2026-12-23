//! The systems a vault's notes describe: which notes they are, what each belongs to, what it uses, and
//! which other pages are about it. Nothing here draws.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_core::note::{links, plain_links, prose_lines, scalar};
use lorewright_core::query;
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault};
use lorewright_plugin::config;

pub const SYSTEM: &str = "system";
pub const PART_OF: &str = "part_of";
pub const DEPENDS_ON: &str = "depends_on";
/// The heading of a list that says what a system uses, and why.
pub const TALKS_TO: &str = "Talks to";
const COVERS: &str = "covers";

/// How the vault says what is what, from the plugin's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    /// A query for the notes that are systems. Empty: see [`Systems::read`].
    pub which: String,
    pub part_of: String,
    pub depends_on: Vec<String>,
    /// Headings in a page's text: see [`talks`].
    pub talks_to: Vec<String>,
    /// Whether `part_of` a note that isn't there still names a group.
    pub unwritten: bool,
}

impl Default for Fields {
    fn default() -> Self {
        Fields {
            which: String::new(),
            part_of: PART_OF.into(),
            depends_on: vec![DEPENDS_ON.into()],
            talks_to: vec![TALKS_TO.into()],
            unwritten: true,
        }
    }
}

impl Fields {
    pub fn set() -> Fields {
        let set = config::of(crate::ID);
        let words = |key: &str| set.text(key).unwrap_or_default().trim().to_string();
        let usual = Fields::default();
        let some = |key: &str, usual: Vec<String>| {
            let all = words(key);
            let all = all.split(',').map(str::trim).filter(|f| !f.is_empty());
            let all: Vec<String> = all.map(String::from).collect();
            if all.is_empty() { usual } else { all }
        };
        Fields {
            which: words("systems"),
            part_of: Some(words("part-of"))
                .filter(|f| !f.is_empty())
                .unwrap_or(usual.part_of),
            depends_on: some("depends-on", usual.depends_on),
            talks_to: some("talks-to", usual.talks_to),
            unwritten: usual.unwritten,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    /// Its place in the vault, only good for the vault it was read from.
    pub index: usize,
    pub note: String,
    /// Its `title`, or else the note's name.
    pub name: String,
    /// The group it is in.
    pub inside: Option<usize>,
    /// The group of its own parts, when it has any.
    pub holds: Option<usize>,
    /// Other systems, as their places in [`Systems::all`]: those it says it uses, those that say they use
    /// it, and those it is only linked to in some other way.
    pub uses: Vec<usize>,
    /// Why it uses some of them, in its page's words.
    pub why: BTreeMap<usize, String>,
    pub used_by: Vec<usize>,
    pub mentions: Vec<usize>,
    /// Pages that belong to it and aren't systems, as places in the vault.
    pub pages: Vec<usize>,
}

/// What some systems belong to: another system, a note that isn't one, or only a word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub system: Option<usize>,
    /// The group it is in, always one before it.
    pub parent: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Systems {
    /// By name.
    pub all: Vec<System>,
    pub groups: Vec<Group>,
    /// Notes that belong to themselves by way of others. They are drawn as belonging to nothing.
    pub circles: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Home {
    Note(usize),
    Word(String),
}

/// The notes that are systems: those the setting's query matches. Without one, those with the trait
/// `system`, or in a vault that has none, every page that says which code it covers, so that a code wiki
/// has a map before anyone has done anything for it.
fn which(vault: &Vault, schema: Option<&Schema>, query: &str) -> Result<Vec<usize>, String> {
    let all = 0..vault.notes.len();
    if !query.is_empty() {
        let q = query::parse(query).map_err(|e| format!("The setting \"Which notes are systems\": {e}"))?;
        return Ok(all
            .filter(|&i| query::matches(&q, &vault.notes[i], schema))
            .collect());
    }
    let typed: Vec<usize> = all.clone().filter(|&i| vault.notes[i].is_a(SYSTEM)).collect();
    if !typed.is_empty() {
        return Ok(typed);
    }
    let covers = |i: &usize| {
        vault.notes[*i]
            .values(COVERS)
            .iter()
            .any(|c| !c.trim().is_empty())
    };
    Ok(all.filter(covers).collect())
}

/// What a note says it belongs to.
fn home(vault: &Vault, note: usize, fields: &Fields) -> Option<Home> {
    let field = &fields.part_of;
    if let Some(&to) = vault.linked(note, field).first() {
        return Some(Home::Note(to));
    }
    let raw = vault.notes[note].value(field)?;
    // A link to a page not written yet is still a name to go under.
    let word = links(raw).into_iter().next();
    if word.is_some() && !fields.unwritten {
        return None;
    }
    let word = word.unwrap_or_else(|| scalar(raw.trim()).to_string());
    (!word.trim().is_empty()).then(|| Home::Word(word.trim().to_string()))
}

/// A note's title, for people.
pub fn title(vault: &Vault, note: usize) -> String {
    let n = &vault.notes[note];
    let title = n.value("title").map(str::trim).filter(|t| !t.is_empty());
    title.unwrap_or(&n.stem).to_string()
}

impl Systems {
    pub fn read(vault: &Vault, schema: Option<&Schema>, fields: &Fields) -> Result<Systems, String> {
        let mut chosen = which(vault, schema, &fields.which)?;
        chosen.sort_by_cached_key(|&i| (title(vault, i).to_lowercase(), i));
        let place: BTreeMap<usize, usize> = chosen.iter().enumerate().map(|(at, &i)| (i, at)).collect();

        let mut homes: Vec<Option<Home>> = (0..vault.notes.len()).map(|i| home(vault, i, fields)).collect();
        let circles: Vec<usize> = (0..homes.len()).filter(|&i| leads_back(&homes, i)).collect();
        for &i in &circles {
            homes[i] = None;
        }

        let mut out = Systems {
            circles: circles.into_iter().filter(|i| place.contains_key(i)).collect(),
            ..Default::default()
        };
        let mut known: BTreeMap<Home, usize> = BTreeMap::new();
        for &index in &chosen {
            // The groups it is in, the outermost first so that a parent comes before its children.
            let mut chain = Vec::new();
            let mut at = homes[index].clone();
            while let Some(h) = at {
                at = match &h {
                    Home::Note(i) => homes[*i].clone(),
                    Home::Word(_) => None,
                };
                chain.push(h);
            }
            let mut inside = None;
            for h in chain.into_iter().rev() {
                let key = match &h {
                    Home::Word(w) => Home::Word(w.to_lowercase()),
                    note => note.clone(),
                };
                let new = out.groups.len();
                let g = *known.entry(key).or_insert(new);
                if g == new {
                    out.groups.push(match h {
                        Home::Note(i) => Group {
                            name: title(vault, i),
                            system: place.get(&i).copied(),
                            parent: inside,
                        },
                        Home::Word(name) => Group {
                            name,
                            system: None,
                            parent: inside,
                        },
                    });
                }
                inside = Some(g);
            }
            out.all.push(System {
                index,
                note: vault.notes[index].rel.clone(),
                name: title(vault, index),
                inside,
                ..Default::default()
            });
        }
        for (g, group) in out.groups.iter().enumerate() {
            if let Some(s) = group.system {
                out.all[s].holds = Some(g);
            }
        }
        out.tie(vault, fields, &place);
        out.gather(vault, &homes, &place);
        Ok(out)
    }

    /// What each uses and mentions.
    fn tie(&mut self, vault: &Vault, fields: &Fields, place: &BTreeMap<usize, usize>) {
        for s in 0..self.all.len() {
            let index = self.all[s].index;
            let mut uses: BTreeSet<usize> = BTreeSet::new();
            for field in &fields.depends_on {
                let to = vault.linked(index, field).into_iter();
                uses.extend(to.filter_map(|i| place.get(&i).copied()).filter(|&t| t != s));
            }
            let note = &vault.notes[index];
            let mut why: BTreeMap<usize, String> = BTreeMap::new();
            for (link, words) in talks(&note.body, &fields.talks_to) {
                let Some(Target::Note(i)) = vault.resolve(&link) else {
                    continue;
                };
                let Some(&t) = place.get(&i).filter(|t| **t != s) else {
                    continue;
                };
                uses.insert(t);
                if !words.is_empty() {
                    let said = why.entry(t).or_default();
                    if !said.is_empty() {
                        said.push_str("; ");
                    }
                    said.push_str(&words);
                }
            }
            let named = |f: &str| f != fields.part_of && !fields.depends_on.iter().any(|d| d == f);
            let elsewhere = note
                .meta
                .iter()
                .filter(|(f, _)| named(f))
                .map(|(_, v)| v.as_str());
            let mut mentions = BTreeSet::new();
            for link in elsewhere.chain([note.body.as_str()]).flat_map(links) {
                if let Some(Target::Note(i)) = vault.resolve(&link)
                    && let Some(&t) = place.get(&i)
                    && t != s
                    && !uses.contains(&t)
                {
                    mentions.insert(t);
                }
            }
            for &t in &uses {
                self.all[t].used_by.push(s);
            }
            self.all[s].uses = uses.into_iter().collect();
            self.all[s].why = why;
            self.all[s].mentions = mentions.into_iter().collect();
        }
    }

    /// The other pages, each with the nearest system it belongs to.
    fn gather(&mut self, vault: &Vault, homes: &[Option<Home>], place: &BTreeMap<usize, usize>) {
        for page in (0..vault.notes.len()).filter(|i| !place.contains_key(i)) {
            let mut at = &homes[page];
            while let Some(Home::Note(i)) = at {
                if let Some(&s) = place.get(i) {
                    self.all[s].pages.push(page);
                    break;
                }
                at = &homes[*i];
            }
        }
        for s in &mut self.all {
            s.pages.sort_by_cached_key(|&i| title(vault, i).to_lowercase());
        }
    }

    pub fn named(&self, note: &str) -> Option<usize> {
        self.all.iter().position(|s| s.note == note)
    }

    /// Those at most this many steps from a system, whichever of the two uses the other, and itself.
    pub fn near(&self, s: usize, steps: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::from([s]);
        for _ in 0..steps {
            let next = out
                .iter()
                .flat_map(|&s| self.all[s].uses.iter().chain(&self.all[s].used_by));
            let next: BTreeSet<usize> = next.copied().collect();
            let before = out.len();
            out.extend(next);
            if out.len() == before {
                break;
            }
        }
        out
    }

    /// The groups round something in group `g`, that one first.
    pub fn around(&self, g: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(g, |&g| self.groups[g].parent)
    }

    /// The groups round a system, the outermost first, and its own when it has parts.
    fn chain(&self, s: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self.around(self.all[s].holds.or(self.all[s].inside)).collect();
        out.reverse();
        out
    }

    /// Groups that use each other in a circle, the shortest way round, each step as the two systems that
    /// make it and the group it leaves. A group is only held against those beside it, in the same frame.
    pub fn group_circles(&self) -> Vec<Vec<(usize, (usize, usize))>> {
        let mut steps: BTreeMap<usize, BTreeMap<usize, (usize, usize)>> = BTreeMap::new();
        for (s, of) in self.all.iter().enumerate() {
            let mine = self.chain(s);
            for &t in &of.uses {
                let theirs = self.chain(t);
                if let Some((&a, &b)) = mine.iter().zip(&theirs).find(|(a, b)| a != b) {
                    steps.entry(a).or_default().entry(b).or_insert((s, t));
                }
            }
        }
        let mut out = Vec::new();
        let mut told: BTreeSet<usize> = BTreeSet::new();
        for &start in steps.keys() {
            if told.contains(&start) {
                continue;
            }
            // The nearest first, each with the group it was reached from.
            let mut from: BTreeMap<usize, usize> = BTreeMap::new();
            let mut todo = VecDeque::from([start]);
            while let Some(g) = todo.pop_front() {
                for &next in steps.get(&g).into_iter().flat_map(|to| to.keys()) {
                    if let Entry::Vacant(e) = from.entry(next) {
                        e.insert(g);
                        todo.push_back(next);
                    }
                }
            }
            if !from.contains_key(&start) {
                continue;
            }
            let mut round = Vec::new();
            let mut at = start;
            loop {
                let before = from[&at];
                round.push((before, steps[&before][&at]));
                at = before;
                if at == start {
                    break;
                }
            }
            round.reverse();
            told.extend(round.iter().map(|(g, _)| *g));
            out.push(round);
        }
        out
    }

    /// Whether any system says what it uses.
    pub fn says_uses(&self) -> bool {
        self.all.iter().any(|s| !s.uses.is_empty())
    }
}

/// What the lists under these headings say: each note linked, and the words after it.
///
/// ```md
/// ## Talks to
///
/// - [[Tides]]: asks how high the water is
/// - [[Crew]], [[Hull damage]]: tells them of a storm
/// ```
///
/// Only a line that begins with its links counts. In any other a link may be there for some other reason.
fn talks(body: &str, headings: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(Vec<String>, String)> = Vec::new();
    // Whether the line before was part of a line of the list, which may go on over several.
    let mut open = false;
    for l in prose_lines(body) {
        let ours = |h: &str| headings.iter().any(|x| h.eq_ignore_ascii_case(x));
        let text = l.text.trim();
        if !l.heading.is_some_and(ours) || text.is_empty() {
            open = false;
            continue;
        }
        let item = ["- ", "* ", "+ "].iter().find_map(|b| text.strip_prefix(b));
        match item.map(linked) {
            Some((links, words)) => {
                open = !links.is_empty();
                if open {
                    out.push((links, plain(words)));
                }
            }
            None if open && l.text.starts_with([' ', '\t']) => {
                if let Some((_, words)) = out.last_mut() {
                    *words = format!("{words} {}", plain(text)).trim().to_string();
                }
            }
            None => open = false,
        }
    }
    let each = |(links, words): (Vec<String>, String)| links.into_iter().map(move |l| (l, words.clone()));
    out.into_iter().flat_map(each).collect()
}

/// The links a line begins with, and what comes after them.
fn linked(item: &str) -> (Vec<String>, &str) {
    let mut found = Vec::new();
    let mut rest = item;
    loop {
        let at = rest.trim_start_matches(['*', '_', ',', '&', ' ']);
        let at = at
            .strip_prefix("and ")
            .unwrap_or(at)
            .trim_start_matches(['*', '_', ' ']);
        let Some(end) = at.find("]]").filter(|_| at.starts_with("[[")) else {
            break;
        };
        found.extend(links(&at[..end + 2]));
        rest = &at[end + 2..];
    }
    (
        found,
        rest.trim_start_matches(['*', '_', ':', '-', '–', '—', ' ']),
    )
}

/// Text as it reads, without its marks.
fn plain(text: &str) -> String {
    plain_links(text)
        .replace("**", "")
        .replace('`', "")
        .trim()
        .to_string()
}

/// Whether what a note belongs to belongs, in the end, to that note.
fn leads_back(homes: &[Option<Home>], note: usize) -> bool {
    let mut at = note;
    let mut seen = BTreeSet::new();
    while let Some(Home::Note(next)) = &homes[at] {
        if *next == note {
            return true;
        }
        if !seen.insert(*next) {
            return false;
        }
        at = *next;
    }
    false
}
