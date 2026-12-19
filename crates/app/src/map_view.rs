//! The maps as a view: every placed note as a pin on the map image. Click a pin to open the
//! note; opening a note that is on the map brings it into view and outlines it.
//!
//! A vault has a world map and can have maps of single places (a city, a district), nested by
//! where each place sits. The view shows one at a time: a breadcrumb goes back up, a place with a
//! map of its own wears a ring (double-click it to go in), and opening a note that sits on another
//! map moves the view there.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_build::atlas::Atlas;
use lorewright_build::map::Feature;
use lorewright_core::vault::Target;

use crate::state::{Lore, LoreEvent};

/// Largest side of the picture the view draws. The full map can be bigger than a GPU texture allows.
const PREVIEW: u32 = 4096;

struct Place {
    name: String,
    feature: Feature,
    note: Option<usize>,
    traits: Vec<String>,
}

struct Loaded {
    /// The map's data file (maps/*.json).
    data: PathBuf,
    picture: PathBuf,
    /// The full-size map picture, for following it when drawing.
    image: PathBuf,
    size: (f32, f32),
    places: Vec<Place>,
    /// The names in the file when it was read: a name in the file now that isn't here was added
    /// since (by a generator, the CLI), and saving keeps it.
    known: BTreeSet<String>,
}

pub struct MapView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    map: Option<Loaded>,
    status: String,
    zoom: f32,
    labels: bool,
    /// Where the map's top-left corner sits in the view.
    pan: Point<Pixels>,
    /// The view's bounds, from the last paint.
    view: Rc<Cell<Bounds<Pixels>>>,
    /// The last mouse position while dragging the map.
    drag: Option<Point<Pixels>>,
    /// How far the current drag has moved, so a drag doesn't also click a pin.
    dragged: f32,
    /// The view size the map was last laid out for, to keep the middle in place when it changes.
    laid_out: Size<Pixels>,
    /// Edit mode: places can be dragged, lines and areas reshaped, notes placed.
    edit: bool,
    /// A place (or one of its corners) being dragged.
    grab: Option<Grab>,
    /// A place being drawn, corner by corner.
    drawing: Option<Drawing>,
    /// The corner last picked: (place, part, corner). Delete removes it.
    picked: Option<(usize, usize, usize)>,
    undo: Vec<BTreeMap<String, Feature>>,
    redo: Vec<BTreeMap<String, Feature>>,
    /// Places changed since the last save.
    changed: BTreeSet<String>,
    /// What the last save did.
    note: String,
    /// Kinds hidden from the map by the legend.
    hidden: BTreeSet<&'static str>,
    legend: bool,
    /// Drawing a line or area follows the painted map between clicks.
    follow: bool,
    /// The full map picture, read the first time a line follows it.
    pixels: Option<std::sync::Arc<image::RgbImage>>,
    /// A stretch being traced.
    tracing: bool,
    /// The open note's place is let go of on the map (double-click or Esc in edit mode).
    deselected: bool,
    /// Every map in the vault, and which one is showing.
    atlas: Atlas,
    at: usize,
    /// The showing map's data file, so a reload (which may find new maps) keeps showing it.
    at_data: Option<PathBuf>,
    /// Smart region fill: the next click fills the painted region there as this place's area.
    filling: Option<String>,
    /// How far a fill spreads into different colours.
    spread: f64,
    /// Fit the map to the view once the view has a size (a newly opened map).
    fit_pending: bool,
    _subs: Vec<Subscription>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Point,
    Line,
    Area,
}

impl Shape {
    /// What a note of these traits is usually drawn as.
    fn for_traits(traits: &[String]) -> Shape {
        match traits.first().map(String::as_str) {
            Some("waterway" | "range") => Shape::Line,
            Some("region" | "continent" | "feature" | "realm") => Shape::Area,
            _ => Shape::Point,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Shape::Point => "a point",
            Shape::Line => "a line",
            Shape::Area => "an area",
        }
    }
}

struct Grab {
    place: usize,
    /// (part, corner), or None to move the whole place.
    vertex: Option<(usize, usize)>,
    /// Move only the name of a line or area.
    label: bool,
    last: Point<Pixels>,
    /// The map before the drag, kept for undo once it moves.
    before: Option<BTreeMap<String, Feature>>,
}

/// A snapped click: how far it moved in pixels, where to, and the side it landed on, if any.
type Snap = (f64, [f64; 2], Option<(usize, usize)>);

struct Drawing {
    name: String,
    shape: Shape,
    pts: Vec<[f64; 2]>,
    /// Add these corners to the place's shape as another branch, instead of replacing it.
    branch: bool,
    /// Corners of the branch that land on a side of the existing shape: (part, after, point),
    /// added to that side too when the branch is finished, so the two stay joined.
    joins: Vec<(usize, usize, [f64; 2])>,
    /// How many corners there were after each click, so Backspace undoes a whole traced stretch.
    stops: Vec<usize>,
}

/// The legend's kinds, in order: (trait, label). Places whose note has none of these are "other";
/// places with no note yet are "unwritten".
const KINDS: &[(&str, &str)] = &[
    ("settlement", "Settlements"),
    ("landmark", "Landmarks"),
    ("region", "Regions"),
    ("continent", "Continents"),
    ("feature", "Forests, deserts…"),
    ("range", "Mountains"),
    ("waterway", "Rivers and seas"),
    ("other", "Other"),
    ("unwritten", "No note yet"),
];

/// Which legend kind a place belongs to.
fn kind_of(p: &Place) -> &'static str {
    if p.note.is_none() {
        return "unwritten";
    }
    p.traits
        .iter()
        .find_map(|t| KINDS.iter().find(|(k, _)| k == t).map(|(k, _)| *k))
        .unwrap_or("other")
}

/// Move a place, one corner of it, or (with `label`) only its name, by `d` (map fractions).
fn shift(f: &mut Feature, d: [f64; 2], vertex: Option<(usize, usize)>, label: bool) {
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
fn reset_label(f: &mut Feature) -> bool {
    match f {
        Feature::Line { label, .. } | Feature::Area { label, .. } => label.take().is_some(),
        Feature::Point { .. } => false,
    }
}

/// Round to four places, as the map file keeps them.
fn round(p: [f64; 2]) -> [f64; 2] {
    let r = |v: f64| (v * 10000.).round() / 10000.;
    [r(p[0]), r(p[1])]
}

fn round_all(f: &mut Feature) {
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
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| match ev {
                LoreEvent::VaultOpened | LoreEvent::Reloaded => this.load(cx),
                LoreEvent::NoteOpened => {
                    this.deselected = false;
                    this.show_current(cx);
                    cx.notify()
                }
                _ => {}
            }),
        ];
        let mut v = MapView {
            focus_handle: cx.focus_handle(),
            lore,
            map: None,
            status: String::new(),
            zoom: 0.25,
            labels: true,
            pan: point(px(0.), px(0.)),
            view: Rc::new(Cell::new(Bounds::default())),
            drag: None,
            dragged: 0.,
            laid_out: Size::default(),
            edit: false,
            grab: None,
            drawing: None,
            picked: None,
            undo: Vec::new(),
            redo: Vec::new(),
            changed: BTreeSet::new(),
            note: String::new(),
            hidden: BTreeSet::new(),
            legend: true,
            follow: true,
            pixels: None,
            tracing: false,
            deselected: false,
            atlas: Atlas::default(),
            at: 0,
            at_data: None,
            filling: None,
            spread: 30.,
            fit_pending: false,
            _subs: subs,
        };
        v.load(cx);
        v
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        if !self.changed.is_empty() {
            // Unsaved edits: keep them, only link places to their notes again.
            let feats = self.features();
            self.set_features(feats, cx);
            return;
        }
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else {
            self.map = None;
            return;
        };
        let root = vault.root.clone();
        let atlas = Atlas::load(&root);
        if atlas.maps.is_empty() {
            self.map = None;
            self.atlas = atlas;
            self.status = "This vault has no map (maps/*.json with \"features\").".into();
            cx.notify();
            return;
        }
        self.at = self
            .at_data
            .as_ref()
            .and_then(|d| atlas.maps.iter().position(|m| &m.data == d))
            .unwrap_or(0);
        let files = atlas.maps[self.at].clone();
        self.at_data = Some(files.data.clone());
        self.atlas = atlas;
        let features = match lorewright_build::map::load(&files.data) {
            Ok(f) => f,
            Err(e) => {
                self.status = e;
                cx.notify();
                return;
            }
        };
        let places: Vec<Place> = features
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
        self.status = format!("{} places", places.len());
        let known: BTreeSet<String> = places.iter().map(|p| p.name.clone()).collect();
        let image = files.image.clone();
        let full = files.image.clone();
        let data = files.data.clone();
        cx.spawn(async move |this, cx| {
            let made = cx.background_spawn(async move { preview(&image) }).await;
            let _ = this.update(cx, |v: &mut MapView, cx| {
                match made {
                    Ok((picture, size)) => {
                        v.map = Some(Loaded {
                            data,
                            picture,
                            image: full,
                            size,
                            places,
                            known,
                        });
                        if v.zoom == 0. {
                            v.zoom = 0.25;
                            v.fit_pending = true;
                        }
                        v.show_current(cx);
                    }
                    Err(e) => v.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn current_place(&self, cx: &App) -> Option<&Place> {
        let cur = self.lore.read(cx).current?;
        self.map.as_ref()?.places.iter().find(|p| p.note == Some(cur))
    }

    /// The view's width and height.
    fn view_size(&self) -> (f32, f32) {
        let s = self.view.get().size;
        (f32::from(s.width), f32::from(s.height))
    }

    /// The map's drawn width and height at the current zoom.
    fn content(&self) -> Option<(f32, f32)> {
        self.map
            .as_ref()
            .map(|m| (m.size.0 * self.zoom, m.size.1 * self.zoom))
    }

    /// Keep the map in view: centred when it is smaller than the view, edge to edge otherwise.
    fn clamp_pan(&mut self) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        let fix = |p: f32, c: f32, v: f32| if c <= v { (v - c) / 2. } else { p.clamp(v - c, 0.) };
        self.pan = point(
            px(fix(f32::from(self.pan.x), w, vw)),
            px(fix(f32::from(self.pan.y), h, vh)),
        );
    }

    /// Pan so the point at map fraction `at` sits in the middle of the view.
    fn centre_on(&mut self, at: [f64; 2]) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        self.pan = point(px(vw / 2. - at[0] as f32 * w), px(vh / 2. - at[1] as f32 * h));
        self.clamp_pan();
    }

    fn show_current(&mut self, cx: &mut Context<Self>) {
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
    fn open_map(&mut self, i: usize, cx: &mut Context<Self>) {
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
    fn add_map(&mut self, name: String, cx: &mut Context<Self>) {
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
    fn fill_at(&mut self, at: [f64; 2], cx: &mut Context<Self>) {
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

    /// Zoom to `z`, keeping the map point under `anchor` (a position in the view) where it is.
    fn zoom_at(&mut self, z: f32, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((w, h)) = self.content() else { return };
        let fx = f32::from(anchor.x - self.pan.x) / w;
        let fy = f32::from(anchor.y - self.pan.y) / h;
        self.zoom = z.clamp(0.05, 4.0);
        let Some((w, h)) = self.content() else { return };
        self.pan = point(anchor.x - px(fx * w), anchor.y - px(fy * h));
        self.clamp_pan();
        cx.notify();
    }

    /// Zoom about the middle of the view.
    fn set_zoom(&mut self, z: f32, cx: &mut Context<Self>) {
        let (vw, vh) = self.view_size();
        self.zoom_at(z, point(px(vw / 2.), px(vh / 2.)), cx);
    }

    fn pan_by(&mut self, d: Point<Pixels>, cx: &mut Context<Self>) {
        self.pan += d;
        self.clamp_pan();
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &self.map else { return };
        let (vw, vh) = self.view_size();
        let z = (vw / m.size.0).min(vh / m.size.1);
        if z > 0. {
            self.zoom = z;
            self.clamp_pan();
        }
        cx.notify();
    }

    /// The mouse position relative to the view.
    fn local(&self, at: Point<Pixels>) -> Point<Pixels> {
        at - self.view.get().origin
    }

    /// A window position as a fraction of the map.
    fn frac(&self, at: Point<Pixels>) -> Option<[f64; 2]> {
        let (w, h) = self.content()?;
        let l = self.local(at) - self.pan;
        Some(round([
            (f32::from(l.x) / w).clamp(0., 1.) as f64,
            (f32::from(l.y) / h).clamp(0., 1.) as f64,
        ]))
    }

    /// While adding a branch, pull a click onto the shape it joins: onto a corner, or onto a
    /// side (remembering to add a corner there). Within a few pixels only.
    fn snap(&mut self, at: [f64; 2]) -> [f64; 2] {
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
    fn trace_to(&mut self, at: [f64; 2], cx: &mut Context<Self>) {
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
                        None => std::sync::Arc::new(lorewright_build::trace::open(&path)?),
                    };
                    let pts = lorewright_build::trace::trace(&img, from, at);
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

    fn features(&self) -> BTreeMap<String, Feature> {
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
    fn set_features(&mut self, feats: BTreeMap<String, Feature>, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else { return };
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
    fn checkpoint(&mut self) {
        let snap = self.features();
        self.undo.push(snap);
        self.redo.clear();
    }

    fn restore(&mut self, to: BTreeMap<String, Feature>, cx: &mut Context<Self>) {
        let now = self.features();
        for name in now.keys().chain(to.keys()) {
            if now.get(name) != to.get(name) {
                self.changed.insert(name.clone());
            }
        }
        self.set_features(to, cx);
    }

    fn undo_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.features());
            self.restore(prev, cx);
        }
    }

    fn redo_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.features());
            self.restore(next, cx);
        }
    }

    /// The current note's name and traits, and its place on the map if it has one.
    fn current_note(&self, cx: &App) -> Option<(String, Vec<String>, Option<usize>)> {
        if self.deselected {
            return None;
        }
        let lore = self.lore.read(cx);
        let i = lore.current?;
        let n = &lore.vault.as_ref()?.notes[i];
        let place = self.map.as_ref()?.places.iter().position(|p| p.note == Some(i));
        Some((n.stem.clone(), n.components.clone(), place))
    }

    fn start_drawing(&mut self, name: String, shape: Shape, branch: bool, cx: &mut Context<Self>) {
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
    fn finish_drawing(&mut self, cx: &mut Context<Self>) {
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

    fn remove_place(&mut self, place: usize, cx: &mut Context<Self>) {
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
    fn centre_label(&mut self, place: usize, cx: &mut Context<Self>) {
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
    fn remove_corner(&mut self, cx: &mut Context<Self>) {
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
    fn remove_part(&mut self, place: usize, part: usize, cx: &mut Context<Self>) {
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
    fn grab(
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
    fn split(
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

    fn drag_grab(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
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

    fn drop_grab(&mut self, cx: &mut Context<Self>) {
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
        if let (Ok(disk), Some(m)) = (lorewright_build::map::load(&data), self.map.as_ref()) {
            for (k, f) in disk {
                if !m.known.contains(&k) && !feats.contains_key(&k) {
                    feats.insert(k, f);
                }
            }
        }
        if let Err(e) = lorewright_build::map::save(&data, &feats) {
            self.status = format!("Couldn't save the map: {e}");
            cx.notify();
            return;
        }
        let names: Vec<String> = std::mem::take(&mut self.changed).into_iter().collect();
        let count = names.len();
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        self.note = format!("Saved {count} place(s); redrawing their maps…");
        cx.notify();
        // Redrawing cuts pictures from the full map: do it off the UI thread, on a fresh read of the vault.
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_spawn(async move {
                    let vault = lorewright_core::Vault::open(&root).map_err(|e| e.to_string())?;
                    let schema = lorewright_core::Schema::load(&root.join(".types")).ok();
                    let mut tx = lorewright_core::Tx::new(&vault, format!("map: {}", names.join(", ")));
                    lorewright_build::maps(&vault, &mut tx, &names, false, &["place-maps", "world-map"])?;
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
            let _ = this.update(cx, |v: &mut MapView, cx| {
                v.note = match done {
                    Ok(n) => format!("Saved {count} place(s); {n} note(s) redrawn"),
                    Err(e) => format!("Saved the map, but redrawing failed: {e}"),
                };
                let keep = {
                    let lore = v.lore.read(cx);
                    lore.current
                        .and_then(|i| lore.vault.as_ref().map(|vv| vv.notes[i].rel.clone()))
                };
                v.lore.update(cx, |l, cx| l.reload_from_disk(keep, cx));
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

/// A smaller copy of the map image, kept in the user's cache folder, and its size.
fn preview(image: &Path) -> Result<(PathBuf, (f32, f32)), String> {
    let meta = std::fs::metadata(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = image
        .to_string_lossy()
        .bytes()
        .fold(1469598103934665603u64, |h, b| {
            (h ^ b as u64).wrapping_mul(1099511628211)
        });
    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("maps");
    let out = dir.join(format!("{key:x}-{stamp}.jpg"));
    if let Ok((w, h)) = image::image_dimensions(&out) {
        return Ok((out, (w as f32, h as f32)));
    }
    let (w, h) = lorewright_build::preview(image, &out, PREVIEW)?;
    Ok((out, (w as f32, h as f32)))
}

impl EventEmitter<PanelEvent> for MapView {}

impl Focusable for MapView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for MapView {
    fn panel_name(&self) -> &'static str {
        "MapView"
    }
}

impl Panel for MapView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Map"
    }
}

impl Render for MapView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // When the view changes size, keep the same part of the map in the middle.
        let size = self.view.get().size;
        if self.fit_pending && self.map.is_some() && size.width > px(0.) {
            self.fit_pending = false;
            self.fit(cx);
            self.show_current(cx);
        }
        if size != self.laid_out {
            if self.laid_out.width > px(0.) && self.laid_out.height > px(0.) {
                self.pan += point(
                    (size.width - self.laid_out.width) / 2.,
                    (size.height - self.laid_out.height) / 2.,
                );
            }
            self.laid_out = size;
        }
        self.clamp_pan();
        let theme = cx.theme().clone();
        let current = self.lore.read(cx).current.filter(|_| !self.deselected);
        let zoom = self.zoom;
        // Where this map sits: world › city › district. Each step goes back up.
        let trail = self.atlas.trail(self.at);
        let crumbs = (self.atlas.maps.len() > 1).then(|| {
            let n = trail.len();
            h_flex()
                .gap_0p5()
                .items_center()
                .pr_2()
                .children(trail.iter().enumerate().map(|(k, &i)| {
                    let last = k + 1 == n;
                    let name = self.atlas.maps[i].name.clone();
                    h_flex()
                        .gap_0p5()
                        .items_center()
                        .when(k > 0, |d| {
                            d.child(div().text_xs().text_color(theme.muted_foreground).child("›"))
                        })
                        .child(
                            Button::new(("crumb", k))
                                .xsmall()
                                .map(|b| if last { b.outline() } else { b.ghost() })
                                .label(name)
                                .tooltip(if last {
                                    "The map showing"
                                } else {
                                    "Go back to this map"
                                })
                                .on_click(cx.listener(move |this, _, _, cx| this.open_map(i, cx))),
                        )
                }))
        });
        // The open note has a map of its own: a way in.
        let own_map = {
            let lore = self.lore.read(cx);
            lore.current
                .and_then(|i| lore.vault.as_ref().map(|v| v.notes[i].stem.clone()))
                .and_then(|n| self.atlas.of_place(&n).map(|k| (k, n)))
                .filter(|(k, _)| *k != self.at)
        };
        let inside: Vec<(usize, String)> = self
            .atlas
            .children(self.at)
            .into_iter()
            .map(|k| (k, self.atlas.maps[k].name.clone()))
            .collect();
        let toolbar = h_flex()
            .gap_1()
            .p_1()
            .border_b_1()
            .border_color(theme.border)
            .children(crumbs)
            .when_some(own_map, |bar, (k, name)| {
                bar.child(
                    Button::new("own-map")
                        .xsmall()
                        .primary()
                        .label(format!("Open {name}'s map"))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_map(k, cx))),
                )
            })
            .when(!inside.is_empty() && self.atlas.maps.len() > 1, |bar| {
                bar.child(
                    Button::new("maps-inside")
                        .ghost()
                        .xsmall()
                        .label(format!("Maps here ({})", inside.len()))
                        .tooltip(
                            inside
                                .iter()
                                .map(|(_, n)| n.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                                + ": double-click a ringed place to go in",
                        ),
                )
            })
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .xsmall()
                    .label("−")
                    .on_click(cx.listener(|this, _, _, cx| this.set_zoom(this.zoom / 1.4, cx))),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .xsmall()
                    .label("+")
                    .on_click(cx.listener(|this, _, _, cx| this.set_zoom(this.zoom * 1.4, cx))),
            )
            .child(
                Button::new("zoom-fit")
                    .ghost()
                    .xsmall()
                    .label("Fit")
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
            )
            .child(
                Button::new("labels")
                    .ghost()
                    .xsmall()
                    .label(if self.labels { "Hide names" } else { "Show names" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.labels = !this.labels;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("legend")
                    .ghost()
                    .xsmall()
                    .label(if self.legend { "Hide key" } else { "Key" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.legend = !this.legend;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("edit-map")
                    .xsmall()
                    .map(|b| if self.edit { b.primary() } else { b.ghost() })
                    .label(if self.edit { "Editing" } else { "Edit map" })
                    .tooltip("Drag places to move them; select a river or region to reshape it")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edit = !this.edit;
                        this.drawing = None;
                        this.filling = None;
                        this.picked = None;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(match &self.map {
                        Some(m) => format!("{} places  ·  {:.0}%", m.places.len(), zoom * 100.),
                        None => format!("{}  ·  {:.0}%", self.status, zoom * 100.),
                    }),
            )
            .when(!self.note.is_empty(), |bar| {
                bar.child(div().text_xs().text_color(theme.primary).child(self.note.clone()))
            });

        // The map-editing toolbox: floats over the map while editing.
        let toolbox = self.edit.then(|| {
                let here = self.current_note(cx);
                let mut bar = v_flex()
                    .id("toolbox")
                    .absolute()
                    .left(px(10.))
                    .top(px(10.))
                    .w(px(220.))
                    .p_2()
                    .gap_1()
                    .rounded(theme.radius)
                    .bg(theme.popover.opacity(0.94))
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .font_family(crate::look::heading_font(cx))
                            .text_color(theme.muted_foreground)
                            .child("TOOLS"),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("map-undo")
                                    .ghost()
                                    .xsmall()
                                    .label("Undo")
                                    .disabled(self.undo.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| this.undo_edit(cx))),
                            )
                            .child(
                                Button::new("map-redo")
                                    .ghost()
                                    .xsmall()
                                    .label("Redo")
                                    .disabled(self.redo.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| this.redo_edit(cx))),
                            )
                            .child(
                                Button::new("map-save")
                                    .xsmall()
                                    .primary()
                                    .label(if self.changed.is_empty() {
                                        "Saved".to_string()
                                    } else {
                                        format!("Save ({})", self.changed.len())
                                    })
                                    .disabled(self.changed.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| this.save_map(cx))),
                            ),
                    );
                if let Some(name) = &self.filling {
                    bar = bar
                        .child(div().text_xs().text_color(theme.primary).child(format!(
                            "Click inside the painted region that is {name}: the fill stops at the sea, borders and other colours"
                        )))
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(div().text_xs().child(format!("Spread {:.0}", self.spread)))
                                .child(
                                    Button::new("spread-less")
                                        .ghost()
                                        .xsmall()
                                        .label("−")
                                        .tooltip("Stop at smaller changes of colour")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.spread = (this.spread - 5.).max(5.);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("spread-more")
                                        .ghost()
                                        .xsmall()
                                        .label("+")
                                        .tooltip("Spread across bigger changes of colour (texture, stamps)")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.spread = (this.spread + 5.).min(120.);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("fill-stop")
                                        .ghost()
                                        .xsmall()
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.filling = None;
                                            cx.notify();
                                        })),
                                ),
                        );
                } else if let Some(d) = &self.drawing {
                    let hint = match d.shape {
                        Shape::Point => format!("Click where {} goes", d.name),
                        _ if d.branch => format!(
                            "Adding a branch to {}: start on the line to join it (clicks near it snap on), Enter or double-click to finish, Backspace to undo a corner, Esc to stop ({} so far)",
                            d.name,
                            d.pts.len()
                        ),
                        _ => format!(
                            "Drawing {} as {}: {}, Enter or double-click to finish, Backspace to undo a click, Esc to stop ({} so far)",
                            d.name,
                            d.shape.label(),
                            if self.follow {
                                "click along it on the map and the line follows the painting between clicks"
                            } else {
                                "click each corner"
                            },
                            d.pts.len()
                        ),
                    };
                    if d.shape != Shape::Point {
                        bar = bar.child(
                            Button::new("follow")
                                .xsmall()
                                .map(|b| if self.follow { b.primary() } else { b.outline() })
                                .label(if self.tracing { "Following the map…" } else { "Follow the map" })
                                .tooltip("Between clicks, the line follows the painted map (a river's channel, a road)")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.follow = !this.follow;
                                    cx.notify();
                                })),
                        );
                    }
                    bar = bar.child(div().text_xs().text_color(theme.primary).child(hint));
                } else if let Some((name, traits, place)) = here {
                    let shape = Shape::for_traits(&traits);
                    match place {
                        None => {
                            for (k, sh) in [Shape::Point, Shape::Line, Shape::Area].into_iter().enumerate() {
                                let n = name.clone();
                                bar = bar.child(
                                    Button::new(("place-as", k))
                                        .xsmall()
                                        .map(|b| if sh == shape { b.primary() } else { b.ghost() })
                                        .label(if k == 0 {
                                            format!("Place {name} as {}", sh.label())
                                        } else {
                                            format!("as {}", sh.label())
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.start_drawing(n.clone(), sh, false, cx)
                                        })),
                                );
                            }
                        }
                        Some(i) => {
                            let kind = self
                                .map
                                .as_ref()
                                .map(|m| match m.places[i].feature {
                                    Feature::Point { .. } => Shape::Point,
                                    Feature::Line { .. } => Shape::Line,
                                    Feature::Area { .. } => Shape::Area,
                                })
                                .unwrap_or(shape);
                            let moved = self.map.as_ref().is_some_and(|m| {
                                matches!(
                                    m.places[i].feature,
                                    Feature::Line { label: Some(_), .. } | Feature::Area { label: Some(_), .. }
                                )
                            });
                            // What the picked corner allows: (is it an end of a line, how many branches).
                            let corner = self.picked.filter(|c| c.0 == i).and_then(|(_, part, k)| {
                                match &self.map.as_ref()?.places[i].feature {
                                    Feature::Line { parts, .. } => {
                                        let n = parts.get(part)?.len();
                                        Some((part, k == 0 || k + 1 == n, parts.len()))
                                    }
                                    Feature::Area { parts, .. } => Some((part, false, parts.len())),
                                    Feature::Point { .. } => None,
                                }
                            });
                            let n = name.clone();
                            bar = bar
                                .when_some(corner, |b, (part, end, branches)| {
                                    let n = name.clone();
                                    b.child(
                                        Button::new("del-corner")
                                            .ghost()
                                            .xsmall()
                                            .label("Delete corner")
                                            .on_click(cx.listener(|this, _, _, cx| this.remove_corner(cx))),
                                    )
                                    .when(end, |b| {
                                        b.child(
                                            Button::new("continue")
                                                .ghost()
                                                .xsmall()
                                                .label("Draw on from here")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.start_drawing(n.clone(), Shape::Line, true, cx)
                                                })),
                                        )
                                    })
                                    .when(branches > 1, |b| {
                                        b.child(
                                            Button::new("del-branch")
                                                .ghost()
                                                .xsmall()
                                                .label(if kind == Shape::Line { "Remove this branch" } else { "Remove this piece" })
                                                .on_click(cx.listener(move |this, _, _, cx| this.remove_part(i, part, cx))),
                                        )
                                    })
                                })
                                .when(moved, |b| {
                                    b.child(
                                        Button::new("centre-label")
                                            .ghost()
                                            .xsmall()
                                            .label("Centre the name")
                                            .on_click(cx.listener(move |this, _, _, cx| this.centre_label(i, cx))),
                                    )
                                })
                                .when(kind != Shape::Point, |b| {
                                    let n = name.clone();
                                    b.child(
                                        Button::new("branch")
                                            .ghost()
                                            .xsmall()
                                            .label(if kind == Shape::Line { "Add a branch" } else { "Add another piece" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.start_drawing(n.clone(), kind, true, cx)
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("redraw")
                                        .ghost()
                                        .xsmall()
                                        .label(format!("Redraw {name}"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.start_drawing(n.clone(), kind, false, cx)
                                        })),
                                )
                                .child(
                                    Button::new("unplace")
                                        .ghost()
                                        .xsmall()
                                        .label("Take off the map")
                                        .on_click(cx.listener(move |this, _, _, cx| this.remove_place(i, cx))),
                                );
                        }
                    }
                }
                // For the open note, whether or not it is placed yet: smart fill, and a map of its own.
                if self.drawing.is_none() && self.filling.is_none()
                    && let Some((name, traits, _)) = self.current_note(cx)
                {
                    let is_place = traits.iter().any(|t| lorewright_build::PLACES.contains(&t.as_str()));
                    if Shape::for_traits(&traits) == Shape::Area || is_place {
                        let n = name.clone();
                        bar = bar.child(
                            Button::new("fill")
                                .ghost()
                                .xsmall()
                                .label(format!("Fill {name} from a click"))
                                .tooltip("Smart region fill: click inside its painted region and the outline follows the painting")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.filling = Some(n.clone());
                                    this.picked = None;
                                    cx.notify();
                                })),
                        );
                    }
                    if is_place && self.atlas.of_place(&name).is_none() {
                        let n = name.clone();
                        bar = bar.child(
                            Button::new("add-map")
                                .ghost()
                                .xsmall()
                                .label(format!("Give {name} a map…"))
                                .tooltip("Pick a picture (a city plan, a district): it becomes this place's own map, under this one")
                                .on_click(cx.listener(move |this, _, _, cx| this.add_map(n.clone(), cx))),
                        );
                    }
                }
                bar
        });

        let Some(m) = &self.map else {
            return v_flex().size_full().child(toolbar).child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Loading the map…"),
            );
        };
        let (w, h) = (m.size.0 * zoom, m.size.1 * zoom);

        // The current note's line or area, outlined.
        let outline: Vec<Vec<Point<Pixels>>> = m
            .places
            .iter()
            .filter(|p| p.note.is_some() && p.note == current)
            .flat_map(|p| match &p.feature {
                Feature::Line { parts, .. } | Feature::Area { parts, .. } => parts
                    .iter()
                    .map(|part| {
                        let mut pts: Vec<Point<Pixels>> = part
                            .iter()
                            .map(|q| point(px(q[0] as f32 * w), px(q[1] as f32 * h)))
                            .collect();
                        if matches!(p.feature, Feature::Area { .. })
                            && let Some(first) = pts.first().copied()
                        {
                            pts.push(first);
                        }
                        pts
                    })
                    .collect::<Vec<_>>(),
                Feature::Point { .. } => Vec::new(),
            })
            .collect();
        let mut outline = outline;
        if let Some(d) = &self.drawing
            && d.shape != Shape::Point
        {
            let mut pts: Vec<Point<Pixels>> = d
                .pts
                .iter()
                .map(|q| point(px(q[0] as f32 * w), px(q[1] as f32 * h)))
                .collect();
            if d.shape == Shape::Area && pts.len() > 2 {
                pts.push(pts[0]);
            }
            outline.push(pts);
        }
        let accent = theme.primary;
        let lines = canvas(
            move |_, _, _| outline,
            move |bounds, outline, window, _| {
                for part in outline {
                    let mut b = PathBuilder::stroke(px(3.));
                    for (k, p) in part.iter().enumerate() {
                        let p = bounds.origin + *p;
                        if k == 0 { b.move_to(p) } else { b.line_to(p) }
                    }
                    if let Ok(path) = b.build() {
                        window.paint_path(path, accent);
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let mut layer = div()
            .absolute()
            .left(self.pan.x)
            .top(self.pan.y)
            .w(px(w))
            .h(px(h))
            .child(
                img(m.picture.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(w))
                    .h(px(h)),
            )
            .child(lines);
        // Areas first, then lines, then points, so towns sit on top.
        let mut order: Vec<(usize, &Place)> = m.places.iter().enumerate().collect();
        order.sort_by_key(|(_, p)| p.feature.rank());
        let edit = self.edit && self.drawing.is_none();
        for (k, (idx, p)) in order.into_iter().enumerate() {
            if self.hidden.contains(kind_of(p)) && !(p.note.is_some() && p.note == current) {
                continue;
            }
            let at = p.feature.label_at();
            let is_point = matches!(p.feature, Feature::Point { .. });
            let on = p.note.is_some() && p.note == current;
            let [r, g, b] = lorewright_build::render::colour(&p.traits);
            let colour: Hsla = rgb((r as u32) << 16 | (g as u32) << 8 | b as u32).into();
            let size = if on {
                12.
            } else if is_point {
                9.
            } else {
                7.
            };
            let note = p.note;
            let inner = self.atlas.of_place(&p.name).filter(|&k| k != self.at);
            let show_name = on || (self.labels && (is_point && zoom >= 0.35 || zoom >= 0.6));
            layer = layer.child(
                h_flex()
                    .id(("pin", k))
                    .absolute()
                    .left(px(at[0] as f32 * w - size / 2.))
                    .top(px(at[1] as f32 * h - size / 2.))
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(size))
                            .flex_shrink_0()
                            .rounded(if is_point { px(size) } else { px(1.) })
                            // A place with a map of its own wears a ring.
                            .when(inner.is_some(), |d| {
                                d.shadow(vec![BoxShadow {
                                    color: accent,
                                    offset: point(px(0.), px(0.)),
                                    blur_radius: px(0.),
                                    spread_radius: px(3.),
                                    inset: false,
                                }])
                            })
                            .bg(colour)
                            .border_1()
                            .border_color(if on {
                                accent
                            } else {
                                gpui_kit::black().opacity(0.7)
                            }),
                    )
                    .when(show_name, |d| {
                        d.child(
                            div()
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .bg(gpui_kit::black().opacity(0.55))
                                .text_color(if note.is_some() {
                                    gpui_kit::white()
                                } else {
                                    theme.muted_foreground
                                })
                                .when(!is_point, |d| d.italic())
                                .child(p.name.clone()),
                        )
                    })
                    .when(edit, |d| {
                        d.cursor_move().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                window.focus(&this.focus_handle, cx);
                                // A line's or area's pin carries its name: drag it alone, or
                                // hold Shift to move the whole shape.
                                let label = !is_point && !e.modifiers.shift;
                                this.grab(idx, None, label, e.position, cx);
                                cx.stop_propagation();
                            }),
                        )
                    })
                    .when_some(note, |d, i| {
                        d.on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                            if this.dragged > 4. {
                                return;
                            }
                            // Double-click a place with a map of its own to go in.
                            if e.click_count() >= 2
                                && let Some(k) = inner
                            {
                                this.open_map(k, cx);
                                return;
                            }
                            this.deselected = false;
                            this.lore.update(cx, |l, cx| l.open_note(i, cx));
                        }))
                    }),
            );
        }

        // Corners of the current note's line or area, to drag; and the middle of each side, to add one.
        if edit
            && let Some(idx) = m
                .places
                .iter()
                .position(|p| p.note.is_some() && p.note == current)
            && let Feature::Line { parts, .. } | Feature::Area { parts, .. } = &m.places[idx].feature
        {
            let closed = matches!(m.places[idx].feature, Feature::Area { .. });
            let mut n = 0usize;
            for (pi, part) in parts.iter().enumerate() {
                let sides = if closed {
                    part.len()
                } else {
                    part.len().saturating_sub(1)
                };
                for si in 0..sides {
                    let (a, b) = (part[si], part[(si + 1) % part.len()]);
                    let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
                    n += 1;
                    layer = layer.child(
                        div()
                            .id(("mid", n))
                            .absolute()
                            .left(px(mid[0] as f32 * w - 4.))
                            .top(px(mid[1] as f32 * h - 4.))
                            .size(px(8.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(accent)
                            .bg(gpui_kit::black().opacity(0.4))
                            .cursor_crosshair()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                    window.focus(&this.focus_handle, cx);
                                    this.split(idx, pi, si, round(mid), e.position, cx);
                                    cx.stop_propagation();
                                }),
                            ),
                    );
                }
                for (vi, q) in part.iter().enumerate() {
                    let on = self.picked == Some((idx, pi, vi));
                    n += 1;
                    layer = layer.child(
                        div()
                            .id(("corner", n))
                            .absolute()
                            .left(px(q[0] as f32 * w - 5.))
                            .top(px(q[1] as f32 * h - 5.))
                            .size(px(10.))
                            .border_1()
                            .border_color(gpui_kit::black())
                            .bg(if on { gpui_kit::white() } else { accent })
                            .cursor_move()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                    window.focus(&this.focus_handle, cx);
                                    this.grab(idx, Some((pi, vi)), false, e.position, cx);
                                    cx.stop_propagation();
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                    window.focus(&this.focus_handle, cx);
                                    this.picked = Some((idx, pi, vi));
                                    this.remove_corner(cx);
                                    cx.stop_propagation();
                                }),
                            ),
                    );
                }
            }
        }
        // The corners drawn so far.
        if let Some(d) = &self.drawing {
            for (k, q) in d.pts.iter().enumerate() {
                layer = layer.child(
                    div()
                        .id(("drawn", k))
                        .absolute()
                        .left(px(q[0] as f32 * w - 4.))
                        .top(px(q[1] as f32 * h - 4.))
                        .size(px(8.))
                        .rounded(px(8.))
                        .bg(accent),
                );
            }
        }

        // The key: each kind's pin, how many there are, and a click to show or hide them.
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for p in &m.places {
            *counts.entry(kind_of(p)).or_default() += 1;
        }
        let legend = v_flex()
            .id("legend")
            .absolute()
            .min_w(px(190.))
            .left(px(10.))
            .bottom(px(10.))
            .p_2()
            .gap_0p5()
            .rounded(theme.radius)
            .bg(theme.popover.opacity(0.92))
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_family(crate::look::heading_font(cx))
                    .text_color(theme.muted_foreground)
                    .pb_1()
                    .child("KEY"),
            )
            .children(
                KINDS
                    .iter()
                    .filter(|(k, _)| counts.contains_key(k))
                    .enumerate()
                    .map(|(n, (k, label))| {
                        let k: &'static str = k;
                        let off = self.hidden.contains(k);
                        let traits = vec![k.to_string()];
                        let [r, g, b] = lorewright_build::render::colour(&traits);
                        let colour: Hsla = rgb((r as u32) << 16 | (g as u32) << 8 | b as u32).into();
                        let round = matches!(k, "settlement" | "landmark" | "other" | "unwritten");
                        h_flex()
                            .id(("key", n))
                            .gap_2()
                            .items_center()
                            .px_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(|d| d.bg(theme.list_hover))
                            .when(off, |d| d.opacity(0.45))
                            .child(
                                div()
                                    .size(px(9.))
                                    .flex_shrink_0()
                                    .rounded(if round { px(9.) } else { px(1.) })
                                    .bg(colour)
                                    .border_1()
                                    .border_color(gpui_kit::black().opacity(0.7)),
                            )
                            .child(div().flex_1().child(*label))
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(counts.get(k).copied().unwrap_or(0).to_string()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.hidden.remove(k) {
                                    this.hidden.insert(k);
                                }
                                cx.notify();
                            }))
                    }),
            );

        let view = self.view.clone();
        let dragging = self.drag.is_some();
        let drawing = self.drawing.is_some() || self.filling.is_some();
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let step = px(120.);
                let ctrl = e.keystroke.modifiers.control || e.keystroke.modifiers.platform;
                if this.edit {
                    let key = e.keystroke.key.as_str();
                    let handled = match key {
                        "z" if ctrl && e.keystroke.modifiers.shift => {
                            this.redo_edit(cx);
                            true
                        }
                        "z" if ctrl => {
                            this.undo_edit(cx);
                            true
                        }
                        "y" if ctrl => {
                            this.redo_edit(cx);
                            true
                        }
                        "enter" if this.drawing.is_some() => {
                            this.finish_drawing(cx);
                            true
                        }
                        "escape" => {
                            if this.drawing.is_none() && this.picked.is_none() {
                                this.deselected = true;
                            }
                            this.drawing = None;
                            this.filling = None;
                            this.picked = None;
                            cx.notify();
                            true
                        }
                        "backspace" | "delete" => {
                            if let Some(d) = this.drawing.as_mut() {
                                d.stops.pop();
                                let keep = d.stops.last().copied().unwrap_or(0);
                                for gone in d.pts.split_off(keep.min(d.pts.len())) {
                                    if let Some(j) = d.joins.iter().rposition(|j| j.2 == gone) {
                                        d.joins.remove(j);
                                    }
                                }
                                cx.notify();
                            } else {
                                this.remove_corner(cx);
                            }
                            true
                        }
                        _ => false,
                    };
                    if handled {
                        cx.stop_propagation();
                        return;
                    }
                }
                match e.keystroke.key.as_str() {
                    "+" | "=" => this.set_zoom(this.zoom * 1.25, cx),
                    "-" => this.set_zoom(this.zoom / 1.25, cx),
                    "0" => this.fit(cx),
                    "left" => this.pan_by(point(step, px(0.)), cx),
                    "right" => this.pan_by(point(-step, px(0.)), cx),
                    "up" => this.pan_by(point(px(0.), step), cx),
                    "down" => this.pan_by(point(px(0.), -step), cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .when(self.edit, |d| {
                d.on_action(cx.listener(|this, _: &crate::Save, _, cx| this.save_map(cx)))
            })
            .child(toolbar)
            .child(
                div()
                    .id("map-view")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .map(|d| {
                        if dragging {
                            d.cursor_grabbing()
                        } else if drawing {
                            d.cursor_crosshair()
                        } else {
                            d.cursor_grab()
                        }
                    })
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                // The view was resized (a panel opened or was dragged): draw again
                                // so the map refits to the new size.
                                if view.get() != bounds {
                                    view.set(bounds);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(layer)
                    .when(self.legend, |d| d.child(legend))
                    .children(toolbox)
                    // Mouse wheel zooms about the cursor; a touchpad's two-finger scroll pans, and
                    // pinch (or Ctrl + scroll) zooms. Shift + wheel pans sideways.
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                        let at = this.local(e.position);
                        match e.delta {
                            ScrollDelta::Lines(d) if e.modifiers.shift => {
                                this.pan_by(point(px(d.y * 60.), px(d.x * 60.)), cx)
                            }
                            ScrollDelta::Lines(d) => this.zoom_at(this.zoom * 1.2f32.powf(d.y), at, cx),
                            ScrollDelta::Pixels(d) if e.modifiers.control => {
                                this.zoom_at(this.zoom * 1.01f32.powf(f32::from(d.y)), at, cx)
                            }
                            ScrollDelta::Pixels(d) => this.pan_by(d, cx),
                        }
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            if e.click_count == 2 && this.drawing.is_none() && this.edit {
                                // In edit mode, double-clicking empty map lets go of the selection.
                                this.deselected = true;
                                this.picked = None;
                                cx.notify();
                                return;
                            }
                            if e.click_count == 2 && this.drawing.is_none() {
                                let at = this.local(e.position);
                                this.zoom_at(this.zoom * 2., at, cx);
                                return;
                            }
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    // Right or middle drag pans too, from anywhere (even over a pin).
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        if this.grab.is_some() {
                            if e.pressed_button == Some(MouseButton::Left) {
                                this.drag_grab(e.position, cx);
                            } else {
                                this.drop_grab(cx);
                            }
                            return;
                        }
                        let Some(last) = this.drag else { return };
                        if !matches!(
                            e.pressed_button,
                            Some(MouseButton::Left | MouseButton::Right | MouseButton::Middle)
                        ) {
                            this.drag = None;
                            cx.notify();
                            return;
                        }
                        let d = e.position - last;
                        this.dragged += f32::from(d.x).abs() + f32::from(d.y).abs();
                        this.drag = Some(e.position);
                        this.pan_by(d, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseUpEvent, _, cx| {
                            this.drag = None;
                            if this.grab.is_some() {
                                this.drop_grab(cx);
                                return;
                            }
                            if this.filling.is_some() && this.dragged <= 4. {
                                if let Some(at) = this.frac(e.position) {
                                    this.fill_at(at, cx);
                                }
                                return;
                            }
                            if this.drawing.is_some() && this.dragged <= 4. {
                                if e.click_count >= 2 {
                                    this.finish_drawing(cx);
                                    return;
                                }
                                let at = this.frac(e.position).map(|at| this.snap(at));
                                let follow = this.follow
                                    && this
                                        .drawing
                                        .as_ref()
                                        .is_some_and(|d| d.shape != Shape::Point && !d.pts.is_empty());
                                if let (true, Some(at)) = (follow, at) {
                                    this.trace_to(at, cx);
                                    return;
                                }
                                let point_done = if let (Some(d), Some(at)) = (this.drawing.as_mut(), at) {
                                    d.pts.push(at);
                                    d.stops.push(d.pts.len());
                                    d.shape == Shape::Point
                                } else {
                                    false
                                };
                                if point_done {
                                    this.finish_drawing(cx);
                                }
                            } else if this.drawing.is_none() && this.dragged <= 4. {
                                // A plain click remembers the spot, so Generate can make a place there.
                                if let Some(at) = this.frac(e.position) {
                                    let at = round(at);
                                    this.lore.update(cx, |l, cx| {
                                        l.map_point = Some(at);
                                        cx.notify();
                                    });
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            this.drop_grab(cx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    ),
            )
    }
}
