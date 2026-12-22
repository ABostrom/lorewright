//! Keeping an instance's copy of the vault in step: each call sends only what changed since the
//! instance was last told.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::sync::{Arc, Mutex};

use lorewright_core::{Note, Schema, Vault};

use crate::wit::lorewright::plugin::vault as wv;

/// What a vault holds, as hashes, by note path and in its order.
struct Contents {
    notes: Vec<(String, u64)>,
    at: HashMap<String, usize>,
    files: u64,
    planned: u64,
}

fn hash(t: impl Hash) -> u64 {
    // One seed for the whole run, so that hashes from different calls compare.
    static SEED: std::sync::LazyLock<std::hash::RandomState> = std::sync::LazyLock::new(Default::default);
    SEED.hash_one(t)
}

fn note_hash(n: &Note) -> u64 {
    hash((n.has_frontmatter, &n.meta, n.body_line, &n.body))
}

impl Contents {
    /// The contents of a vault; worked out once for each state it is in, whoever asks.
    fn of(v: &Vault) -> Arc<Contents> {
        static LAST: Mutex<Vec<(u64, Arc<Contents>)>> = Mutex::new(Vec::new());
        let known = |list: &[(u64, Arc<Contents>)]| {
            let hit = list.iter().find(|(stamp, _)| *stamp == v.stamp());
            hit.map(|(_, c)| c.clone())
        };
        if let Some(c) = known(&LAST.lock().unwrap_or_else(|e| e.into_inner())) {
            return c;
        }
        let notes: Vec<(String, u64)> = v.notes.iter().map(|n| (n.rel.clone(), note_hash(n))).collect();
        let c = Arc::new(Contents {
            at: notes
                .iter()
                .enumerate()
                .map(|(i, (rel, _))| (rel.clone(), i))
                .collect(),
            notes,
            files: hash(v.files()),
            planned: hash(planned(v)),
        });
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        // The vault now, one with a change in it, and the same two cut for a reader.
        if last.len() >= 4 {
            last.remove(0);
        }
        last.push((v.stamp(), c.clone()));
        c
    }
}

fn planned(v: &Vault) -> Vec<(String, Option<String>)> {
    let mut list: Vec<_> = v
        .planned_texts()
        .map(|(rel, t)| (rel.to_string(), t.map(str::to_string)))
        .collect();
    list.sort();
    list
}

/// What an instance was last told.
#[derive(Default)]
pub struct Told {
    stamp: u64,
    contents: Option<Arc<Contents>>,
    types: Option<u64>,
}

impl Told {
    /// What an instance told this needs to hear to have `v`. `docs`: where it sees the notes' folder.
    pub fn news(&mut self, v: &Vault, schema: Option<&Schema>, docs: &str) -> wv::News {
        let types = serde_json::to_string(&schema).unwrap_or_else(|_| "null".into());
        let types_now = hash(&types);
        let mut news = wv::News {
            fresh: false,
            docs: docs.into(),
            notes: Vec::new(),
            gone: Vec::new(),
            files: None,
            planned: None,
            types: (self.types != Some(types_now)).then_some(types),
            more: Vec::new(),
        };
        self.types = Some(types_now);
        if self.stamp == v.stamp() {
            return news;
        }
        let now = Contents::of(v);
        let before = self.contents.take();
        self.stamp = v.stamp();
        self.contents = Some(now.clone());
        let same_order = before.as_ref().is_some_and(|b| {
            // Its copy keeps its order, with new notes at the end; only then can it be patched.
            let kept = b
                .notes
                .iter()
                .map(|(rel, _)| rel)
                .filter(|rel| now.at.contains_key(*rel));
            let new = now
                .notes
                .iter()
                .map(|(rel, _)| rel)
                .filter(|rel| !b.at.contains_key(*rel));
            kept.chain(new).eq(now.notes.iter().map(|(rel, _)| rel))
        });
        match before.filter(|_| same_order) {
            Some(b) => {
                for (i, (rel, h)) in now.notes.iter().enumerate() {
                    if b.at.get(rel).is_none_or(|&j| b.notes[j].1 != *h) {
                        news.notes.push(note(&v.notes[i]));
                    }
                }
                news.gone = b
                    .notes
                    .iter()
                    .filter(|(rel, _)| !now.at.contains_key(rel))
                    .map(|(rel, _)| rel.clone())
                    .collect();
                news.files = (b.files != now.files).then(|| v.files());
                news.planned = (b.planned != now.planned).then(|| planned(v));
            }
            None => {
                news.fresh = true;
                news.notes = v.notes.iter().map(note).collect();
                news.files = Some(v.files());
                news.planned = Some(planned(v));
            }
        }
        news
    }
}

fn note(n: &Note) -> wv::Note {
    wv::Note {
        path: n.rel.clone(),
        frontmatter: n.has_frontmatter,
        fields: n.meta.clone(),
        body: n.body.clone(),
        body_line: n.body_line as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy kept the way the kit keeps one.
    fn take(copy: &mut Vault, news: wv::News) {
        let notes = news
            .notes
            .into_iter()
            .map(|n| Note::from_parts(n.path, n.frontmatter, n.fields, n.body_line as usize, n.body))
            .collect();
        if news.fresh {
            *copy = Vault::assemble("/vault".into(), news.docs.into(), notes, news.files.unwrap());
        } else {
            copy.sync(notes, &news.gone);
            if let Some(f) = news.files {
                copy.set_files(f);
            }
        }
        if let Some(p) = news.planned {
            copy.set_planned(p);
        }
    }

    fn shape(v: &Vault) -> Vec<String> {
        let line = |n: &Note| format!("{} {:?} {} {}", n.rel, n.meta, n.body_line, n.body);
        v.notes.iter().map(line).collect()
    }

    #[test]
    fn a_copy_stays_the_same_and_hears_only_what_changed() {
        let mut v = Vault::empty();
        v.put_many([
            ("A.md", Some("---\nrole: smith\n---\nHello")),
            ("B.md", Some("b")),
            ("C.md", Some("c")),
        ]);
        let (mut told, mut copy) = (Told::default(), Vault::empty());
        let mut hear = |v: &Vault, copy: &mut Vault| {
            let news = told.news(v, None, "/vault/docs");
            let size = (news.fresh, news.notes.len(), news.gone.len());
            take(copy, news);
            assert_eq!(shape(copy), shape(v));
            size
        };
        assert_eq!(hear(&v, &mut copy), (true, 3, 0));
        assert_eq!(hear(&v, &mut copy), (false, 0, 0));
        // A copy with a change in it, then the vault itself again.
        let mut next = v.clone();
        next.put_many([("B.md", Some("b2")), ("A.md", None), ("D.md", Some("d"))]);
        assert_eq!(hear(&next, &mut copy), (false, 2, 1));
        // `A` belongs first again, which only a fresh start gives.
        assert_eq!(hear(&v, &mut copy), (true, 3, 0));
        assert_eq!(copy.index_of("A.md"), Some(0));
    }
}
