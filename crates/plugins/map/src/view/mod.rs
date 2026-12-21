//! The maps as a view: every placed note as a pin on the map image. Click a pin to open the
//! note; opening a note that is on the map brings it into view and outlines it.
//!
//! A vault has a world map and can have maps of single places (a city, a district), nested by
//! where each place sits. The view shows one at a time: a breadcrumb goes back up, a place with a
//! map of its own wears a ring (double-click it to go in), and opening a note that sits on another
//! map moves the view there.
//!
//! The note panel often sits behind the map, in the same tabs, so a click also opens a card on the
//! map by the place: the note's name, what it is and its opening lines, with a button that brings
//! the note forward. The note's tab lights up until it's looked at.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::atlas::Atlas;
use crate::map::Feature;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::Target;

use lorewright_plugin_ui::{HostEvent, HostRef, MadeView};

/// Fields that say where a note that isn't on the map itself is, in the order they are tried.
const STAND_IN_FIELDS: [&str; 3] = ["location", "inside", "province"];

mod edit;
mod nav;
mod panels;

use edit::round;

/// The card by a clicked place: its width, and about its tallest.
const PEEK_W: f32 = 280.;
const PEEK_H: f32 = 250.;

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
    host: HostRef,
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
    /// The note whose card shows by its place (it was opened by clicking the map).
    peek: Option<usize>,
    /// A pin was clicked in the current mouse press, so the map's own click keeps the card.
    peek_click: bool,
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

/// Makes the panel for the app.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    let view = cx.new(|cx| MapView::new(host, cx));
    MadeView::new(view.clone()).with_unsaved(&view, |v| !v.changed.is_empty() || v.drawing.is_some())
}

impl MapView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| match ev {
                    HostEvent::VaultOpened | HostEvent::Reloaded => this.load(cx),
                    HostEvent::NoteOpened => {
                        // A note opened some other way (the Outliner, a link) takes the card away.
                        if this.peek != this.host.current(cx) {
                            this.peek = None;
                        }
                        this.deselected = false;
                        this.show_current(cx);
                        cx.notify()
                    }
                    _ => {}
                });
            }),
        )];
        let mut v = MapView {
            focus_handle: cx.focus_handle(),
            host,
            map: None,
            status: String::new(),
            // 0 = not drawn yet: the first map to load is fitted to the view.
            zoom: 0.,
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
            peek: None,
            peek_click: false,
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
        let Some(vault) = self.host.vault(cx) else {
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
        let features = match crate::map::load(&files.data) {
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
        let cur = self.stand_in(self.host.current(cx)?, cx);
        self.map.as_ref()?.places.iter().find(|p| p.note == Some(cur))
    }

    /// The note the map shows for note `i`: itself when it is on a map, otherwise the first placed
    /// note its `location`, `inside` or `province` links to, so an event or a person shows where
    /// it happened or lives.
    pub(super) fn stand_in(&self, i: usize, cx: &App) -> usize {
        let Some(v) = self.host.vault(cx) else { return i };
        let placed = |k: usize| {
            let name = &v.notes[k].stem;
            !self.atlas.holding(name).is_empty()
                || self
                    .map
                    .as_ref()
                    .is_some_and(|m| m.places.iter().any(|p| p.note == Some(k)))
        };
        if placed(i) {
            return i;
        }
        STAND_IN_FIELDS
            .iter()
            .flat_map(|f| v.linked(i, f))
            .find(|&k| k != i && placed(k))
            .unwrap_or(i)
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

    /// Keep the map in view: the middle of the view always shows some of the map. The map may
    /// come away from the view's edge by up to half the view, so a wheel zoom near an edge keeps
    /// the place under the mouse where it is instead of snapping the map back.
    fn clamp_pan(&mut self) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        self.pan = point(
            px(clamp_axis(f32::from(self.pan.x), w, vw)),
            px(clamp_axis(f32::from(self.pan.y), h, vh)),
        );
    }

    /// Pan so the point at map fraction `at` sits in the middle of the view.
    fn centre_on(&mut self, at: [f64; 2]) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        // Tidy edges here: a jump to a place shouldn't leave the map hanging half off the view.
        self.pan = point(
            px(tidy_axis(vw / 2. - at[0] as f32 * w, w, vw)),
            px(tidy_axis(vh / 2. - at[1] as f32 * h, h, vh)),
        );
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
            self.centre_on([0.5, 0.5]);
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
    let (w, h) = lorewright_pictures::shrink(image, &out, PREVIEW)?;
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

/// How far one turn of the wheel zooms: a quarter in or out per notch. Windows reports a notch
/// as three lines (its "lines per notch" setting), other systems as one.
fn wheel_zoom(lines: f32) -> f32 {
    let per_notch = if cfg!(windows) { 3. } else { 1. };
    1.25f32.powf(lines / per_notch)
}

/// One axis of the pan: `pan` is where the map's edge sits in the view, `content` the map's drawn
/// length and `view` the view's. The middle of the view must land on the map.
fn clamp_axis(pan: f32, content: f32, view: f32) -> f32 {
    pan.clamp(view / 2. - content, view / 2.)
}

/// One axis of the pan, kept tidy: centred when the map is shorter than the view, edge to edge
/// otherwise. Used when the map jumps to a place, not when the wheel or a drag moves it.
fn tidy_axis(pan: f32, content: f32, view: f32) -> f32 {
    if content <= view {
        (view - content) / 2.
    } else {
        pan.clamp(view - content, 0.)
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
        let current = self.host.current(cx).filter(|_| !self.deselected);
        // What the map marks for it: the note, or the place it links to.
        let marked = current.map(|i| self.stand_in(i, cx));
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
            self.host
                .current(cx)
                .and_then(|i| self.host.vault(cx).map(|v| v.notes[i].stem.clone()))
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
                        None => self.status.clone(),
                    }),
            )
            .when(!self.note.is_empty(), |bar| {
                bar.child(div().text_xs().text_color(theme.primary).child(self.note.clone()))
            });

        // The map-editing toolbox: floats over the map while editing.
        let toolbox = self.edit.then(|| self.toolbox(cx));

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
            .filter(|p| p.note.is_some() && p.note == marked)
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
            if self.hidden.contains(kind_of(p)) && !(p.note.is_some() && p.note == marked) {
                continue;
            }
            let at = p.feature.label_at();
            let is_point = matches!(p.feature, Feature::Point { .. });
            let on = p.note.is_some() && p.note == marked;
            let [r, g, b] = crate::render::colour(&p.traits);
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
                            this.host.open_note(i, cx);
                            // Say where it went: a card by the place, with a way to the note.
                            this.peek = (!this.edit).then_some(i);
                            this.peek_click = true;
                            cx.notify();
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

        if self.peek.is_some()
            && self.peek == current
            && !self.edit
            && let (Some(i), Some(at)) = (
                current,
                m.places
                    .iter()
                    .find(|p| p.note.is_some() && p.note == marked)
                    .map(|p| p.feature.label_at()),
            )
        {
            let inner = marked
                .and_then(|k| self.host.vault(cx).and_then(|v| v.notes.get(k)))
                .and_then(|n| self.atlas.of_place(&n.stem))
                .filter(|&k| k != self.at);
            // Beside the place, on whichever side has room, and kept inside the view.
            let (x, y) = (at[0] as f32 * w, at[1] as f32 * h);
            let view = self.view.get().size;
            let (vw, vh) = (f32::from(view.width), f32::from(view.height));
            let (pan_x, pan_y) = (f32::from(self.pan.x), f32::from(self.pan.y));
            let left = if pan_x + x + 14. + PEEK_W > vw - 8. {
                x - 14. - PEEK_W
            } else {
                x + 14.
            };
            let top = (y - 14.).min(vh - pan_y - PEEK_H).max(8. - pan_y);
            layer = layer.child(self.peek_card(i, inner, cx).left(px(left)).top(px(top)));
        }

        let legend = self.legend(cx);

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
                    "escape" if this.peek.is_some() => {
                        this.peek = None;
                        cx.notify();
                    }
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
                d.on_action(cx.listener(|this, _: &lorewright_plugin_ui::Save, _, cx| this.save_map(cx)))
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
                    // pinch (or Ctrl + scroll) zooms. Shift + wheel pans sideways (Windows hands
                    // that over as a sideways scroll, other systems as an up-down one).
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                        let at = this.local(e.position);
                        match e.delta {
                            ScrollDelta::Lines(d) if e.modifiers.shift => {
                                this.pan_by(point(px((d.x + d.y) * 60.), px(0.)), cx)
                            }
                            ScrollDelta::Lines(d) => this.zoom_at(this.zoom * wheel_zoom(d.y), at, cx),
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
                            this.peek_click = false;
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
                                // A click on empty map puts the card away (a pin's click keeps it).
                                if !std::mem::take(&mut this.peek_click) {
                                    this.peek = None;
                                }
                                // A plain click remembers the spot, so Generate can make a place there.
                                if let Some(at) = this.frac(e.position) {
                                    let at = round(at);
                                    lorewright_plugin_ui::share(
                                        &*this.host,
                                        Some(lorewright_map_data::MapPoint(at)),
                                        cx,
                                    );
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

#[cfg(test)]
mod wheel_tests {
    use super::{clamp_axis, tidy_axis, wheel_zoom};

    /// Zoom one axis about `anchor` the way `MapView::zoom_at` does, then clamp.
    fn zoom_axis(pan: f32, content: f32, view: f32, anchor: f32, by: f32) -> (f32, f32) {
        let f = (anchor - pan) / content;
        let content = content * by;
        (clamp_axis(anchor - f * content, content, view), content)
    }

    #[test]
    fn wheel_out_near_an_edge_keeps_the_place_under_the_mouse() {
        // A 4000-wide map in a 1000-wide view, scrolled hard left, mouse near the left edge.
        let (pan, content) = zoom_axis(0., 4000., 1000., 100., 1. / wheel_zoom(1.));
        // The map point that was under the mouse (fraction 100/4000) is still under it.
        assert!(((100. - pan) / content - 0.025).abs() < 1e-5, "pan {pan}");
    }

    #[test]
    fn the_middle_of_the_view_stays_on_the_map() {
        assert_eq!(clamp_axis(900., 4000., 1000.), 500.);
        assert_eq!(clamp_axis(-9000., 4000., 1000.), -3500.);
        assert_eq!(clamp_axis(-200., 4000., 1000.), -200.);
    }

    #[test]
    fn jumping_to_a_place_keeps_tidy_edges() {
        // Map shorter than the view: centred, whatever place it was asked to centre on.
        assert_eq!(tidy_axis(-300., 600., 1000.), 200.);
        // Longer: edge to edge.
        assert_eq!(tidy_axis(400., 4000., 1000.), 0.);
        assert_eq!(tidy_axis(-3500., 4000., 1000.), -3000.);
    }

    #[test]
    fn one_notch_and_back_is_where_you_started() {
        let notch = if cfg!(windows) { 3. } else { 1. };
        assert!((wheel_zoom(notch) - 1.25).abs() < 1e-5);
        assert!((wheel_zoom(notch) * wheel_zoom(-notch) - 1.).abs() < 1e-5);
    }
}
