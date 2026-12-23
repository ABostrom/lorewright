//! What a panel's view needs from the app, and what the panels share with one another.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::*;
use lorewright_panel::{Around, Found, Taker, Takes};
use lorewright_plugin::Job;
use lorewright_plugin_ui::{HostRef, ViewId};

use crate::runner::World;

/// What the app knows of the panels that a [`lorewright_plugin_ui::Host`] doesn't say.
pub trait Seats: 'static {
    /// The dock name of the panel in `role`.
    fn seat(&self, role: &str) -> Option<ViewId>;
    /// The role of the panel at `seat`.
    fn role(&self, seat: ViewId) -> String;
    fn job(&self, plugin: &str, name: &str) -> Option<Job>;
}

/// Where a panel is and what it can reach.
#[derive(Clone)]
pub struct Env {
    pub host: HostRef,
    pub seats: Rc<dyn Seats>,
    /// The plugin the panel is from.
    pub plugin: &'static str,
    /// That plugin's name, as people know it: its dialogs carry it.
    pub plugin_name: &'static str,
    /// Its name in the dock, as saved layouts know it.
    pub seat: &'static str,
    /// The panel that shows a saved view when one is chosen elsewhere.
    pub shows_views: bool,
    /// The folder that keeps how panels were left; None keeps nothing.
    pub keeps: Option<PathBuf>,
    /// It stands in a note, in place of a block of its text: as tall as what it shows, on the note's
    /// own ground.
    pub inline: Option<Inline>,
}

/// The block a panel in a note stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inline {
    /// What is between its fences.
    pub text: String,
    /// The path of the note.
    pub note: String,
}

impl Env {
    /// What the panel sees of the app now; None with no vault open.
    pub fn world(&self, cx: &App) -> Option<World> {
        let (vault, schema) = self.host.shared_vault(cx)?;
        let note = self.host.current(cx).filter(|i| *i < vault.notes.len());
        let findings = note.map_or(Vec::new(), |i| self.findings(&vault.notes[i].rel, cx));
        let shared = Topics::read(&vault.root, cx).cloned().unwrap_or_default();
        let views = self.host.saved_views(cx).cloned().unwrap_or_default();
        let mut around = Around::default();
        around.takers = self.takers(cx);
        around.shared = shared;
        around.findings = findings;
        around.views = views;
        Some(World {
            vault,
            schema,
            note,
            around,
        })
    }

    pub fn findings(&self, rel: &str, cx: &App) -> Vec<Found> {
        let found = self.host.findings(rel, cx).iter();
        found
            .map(|p| {
                let shown = Found::new(p.kind, p.message.clone(), p.warning);
                shown.fix(p.id.clone(), p.fix.clone().unwrap_or_default())
            })
            .collect()
    }

    pub fn takers(&self, cx: &App) -> Vec<Taker> {
        let others = self.host.takers(cx).into_iter();
        others
            .filter(|t| t.view.0 != self.seat)
            .map(|t| {
                let takes = Takes::new(t.takes.place, t.takes.about);
                Taker::new(
                    self.seats.role(t.view),
                    if t.takes.picked { takes.picked() } else { takes },
                )
            })
            .collect()
    }
}

/// The values panels share, as JSON by `<plugin>/<topic>`, for each vault that has been open.
#[derive(Default)]
pub struct Topics(HashMap<PathBuf, BTreeMap<String, String>>);

/// The topic that changed.
impl EventEmitter<Arc<str>> for Topics {}

struct Held(Entity<Topics>);
impl Global for Held {}

impl Topics {
    pub(crate) fn entity(cx: &mut App) -> Entity<Topics> {
        if !cx.has_global::<Held>() {
            let topics = cx.new(|_| Topics::default());
            cx.set_global(Held(topics));
        }
        cx.global::<Held>().0.clone()
    }

    pub fn read<'a>(root: &std::path::Path, cx: &'a App) -> Option<&'a BTreeMap<String, String>> {
        cx.try_global::<Held>()?.0.read(cx).0.get(root)
    }

    /// Share a value, or with None take it back. The panels hear of it.
    pub fn set(root: PathBuf, topic: String, json: Option<String>, cx: &mut App) {
        Self::entity(cx).update(cx, |t, cx| {
            let here = t.0.entry(root).or_default();
            match json {
                Some(json) => here.insert(topic.clone(), json),
                None => here.remove(&topic),
            };
            cx.emit(topic.as_str().into());
        });
    }
}
