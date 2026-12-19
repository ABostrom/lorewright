//! Moving between maps (world, city, district), giving a place a map, and smart region fill.

use std::path::Path;

use gpui_kit::*;
use lorewright_build::atlas::Atlas;
use lorewright_build::map::Feature;

use super::MapView;

impl MapView {
    pub(super) fn show_current(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.current_place(cx).map(|p| p.feature.label_at()) {
            self.centre_on(at);
            return;
        }
        // Not on this map: if it is on another, go there (unless edits here are unsaved).
        let name = {
            let lore = self.lore.read(cx);
            let Some(i) = lore.current else { return };
            let Some(v) = lore.vault.as_ref() else { return };
            v.notes[i].stem.clone()
        };
        let here = self.atlas.maps.get(self.at);
        if self.map.is_none()
            || !self.changed.is_empty()
            || self.drawing.is_some()
            || here.is_some_and(|m| m.of.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(&name)))
        {
            return;
        }
        if let Some(&k) = self.atlas.holding(&name).first()
            && k != self.at
        {
            self.open_map(k, cx);
        }
    }

    /// Show map `i` of the atlas.
    pub(super) fn open_map(&mut self, i: usize, cx: &mut Context<Self>) {
        if i == self.at && self.map.is_some() {
            return;
        }
        let Some(m) = self.atlas.maps.get(i) else { return };
        if !self.changed.is_empty() {
            self.note = format!("Save (or undo) your edits on this map before going to {}", m.name);
            cx.notify();
            return;
        }
        self.at_data = Some(m.data.clone());
        self.drawing = None;
        self.filling = None;
        self.picked = None;
        self.grab = None;
        self.undo.clear();
        self.redo.clear();
        self.pixels = None;
        self.note = String::new();
        self.map = None;
        self.load(cx);
        // A new map starts fitted to the view.
        self.zoom = 0.;
    }

    /// Give the place `name` a map of its own from a picture the user picks.
    pub(super) fn add_map(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(format!("A map picture for {name}").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(pic) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |v: &mut MapView, cx| {
                match lorewright_build::atlas::create(&root, &name, &pic) {
                    Ok(data) => {
                        if v.changed.is_empty() {
                            v.at_data = Some(data);
                            v.map = None;
                            v.undo.clear();
                            v.redo.clear();
                            v.zoom = 0.;
                        }
                        v.note =
                            format!("{name} has a map of its own: place its districts and buildings on it");
                        v.load(cx);
                    }
                    Err(e) => v.note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Smart region fill at `at`: the painted region there becomes the filling place's area.
    pub(super) fn fill_at(&mut self, at: [f64; 2], cx: &mut Context<Self>) {
        let Some(name) = self.filling.clone() else { return };
        let Some(path) = self.map.as_ref().map(|m| m.image.clone()) else {
            return;
        };
        if self.tracing {
            return;
        }
        self.tracing = true;
        self.note = format!("Filling {name}…");
        let have = self.pixels.clone();
        let spread = self.spread;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_spawn(async move {
                    let img = match have {
                        Some(i) => i,
                        None => std::sync::Arc::new(lorewright_build::trace::open(&path)?),
                    };
                    let f = lorewright_build::fill::fill(&img, at, spread, 0.35)?;
                    Ok::<_, String>((img, f))
                })
                .await;
            let _ = this.update(cx, |this: &mut MapView, cx| {
                this.tracing = false;
                match r {
                    Ok((img, f)) => {
                        this.pixels = Some(img);
                        this.checkpoint();
                        let mut feats = this.features();
                        let label = match feats.get(&name) {
                            Some(Feature::Area { label, .. } | Feature::Line { label, .. }) => *label,
                            _ => None,
                        };
                        feats.insert(
                            name.clone(),
                            Feature::Area {
                                parts: vec![f.corners.clone()],
                                label,
                            },
                        );
                        this.changed.insert(name.clone());
                        this.filling = None;
                        this.note = format!(
                            "Filled {name}: {} corners. Drag them to tidy it, or Undo and click again",
                            f.corners.len()
                        );
                        this.set_features(feats, cx);
                    }
                    Err(e) => this.note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// Pin each named place on the own map of the first place it sits in that has one (a building
/// made inside a town goes on the town's map). Gives "name (map)" for each one placed.
pub fn place_on_own_maps(root: &Path, made: &[(String, Vec<String>)]) -> Vec<String> {
    let atlas = Atlas::load(root);
    let mut out = Vec::new();
    for (name, parents) in made {
        let Some(map_of) = parents.iter().find(|p| atlas.of_place(p).is_some()) else {
            continue;
        };
        if !atlas.holding(name).is_empty() {
            continue;
        }
        if lorewright_build::atlas::place_new(root, map_of, name, None).is_ok() {
            out.push(format!("{name} ({map_of})"));
        }
    }
    out
}
