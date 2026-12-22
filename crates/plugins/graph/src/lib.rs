//! The graph plugin: the notes around the current one, what it links to and what links to it.
//!
//! The link maths is here with no UI, so other front ends can use it. The panel is in `panel`.

use std::collections::HashMap;

use lorewright_core::vault::{Target, Vault};
use lorewright_plugin::{Info, Kind, Plugin};

mod cli;
mod panel;
pub mod walk;

pub struct Graph;

/// The plugin, for the app's list.
pub static GRAPH: Graph = Graph;

impl Plugin for Graph {
    fn info(&self) -> Info {
        Info::new(
            "graph",
            "Graph",
            "The notes around the current one, who refers to it, and the chains of links between notes",
            Kind::View,
        )
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn recipes(&self) -> &'static str {
        r#"lorewright refs "One note" --names            # who links to it (two notes: who links to both)
lorewright refs "One note"                    # the same with the field, or the sentence, of each link
lorewright around "One note" --depth 2 --names # everything within two links of it
lorewright chains "One note" "Another"        # how two notes are connected
lorewright find "two words" --names           # notes with these words; without --names, the lines
lorewright find who betrayed the reeve        # no such line? the notes that come nearest"#
    }
}

/// How notes are linked, both ways, and through which frontmatter fields.
///
/// A vault of twenty thousand notes has a few hundred thousand links, so each is kept as two numbers,
/// the other note and the field, in one list for each direction.
#[derive(Default)]
pub struct Links {
    /// The fields links are written in, in order: [`BODY`], for the text, comes first.
    fields: Vec<String>,
    /// For each note, the notes it links to.
    out: Side,
    /// For each note, the notes that link to it.
    inc: Side,
    /// For each note, how many others it is linked with, either way.
    wide: Vec<u32>,
}

/// The links of every note in one direction, note by note.
#[derive(Default)]
struct Side {
    /// Where each note's links begin in `links`, and after the last note, where they end.
    from: Vec<u32>,
    /// The other note and the field, an index into [`Links::fields`]: in order, each pair once.
    links: Vec<(u32, u16)>,
}

impl Side {
    /// From every link as (this note, other note, field), in order.
    fn of(notes: usize, all: impl Iterator<Item = (u32, u32, u16)>) -> Side {
        let mut side = Side {
            from: vec![0; notes + 1],
            links: Vec::with_capacity(all.size_hint().0),
        };
        for (i, j, f) in all {
            side.links.push((j, f));
            side.from[i as usize + 1] += 1;
        }
        for i in 0..notes {
            side.from[i + 1] += side.from[i];
        }
        side
    }

    fn at(&self, i: usize) -> &[(u32, u16)] {
        &self.links[self.from[i] as usize..self.from[i + 1] as usize]
    }

    /// The part of note `i`'s links that are with `j`.
    fn with(&self, i: usize, j: usize) -> &[(u32, u16)] {
        let all = self.at(i);
        let start = all.partition_point(|l| (l.0 as usize) < j);
        let end = all.partition_point(|l| l.0 as usize <= j);
        &all[start..end]
    }
}

/// How a link written in a note's text is named in [`Links::fields`].
pub const BODY: &str = "";

/// [`BODY`]'s place among the fields.
const TEXT: u16 = 0;

impl Links {
    /// Every link in every note, frontmatter and body.
    pub fn of(v: &Vault) -> Self {
        let mut names: Vec<&str> = vec![BODY];
        let mut ids: HashMap<&str, u16> = HashMap::from([(BODY, TEXT)]);
        let mut all: Vec<(u32, u32, u16)> = Vec::new();
        for (i, n) in v.notes.iter().enumerate() {
            let fields = n.meta.iter().map(|(k, val)| (k.as_str(), val.as_str()));
            for (field, text) in fields.chain([(BODY, n.body.as_str())]) {
                lorewright_core::note::each_link(text, |t| {
                    if let Some(Target::Note(j)) = v.resolve(t)
                        && j != i
                    {
                        let next = names.len() as u16;
                        let id = *ids.entry(field).or_insert(next);
                        // Past sixty thousand different fields, a link is only a link.
                        if id == next && next < u16::MAX {
                            names.push(field);
                        }
                        let id = if (id as usize) < names.len() { id } else { TEXT };
                        all.push((i as u32, j as u32, id));
                    }
                });
            }
        }
        // Number the fields in the order of their names, which is how they are listed.
        let mut order: Vec<usize> = (0..names.len()).collect();
        order.sort_unstable_by_key(|&k| names[k]);
        let mut place = vec![0u16; names.len()];
        for (at, &k) in order.iter().enumerate() {
            place[k] = at as u16;
        }
        for l in &mut all {
            l.2 = place[l.2 as usize];
        }
        all.sort_unstable();
        all.dedup();
        let out = Side::of(v.notes.len(), all.iter().copied());
        for l in &mut all {
            (l.0, l.1) = (l.1, l.0);
        }
        all.sort_unstable();
        let inc = Side::of(v.notes.len(), all.iter().copied());
        let mut links = Links {
            fields: order.into_iter().map(|k| names[k].to_string()).collect(),
            out,
            inc,
            wide: Vec::new(),
        };
        links.wide = (0..v.notes.len()).map(|i| links.near(i).count() as u32).collect();
        links
    }

    /// The notes linked with `i`, either way, each once and in order.
    pub fn near(&self, i: usize) -> impl Iterator<Item = usize> {
        let (mut a, mut b) = (self.out.at(i), self.inc.at(i));
        std::iter::from_fn(move || {
            let next = match (a.first(), b.first()) {
                (Some(x), Some(y)) => x.0.min(y.0),
                (x, y) => x.or(y)?.0,
            };
            a = &a[a.iter().take_while(|l| l.0 == next).count()..];
            b = &b[b.iter().take_while(|l| l.0 == next).count()..];
            Some(next as usize)
        })
    }

    /// How many notes are linked with `i`, either way.
    pub fn width(&self, i: usize) -> usize {
        self.wide[i] as usize
    }

    /// The notes `i` links to, each once and in order.
    pub fn out(&self, i: usize) -> impl Iterator<Item = usize> {
        Self::notes(self.out.at(i))
    }

    /// The notes that link to `i`, each once and in order.
    pub fn inc(&self, i: usize) -> impl Iterator<Item = usize> {
        Self::notes(self.inc.at(i))
    }

    fn notes(links: &[(u32, u16)]) -> impl Iterator<Item = usize> {
        links.chunk_by(|a, b| a.0 == b.0).map(|same| same[0].0 as usize)
    }

    /// The fields `a` links to `b` through ([`BODY`] first, for the text), in order.
    pub fn through(&self, a: usize, b: usize) -> impl Iterator<Item = &str> {
        self.out
            .with(a, b)
            .iter()
            .map(|l| self.fields[l.1 as usize].as_str())
    }

    /// The frontmatter fields linking two notes, in either direction.
    pub fn fields(&self, a: usize, b: usize) -> impl Iterator<Item = &str> {
        let either = self.out.with(a, b).iter().chain(self.inc.with(a, b));
        let mut ids: Vec<u16> = either.map(|l| l.1).filter(|f| *f != TEXT).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|f| self.fields[f as usize].as_str())
    }

    /// Does `a` link to `b` (not only `b` to `a`)?
    pub fn points(&self, a: usize, b: usize) -> bool {
        !self.out.with(a, b).is_empty()
    }

    /// Linked through a frontmatter field, not only mentioned in the text.
    pub fn typed(&self, a: usize, b: usize) -> bool {
        self.linked_by(a, b, |f| f != BODY)
    }

    /// Linked, either way, through a field that `by` takes ([`BODY`] for the text).
    pub fn linked_by(&self, a: usize, b: usize, by: impl Fn(&str) -> bool) -> bool {
        let mut either = self.out.with(a, b).iter().chain(self.inc.with(a, b));
        either.any(|l| by(&self.fields[l.1 as usize]))
    }
}

/// The trait a note is grouped under: its first, or "note".
pub fn first_trait(v: &Vault, i: usize) -> String {
    v.notes[i]
        .traits
        .first()
        .cloned()
        .unwrap_or_else(|| "note".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_know_their_fields() {
        let root = std::env::temp_dir().join(format!("lw-graph-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let write = |name: &str, text: &str| std::fs::write(root.join(format!("{name}.md")), text).unwrap();
        write(
            "Town",
            "---\ncomponents: [settlement]\nprovince: \"[[Vale]]\"\n---\nNear [[Hill]].\n",
        );
        write(
            "Vale",
            "---\ncomponents: [region]\nsettlements:\n  - \"[[Town]]\"\n---\n",
        );
        write("Hill", "---\ncomponents: [range]\n---\n");
        let v = Vault::open(&root).unwrap();
        let ix = |n: &str| v.notes.iter().position(|x| x.stem == n).unwrap();
        let l = Links::of(&v);
        let (town, vale, hill) = (ix("Town"), ix("Vale"), ix("Hill"));
        let mut both = [vale, hill];
        both.sort();
        assert_eq!(l.near(town).collect::<Vec<_>>(), both);
        assert_eq!(l.near(hill).collect::<Vec<_>>(), [town], "links go both ways");
        assert_eq!((l.width(town), l.width(hill)), (2, 1));
        assert_eq!(l.inc(hill).collect::<Vec<_>>(), [town]);
        assert_eq!(l.out(hill).count(), 0);
        assert_eq!(l.through(town, hill).collect::<Vec<_>>(), [BODY]);
        assert_eq!(
            l.fields(vale, town).collect::<Vec<_>>(),
            ["province", "settlements"]
        );
        assert!(l.typed(town, vale));
        assert!(!l.typed(town, hill), "a mention in the text is not a typed link");
        let _ = std::fs::remove_dir_all(&root);
    }
}
