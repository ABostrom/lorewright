//! The graph plugin: the notes around the current one, what it links to and what links to it.
//!
//! The link maths is here with no UI, so other front ends can use it. The panel is in `panel`, as
//! plain data; `view`, behind the `ui` feature, is the gpui one it takes over from.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::vault::{Target, Vault};
use lorewright_plugin::{Info, Kind, Plugin};

mod cli;
mod panel;
#[cfg(feature = "ui")]
pub mod view;
pub mod walk;

pub struct Graph;

/// The plugin, for the app's list.
pub static GRAPH: Graph = Graph;

impl Plugin for Graph {
    fn info(&self) -> Info {
        Info {
            id: "graph",
            name: "Graph",
            about: "The notes around the current one, who refers to it, and the chains of links between notes",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn recipes(&self) -> &'static str {
        r#"lorewright refs "Greyvale" --json            # who links to it, and the sentence for each mention
lorewright around "Greyvale" --depth 2 --where character
lorewright chains "Aldric Vey" "Millford"    # how two notes are connected
lorewright find "salt road"                  # every line with these words, and its heading"#
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Graph {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: view::PANEL,
            label: "Graph",
            tooltip: "What the current note links to, and what links to it",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::EVERYTHING,
                    lorewright_plugin_ui::DockPlacement::Left,
                )
                .under(320.)]
            },
            takes: Some(lorewright_plugin_ui::Takes {
                place: "in graph",
                about: "Narrow the Graph to these notes: its rings, references and the notes chains pass through",
                picked: false,
            }),
            make: view::make,
        }]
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
        .components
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
