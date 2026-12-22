//! The graph plugin: the notes around the current one, what it links to and what links to it.
//!
//! The link maths is here with no UI, so other front ends can use it. The panel is in `panel`.

use std::collections::{BTreeMap, BTreeSet};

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
        r#"lorewright refs "One note" --json            # who links to it, and the sentence for each mention
lorewright around "One note" --depth 2           # everything within two links of it
lorewright chains "One note" "Another"       # how two notes are connected
lorewright find "two words"                  # every line with these words, best notes first
lorewright find who betrayed the reeve       # no such line? the notes that come nearest
lorewright around "One note" --depth 1 --json    # the rest of an answer is often one link from the best match"#
    }
}

/// How notes are linked, both ways, and through which frontmatter fields.
#[derive(Default)]
pub struct Links {
    /// Linked notes for each note, both ways.
    pub adj: Vec<BTreeSet<usize>>,
    /// The fields a pair is linked through, keyed (lower, higher). [`BODY`] for a link in the text.
    via: BTreeMap<(usize, usize), BTreeSet<String>>,
    /// For each note, the notes it links to and through which fields ([`BODY`] for the text).
    pub out: Vec<BTreeMap<usize, BTreeSet<String>>>,
    /// For each note, the notes that link to it and through which of their fields.
    pub inc: Vec<BTreeMap<usize, BTreeSet<String>>>,
}

/// How a link written in a note's text is named in [`Links::fields`].
pub const BODY: &str = "";

impl Links {
    /// Every link in every note, frontmatter and body.
    pub fn of(v: &Vault) -> Self {
        let mut links = Links {
            adj: vec![BTreeSet::new(); v.notes.len()],
            via: BTreeMap::new(),
            out: vec![BTreeMap::new(); v.notes.len()],
            inc: vec![BTreeMap::new(); v.notes.len()],
        };
        for (i, n) in v.notes.iter().enumerate() {
            let body = lorewright_core::note::links(&n.body)
                .into_iter()
                .map(|t| (BODY, t));
            let meta = n.meta.iter().flat_map(|(k, val)| {
                lorewright_core::note::links(val)
                    .into_iter()
                    .map(move |t| (k.as_str(), t))
            });
            for (field, t) in meta.chain(body) {
                if let Some(Target::Note(j)) = v.resolve(&t)
                    && j != i
                {
                    links.adj[i].insert(j);
                    links.adj[j].insert(i);
                    links
                        .via
                        .entry((i.min(j), i.max(j)))
                        .or_default()
                        .insert(field.to_string());
                    links.out[i].entry(j).or_default().insert(field.to_string());
                    links.inc[j].entry(i).or_default().insert(field.to_string());
                }
            }
        }
        links
    }

    /// The frontmatter fields linking two notes, in either direction.
    pub fn fields(&self, a: usize, b: usize) -> impl Iterator<Item = &str> {
        self.via
            .get(&(a.min(b), a.max(b)))
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(|f| *f != BODY)
    }

    /// Does `a` link to `b` (not only `b` to `a`)?
    pub fn points(&self, a: usize, b: usize) -> bool {
        self.out[a].contains_key(&b)
    }

    /// Linked through a frontmatter field, not only mentioned in the text.
    pub fn typed(&self, a: usize, b: usize) -> bool {
        self.fields(a, b).next().is_some()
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
        assert_eq!(l.adj[town], BTreeSet::from([vale, hill]));
        assert_eq!(l.adj[hill], BTreeSet::from([town]), "links go both ways");
        assert_eq!(
            l.fields(vale, town).collect::<Vec<_>>(),
            ["province", "settlements"]
        );
        assert!(l.typed(town, vale));
        assert!(!l.typed(town, hill), "a mention in the text is not a typed link");
        let _ = std::fs::remove_dir_all(&root);
    }
}
