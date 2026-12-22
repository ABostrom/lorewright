//! The handout plugin: a handout note (the `handout` component) laid out as a page to give the
//! players, and written out as HTML, PDF or a picture. [`handout`] picks what goes on the paper
//! and keeps the GM's parts off it, [`page`] lays it out, [`export`] writes it. The CLI gets
//! `lorewright handout` and `lorewright handouts` (`cli`); the app gets the Handout panel (`panel`, as
//! plain data; `view`, behind the `ui` feature, is the gpui one it takes over from).

mod cli;
pub mod export;
pub mod handout;
mod jobs;
pub mod page;
mod panel;
#[cfg(feature = "ui")]
pub mod view;

use lorewright_core::{Vault, vault::Target};
use lorewright_handout_api as api;
use lorewright_plugin::contract::{Contract, Use};
use lorewright_plugin::{Command, Info, Job, Kind, Needs, Plugin};

pub use handout::{Handout, is_handout};

pub struct HandoutPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static HANDOUT: HandoutPlugin = HandoutPlugin;

impl Plugin for HandoutPlugin {
    fn info(&self) -> Info {
        Info {
            id: "handout",
            name: "Handouts",
            about: "Handout notes as pages for the players: printed, as a PDF or as a picture, with the GM's parts kept off",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }

    fn services(&self) -> Vec<lorewright_plugin::Service> {
        vec![lorewright_handout_api::PAGES.offer(&PAGES)]
    }

    fn uses(&self) -> Vec<lorewright_plugin::contract::Use> {
        vec![lorewright_map_api::places::PICTURE.used("The map on a map handout")]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(api::NAME, api::VERSION, "Handout notes as pages to print")
                .answer(&api::ALL_PAGES, |seat, _| Ok(every_page(seat.vault))),
        ]
    }

    fn uses(&self) -> Vec<Use> {
        vec![lorewright_print_api::PAGE.used("Handouts as PDFs and pictures")]
    }

    fn needs(&self) -> Needs {
        Needs {
            // A handout's pictures can be anywhere in the vault.
            read: &["*"],
            write: &[export::FOLDER],
        }
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        jobs::jobs()
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for HandoutPlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "HandoutView",
            label: "Handout",
            tooltip: "The open handout as the players will get it: print it, or export a PDF or a picture",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: &[],
            takes: None,
            make: view::make,
        }]
    }
}

/// The service other plugins read (`handout.pages`).
static PAGES: lorewright_handout_api::PageService = lorewright_handout_api::PageService {
    is_handout,
    html: |v, i| own_page(v, &Handout::read(v, i)),
};

/// What the contract `lorewright.handouts` answers.
fn every_page(vault: &Vault) -> Vec<api::Page> {
    (vault.notes.iter().enumerate())
        .filter(|(_, n)| is_handout(n))
        .map(|(i, n)| api::Page {
            note: n.rel.clone(),
            html: own_page(vault, &Handout::read(vault, i)),
        })
        .collect()
}

/// A handout as its page: its own style, titled as that style is, on the vault's paper.
fn own_page(vault: &Vault, h: &Handout) -> String {
    let style = page::style_for(&h.format);
    page::html(vault, h, style, titled(style), page::paper(&vault.root))
}

/// Whether a style prints the note's name at the top unless told otherwise: notices, guides and
/// plain pages do; letters and maps don't (their note's name is the GM's label, not written on them).
pub fn titled(style: &str) -> bool {
    matches!(style, "notice" | "guide" | "plain")
}

/// The handout notes note `i` links to in its text, in order: a session plan's handouts.
pub fn linked_handouts(vault: &Vault, i: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for t in lorewright_core::note::links(&vault.notes[i].body) {
        let t = t.split('#').next().unwrap_or(&t).trim().to_string();
        if let Some(Target::Note(k)) = vault.resolve(&t)
            && k != i
            && is_handout(&vault.notes[k])
            && !out.contains(&k)
        {
            out.push(k);
        }
    }
    out
}

/// Why a handout shouldn't be written unseen: a plugin that would have kept part of it back is off.
pub(crate) fn refusal(h: &Handout) -> Option<String> {
    (!h.unkept.is_empty()).then(|| {
        format!(
            "refusing to write a handout: {} is off, so the players would read what it keeps back in {}.\nSwitch it back on (the Plugins page, or .lorewright/plugins.toml)",
            h.unkept.join(" and "),
            h.name
        )
    })
}

/// Write handout `i` in its own style, to its default place, unless it would give away what a plugin
/// that is off keeps back. The returned path is where it went.
pub fn export_one(vault: &Vault, i: usize, kind: export::Kind) -> Result<std::path::PathBuf, String> {
    let h = Handout::read(vault, i);
    if let Some(why) = refusal(&h) {
        return Err(why);
    }
    let root = &vault.root;
    export::write_in_vault(&own_page(vault, &h), root, &h.name, kind, page::paper(root))
}

/// The campaigns handouts can belong to: folders under `Story/` holding a note with the
/// `campaign` component, by folder name (what a handout's `campaign:` holds).
pub fn campaigns(vault: &Vault) -> Vec<String> {
    let mut out: Vec<String> = vault
        .notes
        .iter()
        .filter(|n| n.components.iter().any(|c| c == "campaign"))
        .filter_map(|n| {
            let rest = n.rel.strip_prefix("Story/")?;
            let (dir, _) = rest.split_once('/')?;
            Some(dir.to_string())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The text of a new handout drawn from note `i`: what the website would show of it (the GM's
/// parts cut), inside a "For the players" callout, for the GM to trim.
pub fn draft_body(vault: &Vault, i: usize, title: &str) -> String {
    let note = &vault.notes[i];
    let public = handout::cut_hidden(&note.body);
    let mut lines: Vec<&str> = public.split('\n').collect();
    if let Some(k) = lines.iter().position(|l| l.starts_with("# ")) {
        lines.remove(k);
    }
    let text = lines.join("\n");
    let quoted: Vec<String> = text
        .trim()
        .split('\n')
        .map(|l| {
            if l.is_empty() {
                ">".to_string()
            } else {
                format!("> {l}")
            }
        })
        .collect();
    format!(
        "# {title}\n\n> [!quote] For the players\n{}\n\n## Behind the Screen\n",
        quoted.join("\n")
    )
}

/// A list for one line: the first few, and how many more (`--json` has them all).
pub fn some(names: &[String]) -> String {
    const SHOW: usize = 8;
    if names.len() <= SHOW {
        return names.join(", ");
    }
    format!("{} and {} more", names[..SHOW].join(", "), names.len() - SHOW)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_plugin::Plugins;
    use lorewright_plugin::contract::Seat;

    #[test]
    fn every_handout_comes_as_a_page_without_the_gms_parts() {
        let mut vault = Vault::empty();
        let letter = "---\ncomponents: [handout]\nformat: letter\n---\n# Letter\n\nSealed.\n\n\
                      > [!quote] For the players\n> Come at once.\n\n## Behind the Screen\nA trap.\n";
        vault.put_many([
            ("Story/Letter.md", Some(letter)),
            ("Edda.md", Some("# Edda\n\nNo handout.\n")),
        ]);
        let on = Plugins::new(vec![&HANDOUT, &lorewright_gm_notes::GM_NOTES]);
        let pages = on.installed(&Default::default(), None).with(|| {
            let seat = Seat::new(&vault, None);
            api::ALL_PAGES.ask(&seat, &api::Pages {}).unwrap()
        });
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].note, "Story/Letter.md");
        assert!(pages[0].html.contains("Come at once."));
        for kept in ["Sealed", "A trap"] {
            assert!(!pages[0].html.contains(kept), "{kept}");
        }
    }
}
