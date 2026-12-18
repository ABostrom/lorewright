//! The graph plugin: the notes around the current one, what it links to and what links to it.
//!
//! The link maths is here with no UI, so other front ends can use it; the desktop panel is in
//! [`view`] behind the `ui` feature.

use std::collections::BTreeSet;

use lorewright_core::vault::{Target, Vault};
use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Graph;

/// The plugin, for the app's list.
pub static GRAPH: Graph = Graph;

impl Plugin for Graph {
    fn info(&self) -> Info {
        Info {
            id: "graph",
            name: "Graph",
            about: "The notes around the current one, gathered by trait",
            kind: Kind::View,
            on_by_default: true,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Graph {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "GraphView",
            label: "Graph",
            tooltip: "What the current note links to, and what links to it",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}

/// Every link in a note, frontmatter and body, as note indices, both ways.
pub fn adjacency(v: &Vault) -> Vec<BTreeSet<usize>> {
    let mut adj = vec![BTreeSet::new(); v.notes.len()];
    for (i, n) in v.notes.iter().enumerate() {
        let mut targets = lorewright_core::note::links(&n.body);
        for (_, val) in &n.meta {
            targets.extend(lorewright_core::note::links(val));
        }
        for t in targets {
            if let Some(Target::Note(j)) = v.resolve(&t)
                && j != i
            {
                adj[i].insert(j);
                adj[j].insert(i);
            }
        }
    }
    adj
}

/// The trait a note is grouped under: its first, or "note".
pub fn first_trait(v: &Vault, i: usize) -> String {
    v.notes[i]
        .components
        .first()
        .cloned()
        .unwrap_or_else(|| "note".into())
}
