//! Editing the map: drawing, dragging, corners, branches, undo, and saving.

use std::collections::BTreeMap;

use crate::map::Feature;
use gpui_kit::*;
use lorewright_core::vault::Target;

use super::{Drawing, Grab, MapView, Place, Shape, Snap};

/// Move a place, one corner of it, or (with `label`) only its name, by `d` (map fractions).
pub(super) fn shift(f: &mut Feature, d: [f64; 2], vertex: Option<(usize, usize)>, label: bool) {
    let mv = |p: &mut [f64; 2]| {
        p[0] = (p[0] + d[0]).clamp(0., 1.);
        p[1] = (p[1] + d[1]).clamp(0., 1.);
    };
    let middle = f.label_at();
    match f {
        Feature::Point { at } => mv(at),
        Feature::Line { parts, label: l } | Feature::Area { parts, label: l } => match vertex {
            _ if label => mv(l.get_or_insert(middle)),
            Some((part, k)) => {
                // Move every corner sitting on this one too, so branches stay joined.
                if let Some(old) = parts.get(part).and_then(|pp| pp.get(k)).copied() {
                    parts.iter_mut().flatten().filter(|p| **p == old).for_each(mv)
                }
            }
            None => {
                parts.iter_mut().flatten().for_each(mv);
                if let Some(l) = l {
                    mv(l)
                }
            }
        },
    }
}

/// Put a line's or area's name back in its middle.
pub(super) fn reset_label(f: &mut Feature) -> bool {
    match f {
        Feature::Line { label, .. } | Feature::Area { label, .. } => label.take().is_some(),
        Feature::Point { .. } => false,
    }
}

/// Round to four places, as the map file keeps them.
pub(super) fn round(p: [f64; 2]) -> [f64; 2] {
    let r = |v: f64| (v * 10000.).round() / 10000.;
    [r(p[0]), r(p[1])]
}

pub(super) fn round_all(f: &mut Feature) {
    match f {
        Feature::Point { at } => *at = round(*at),
        Feature::Line { parts, label } | Feature::Area { parts, label } => {
            parts.iter_mut().flatten().for_each(|p| *p = round(*p));
            if let Some(l) = label {
                *l = round(*l)
            }
        }
    }
}

impl MapView {
    /// While adding a branch, pull a click onto the shape it joins: onto a corner, or onto a
    /// side (remembering to add a corner there). Within a few pixels only.
    pub(super) fn snap(&mut self, at: [f64; 2]) -> [f64; 2] {
        let Some((w, h)) = self.content() else { return at };
        let Some(d) = &self.drawing else { return at };
        if !d.branch {
            return at;
        }
        let Some(Feature::Line { parts, .. } | Feature::Area { parts, .. }) = self
            .map
            .as_ref()
            .and_then(|m| m.places.iter().find(|p| p.name == d.name))
            .map(|p| &p.feature)
        else {
            return at;
        };
        let closed = d.shape == Shape::Area;
        let px_d = |a: [f64; 2], b: [f64; 2]| {
            (((a[0] - b[0]) * w as f64).powi(2) + ((a[1] - b[1]) * h as f64).powi(2)).sqrt()
        };
        let mut best: Option<Snap> = None;
        let mut offer = |dist: f64, pt: [f64; 2], side: Option<(usize, usize)>| {
            if dist <= 10. && best.is_none_or(|(b, _, _)| dist < b) {
                best = Some((dist, pt, side));
            }
        };
        for (pi, pp) in parts.iter().enumerate() {
            for q in pp {
                offer(px_d(*q, at) - 2., *q, None);
            }
            let n = pp.len();
            let sides = if closed && n > 2 { n } else { n.saturating_sub(1) };
            for k in 0..sides {
                let (a, b) = (pp[k], pp[(k + 1) % n]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx * dx + dy * dy;
                if len == 0. {
                    continue;
                }
                let t = (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len).clamp(0., 1.);
                let q = round([a[0] + t * dx, a[1] + t * dy]);
                if q != a && q != b {
                    offer(px_d(q, at), q, Some((pi, k)));
                }
            }
        }
        let Some((_, pt, side)) = best else { return at };
        if let (Some((part, after)), Some(d)) = (side, self.drawing.as_mut()) {
            d.joins.push((part, after, pt));
        }
        pt
    }

    /// Draw on to `at` along the painted map (a river's channel, a road), off the UI thread.
    pub(super) fn trace_to(&mut self, at: [f64; 2], cx: &mut Context<Self>) {
        let Some(from) = self.drawing.as_ref().and_then(|d| d.pts.last().copied()) else {
            return;
        };
        let Some(path) = self.map.as_ref().map(|m| m.image.clone()) else {
            return;
        };
        if self.tracing {
            return;
        }
        self.tracing = true;
        let have = self.pixels.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_spawn(async move {
                    let img = match have {
                        Some(i) => i,
                        None => std::sync::Arc::new(crate::trace::open(&path)?),
                    };
                    let pts = crate::trace::trace(&img, from, at);
                    Ok::<_, String>((img, pts))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.tracing = false;
                match r {
                    Ok((img, pts)) => {
                        this.pixels = Some(img);
                        if let Some(d) = this.drawing.as_mut()
                            && d.pts.last() == Some(&from)
                        {
                            // Keep the clicked end exact (it may sit on a joined corner).
                            let n = pts.len();
                            d.pts
                                .extend(pts.into_iter().skip(1).take(n.saturating_sub(2)).map(round));
                            d.pts.push(at);
                            d.stops.push(d.pts.len());
                        }
                    }
                    Err(e) => this.note = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn features(&self) -> BTreeMap<String, Feature> {
        self.map
            .as_ref()
            .map(|m| {
                m.places
                    .iter()
                    .map(|p| (p.name.clone(), p.feature.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Replace every place, linking each to its note.
    pub(super) fn set_features(&mut self, feats: BTreeMap<String, Feature>, cx: &mut Context<Self>) {
        let Some(vault) = self.host.vault(cx) else { return };
        let places: Vec<Place> = feats
            .into_iter()
            .map(|(name, feature)| {
                let note = match vault.resolve(&name) {
                    Some(Target::Note(i)) => Some(i),
                    _ => None,
                };
                let traits = note
                    .map(|i| vault.notes[i].components.clone())
                    .unwrap_or_default();
                Place {
                    name,
                    feature,
                    note,
                    traits,
                }
            })
            .collect();
        if let Some(m) = self.map.as_mut() {
            m.places = places;
        }
        self.picked = None;
        cx.notify();
    }

    /// Note down the map as it is, so the next change can be undone.
    pub(super) fn checkpoint(&mut self) {
        let snap = self.features();
        self.undo.push(snap);
        self.redo.clear();
    }

    pub(super) fn restore(&mut self, to: BTreeMap<String, Feature>, cx: &mut Context<Self>) {
        let now = self.features();
        for name in now.keys().chain(to.keys()) {
            if now.get(name) != to.get(name) {
                self.changed.insert(name.clone());
            }
        }
        self.set_features(to, cx);
    }

    pub(super) fn undo_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.features());
            self.restore(prev, cx);
        }
    }

    pub(super) fn redo_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.features());
            self.restore(next, cx);
        }
    }

    /// The current note's name and traits, and its place on the map if it has one.
    pub(super) fn current_note(&self, cx: &App) -> Option<(String, Vec<String>, Option<usize>)> {
        if self.deselected {
            return None;
        }
        let i = self.host.current(cx)?;
        let n = &self.host.vault(cx)?.notes[i];
        let place = self.map.as_ref()?.places.iter().position(|p| p.note == Some(i));
        Some((n.stem.clone(), n.components.clone(), place))
    }

    pub(super) fn start_drawing(&mut self, name: String, shape: Shape, branch: bool, cx: &mut Context<Self>) {
        // Drawing on from a picked end corner starts there.
        let from = self.picked.and_then(|(place, part, k)| {
            let p = self.map.as_ref()?.places.get(place)?;
            let Feature::Line { parts, .. } = &p.feature else {
                return None;
            };
            let pp = parts.get(part)?;
            (branch && p.name == name && (k == 0 || k + 1 == pp.len())).then(|| pp[k])
        });
        self.drawing = Some(Drawing {
            name,
            shape,
            stops: from.iter().map(|_| 1).collect(),
            pts: from.into_iter().collect(),
            branch,
            joins: Vec::new(),
        });
        self.picked = None;
        cx.notify();
    }

    /// Finish the shape being drawn and put it on the map (replacing any shape it had).
    pub(super) fn finish_drawing(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.take() else { return };
        let need = match d.shape {
            Shape::Point => 1,
            Shape::Line => 2,
            Shape::Area => 3,
        };
        if d.pts.len() < need {
            cx.notify();
            return;
        }
        if d.branch {
            self.checkpoint();
            let mut feats = self.features();
            let is_line = d.shape == Shape::Line;
            if let Some(Feature::Line { parts, .. } | Feature::Area { parts, .. }) = feats.get_mut(&d.name) {
                // A line drawn on from one of its ends simply grows longer.
                let start = d.pts[0];
                if is_line && let Some(pp) = parts.iter_mut().find(|pp| pp.last() == Some(&start)) {
                    pp.extend_from_slice(&d.pts[1..]);
                    self.changed.insert(d.name);
                    self.set_features(feats, cx);
                    return;
                }
                if is_line && let Some(pp) = parts.iter_mut().find(|pp| pp.first() == Some(&start)) {
                    pp.splice(0..0, d.pts[1..].iter().rev().copied());
                    self.changed.insert(d.name);
                    self.set_features(feats, cx);
                    return;
                }
                // Later sides first, so earlier insert positions stay right.
                let mut joins = d.joins.clone();
                joins.sort_by_key(|j| std::cmp::Reverse((j.0, j.1)));
                for (part, after, at) in joins {
                    if let Some(pp) = parts.get_mut(part) {
                        pp.insert(after + 1, at);
                    }
                }
                parts.push(d.pts);
            }
            self.changed.insert(d.name);
            self.set_features(feats, cx);
            return;
        }
        let feature = match d.shape {
            Shape::Point => Feature::Point { at: d.pts[0] },
            Shape::Line => Feature::Line {
                parts: vec![d.pts],
                label: None,
            },
            Shape::Area => Feature::Area {
                parts: vec![d.pts],
                label: None,
            },
        };
        self.checkpoint();
        let mut feats = self.features();
        feats.insert(d.name.clone(), feature);
        self.changed.insert(d.name);
        self.set_features(feats, cx);
    }

    pub(super) fn remove_place(&mut self, place: usize, cx: &mut Context<Self>) {
        let Some(name) = self
            .map
            .as_ref()
            .and_then(|m| m.places.get(place))
            .map(|p| p.name.clone())
        else {
            return;
        };
        self.checkpoint();
        let mut feats = self.features();
        feats.remove(&name);
        self.changed.insert(name);
        self.set_features(feats, cx);
    }

    /// Put a line's or area's name back in its middle.
    pub(super) fn centre_label(&mut self, place: usize, cx: &mut Context<Self>) {
        let before = self.features();
        if let Some(p) = self.map.as_mut().and_then(|m| m.places.get_mut(place))
            && reset_label(&mut p.feature)
        {
            self.changed.insert(p.name.clone());
            self.undo.push(before);
            self.redo.clear();
            cx.notify();
        }
    }

    /// Remove the picked corner, keeping a line at two corners and an area at three.
    pub(super) fn remove_corner(&mut self, cx: &mut Context<Self>) {
        let Some((place, part, k)) = self.picked else {
            return;
        };
        // A line keeps two corners and an area three; below that, a branch goes altogether
        // (unless it is the only one).
        let (keep, branches) = self
            .map
            .as_ref()
            .and_then(|m| m.places.get(place))
            .map(|p| match &p.feature {
                Feature::Line { parts, .. } => (parts.get(part).is_some_and(|pp| pp.len() > 2), parts.len()),
                Feature::Area { parts, .. } => (parts.get(part).is_some_and(|pp| pp.len() > 3), parts.len()),
                Feature::Point { .. } => (false, 0),
            })
            .unwrap_or((false, 0));
        if !keep {
            if branches > 1 {
                self.remove_part(place, part, cx);
            }
            return;
        }
        self.checkpoint();
        if let Some(p) = self.map.as_mut().and_then(|m| m.places.get_mut(place)) {
            if let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &mut p.feature {
                parts[part].remove(k);
            }
            self.changed.insert(p.name.clone());
        }
        self.picked = None;
        cx.notify();
    }

    /// Remove one branch (or piece) of a line or area, keeping at least one.
    pub(super) fn remove_part(&mut self, place: usize, part: usize, cx: &mut Context<Self>) {
        let ok = self.map.as_ref().and_then(|m| m.places.get(place)).is_some_and(|p| {
            matches!(&p.feature, Feature::Line { parts, .. } | Feature::Area { parts, .. } if parts.len() > 1 && part < parts.len())
        });
        if !ok {
            return;
        }
        self.checkpoint();
        if let Some(p) = self.map.as_mut().and_then(|m| m.places.get_mut(place)) {
            if let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &mut p.feature {
                parts.remove(part);
            }
            self.changed.insert(p.name.clone());
        }
        self.picked = None;
        cx.notify();
    }

    /// Start dragging a place, or a corner of it.
    pub(super) fn grab(
        &mut self,
        place: usize,
        vertex: Option<(usize, usize)>,
        label: bool,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.grab = Some(Grab {
            place,
            vertex,
            label,
            last: at,
            before: Some(self.features()),
        });
        self.dragged = 0.;
        self.picked = vertex.map(|(part, k)| (place, part, k));
        cx.notify();
    }

    /// Insert a corner at the middle of a side and start dragging it.
    pub(super) fn split(
        &mut self,
        place: usize,
        part: usize,
        after: usize,
        at: [f64; 2],
        pos: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let before = self.features();
        if let Some(p) = self.map.as_mut().and_then(|m| m.places.get_mut(place)) {
            if let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &mut p.feature {
                parts[part].insert(after + 1, at);
            }
            self.changed.insert(p.name.clone());
        }
        self.undo.push(before);
        self.redo.clear();
        self.grab = Some(Grab {
            place,
            vertex: Some((part, after + 1)),
            label: false,
            last: pos,
            before: None,
        });
        self.dragged = 0.;
        self.picked = Some((place, part, after + 1));
        cx.notify();
    }

    pub(super) fn drag_grab(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((w, h)) = self.content() else { return };
        let Some(g) = self.grab.as_mut() else { return };
        let d = pos - g.last;
        g.last = pos;
        self.dragged += f32::from(d.x).abs() + f32::from(d.y).abs();
        if self.dragged <= 3. {
            return;
        }
        if let Some(before) = g.before.take() {
            self.undo.push(before);
            self.redo.clear();
        }
        let (place, vertex, label) = (g.place, g.vertex, g.label);
        let delta = [(f32::from(d.x) / w) as f64, (f32::from(d.y) / h) as f64];
        if let Some(p) = self.map.as_mut().and_then(|m| m.places.get_mut(place)) {
            shift(&mut p.feature, delta, vertex, label);
            self.changed.insert(p.name.clone());
        }
        cx.notify();
    }

    pub(super) fn drop_grab(&mut self, cx: &mut Context<Self>) {
        if self.grab.take().is_some() {
            if let Some(m) = self.map.as_mut() {
                for p in &mut m.places {
                    if self.changed.contains(&p.name) {
                        round_all(&mut p.feature);
                    }
                }
            }
            cx.notify();
        }
    }

    /// Write the map file, then redraw the moved notes' maps and the World Map note.
    pub fn save_map(&mut self, cx: &mut Context<Self>) {
        if self.changed.is_empty() {
            return;
        }
        let Some(data) = self.map.as_ref().map(|m| m.data.clone()) else {
            return;
        };
        let mut feats = self.features();
        // Keep places added to the file since it was read (a generated building, the CLI).
        if let (Ok(disk), Some(m)) = (crate::map::load(&data), self.map.as_ref()) {
            for (k, f) in disk {
                if !m.known.contains(&k) && !feats.contains_key(&k) {
                    feats.insert(k, f);
                }
            }
        }
        if let Err(e) = crate::map::save(&data, &feats) {
            self.status = format!("Couldn't save the map: {e}");
            cx.notify();
            return;
        }
        let names: Vec<String> = std::mem::take(&mut self.changed).into_iter().collect();
        let count = names.len();
        let Some(root) = self.host.root(cx) else {
            return;
        };
        self.note = format!("Saved {count} place(s); redrawing their maps…");
        cx.notify();
        let task =
            lorewright_plugin_ui::tasks::start("Redrawing place maps", format!("{count} place(s)"), cx);
        // Redrawing cuts pictures from the full map: do it off the UI thread, on a fresh read of the vault.
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move {
                    let vault = lorewright_core::Vault::open(&root).map_err(|e| e.to_string())?;
                    let schema = lorewright_core::Schema::load(&root.join(".types")).ok();
                    let mut tx = lorewright_core::Tx::new(&vault, format!("map: {}", names.join(", ")));
                    crate::maps(
                        &vault,
                        schema.as_ref(),
                        &mut tx,
                        &names,
                        false,
                        &["place-maps", "world-map"],
                    )?;
                    let plan = tx.plan(schema.as_ref());
                    let n = plan.edits.len();
                    if n > 0 {
                        let journal = lorewright_core::Journal::for_vault(&root).ok();
                        plan.commit(lorewright_core::Gate::Warn, journal.as_ref())
                            .map_err(|e| e.to_string())?;
                    }
                    Ok::<usize, String>(n)
                })
                .await;
            cx.update(|cx| {
                let r = match &done {
                    Ok(n) => Ok(format!("{n} note(s) redrawn")),
                    Err(e) => Err(format!("Redrawing failed: {e}")),
                };
                lorewright_plugin_ui::tasks::finish(task, r, cx)
            });
            let _ = this.update(cx, |v: &mut MapView, cx| {
                v.note = match done {
                    Ok(n) => format!("Saved {count} place(s); {n} note(s) redrawn"),
                    Err(e) => format!("Saved the map, but redrawing failed: {e}"),
                };
                // The host keeps the open note open across the reload.
                v.host.clone().reload_from_disk(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
