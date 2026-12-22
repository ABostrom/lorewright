//! The Map panel, as plain data (docs/Panels.md): every placed note as a pin on the map picture.
//! Click a pin to open its note; opening a note that is on the map brings it into view.
//!
//! A vault has a world map and can have maps of single places (a city, a district), nested by where
//! each place sits. The panel shows one at a time: a breadcrumb goes back up, a place with a map of
//! its own wears a ring (double-click it to go in), and opening a note that sits on another map goes
//! there.
//!
//! The note panel often sits behind the map, in the same tabs, so a click also opens a card by the
//! place: the note's name, what it is and its opening lines, with a button that brings the note
//! forward.
//!
//! Edit map turns on the tools: places are dragged, lines and areas reshaped and drawn, and notes
//! that aren't on the map yet are placed. What changes is kept in a [`Sheet`]; Save writes the map
//! file and redraws the notes' maps, as one step the user can undo.
//!
//! [`shapes`] is what is drawn on the canvas, [`tools`] the toolbar and the cards over it, [`edit`]
//! the dragging and drawing, and [`jobs`] what runs in the background.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use lorewright_core::vault::Target;
use lorewright_core::{Vault, query};
use lorewright_map_api::places::{POINT, Spot};
use lorewright_panel::{
    Camera, Click, Cx, Dock, Event, Node, Panel, PanelSpec, Point, Request, Saved, Slot, Takes, Value, at,
    column, divider, nothing, stack,
};

use crate::atlas::Atlas;
use crate::edit::{Drawing, Sheet};
use crate::kinds;
use crate::map::{Feature, Pt};

mod edit;
pub mod jobs;
mod shapes;
mod tools;

/// The map's width in the canvas's units. Its height is in proportion, so one scale serves both.
const WIDE: f64 = 1000.;
/// How large the map must be drawn, against its picture, for the names of points to show, and then
/// for those of lines and areas.
const NAMES_FROM: f64 = 0.35;
const WIDE_NAMES_FROM: f64 = 0.6;

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "map",
        title: "Map",
        tip: "The world map: every placed note, click to open",
        icon: "map",
        home: Dock::Centre,
        slots: ["Everything", crate::WORKSPACE]
            .into_iter()
            .map(|workspace| Slot {
                workspace: workspace.into(),
                dock: Dock::Centre,
                stack: 0,
                order: i32::from(workspace != crate::WORKSPACE),
                height: None,
            })
            .collect(),
        takes: Some(Takes {
            place: "on map".into(),
            about: "Narrow the map to the places among these notes".into(),
            picked: true,
        }),
        keys: &[
            ("ctrl-z", "undo"),
            ("ctrl-shift-z", "redo"),
            ("ctrl-y", "redo"),
            ("ctrl-s", "save"),
            ("enter", "finish"),
            ("backspace", "remove"),
            ("delete", "remove"),
            ("escape", "stop"),
        ],
        was: &["MapView"],
        make: &|cx, saved| Box::new(MapPanel::new(cx, saved)),
    }
}

/// The map on show.
struct Shown {
    /// The canvas's key: one a map, so each stays where it was left.
    canvas: String,
    /// Its place in the atlas.
    at: usize,
    /// The map file.
    data: PathBuf,
    /// The picture, to read, and as the canvas names it: from the vault's folder.
    image: PathBuf,
    picture: String,
    /// The picture's width in pixels, and its height as a share of that.
    pixels: f64,
    tall: f64,
}

impl Shown {
    /// How wide the map is at 100%, in pixels: as its picture, unless that is a huge one.
    fn full(&self) -> f64 {
        self.pixels.min(4096.)
    }

    fn point(&self, p: Pt) -> Point {
        at(p[0] * WIDE, p[1] * WIDE * self.tall)
    }

    /// A point of the canvas in fractions of the map, on it.
    fn fraction(&self, p: Point) -> Pt {
        let f = |v: f64, whole: f64| (v / whole).clamp(0., 1.);
        [f(p.x, WIDE), f(p.y, WIDE * self.tall)]
    }
}

/// What a place on the map is a pin of.
struct Pin {
    /// The note, by path; None when it has none yet.
    note: Option<String>,
    kind: &'static str,
    /// The map of its own it has, in the atlas.
    inner: Option<usize>,
}

/// What the Narrow box lets through.
enum Keep {
    All,
    /// These notes, by path.
    Some(BTreeSet<String>),
    /// It isn't a query (yet): nothing is hidden, and the box says why.
    Bad(String),
}

/// Work going on in the background.
struct Busy {
    line: String,
    part: Option<f32>,
}

struct MapPanel {
    atlas: Atlas,
    shown: Option<Shown>,
    /// Why no map is on show.
    trouble: String,
    sheet: Sheet,
    pins: BTreeMap<String, Pin>,
    /// The place the open note is, or stands in: see [`MapPanel::stand_in`].
    marked: Option<String>,
    /// Goes up when what is on the map changes, so its layers are asked for again; and the same for
    /// the open place's outline and handles, which change with every move of a drag.
    rev: u64,
    edit_rev: u64,

    names: bool,
    key: bool,
    /// The kinds switched off in the key.
    hidden: BTreeSet<String>,
    narrow: String,
    keep: Keep,
    /// Where the canvas is, once it has said.
    camera: Option<Camera>,
    /// The width the whole map has at first, in pixels, once the canvas has said its size.
    first: Option<f64>,
    /// The note whose card shows by its place: it was opened by clicking the map.
    card: Option<String>,
    /// What the last thing done came to.
    said: String,

    editing: bool,
    /// The open note's place was let go of (a double click or Esc while editing).
    let_go: bool,
    /// The corner last picked, as (piece, corner) of the open place.
    picked: Option<(usize, usize)>,
    moving: Option<edit::Moving>,
    drawing: Option<Drawing>,
    /// Drawing follows the painted map between clicks.
    follow: bool,
    /// The place the next click fills the painted region of, and how far that spreads into other
    /// colours.
    filling: Option<String>,
    spread: f64,
    /// A click still to be traced or filled, once the panel has said that it is at it.
    waiting: Option<Pt>,
    /// The map's picture, read the first time a line follows it.
    painted: Option<image::RgbImage>,
    /// The places being saved: changed again if that fails.
    saving: BTreeSet<String>,
    busy: Option<Busy>,
}

/// The map a button opens: in the breadcrumb, for the open note, or on a place's card.
fn map_of(key: &str) -> Option<usize> {
    let (what, i) = key.split_once(':')?;
    ["open-map", "into-map", "card-map"]
        .contains(&what)
        .then(|| i.parse().ok())?
}

impl MapPanel {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let own: serde_json::Value = serde_json::from_str(&saved.own).unwrap_or_default();
        let flag = |k: &str| own[k].as_bool().unwrap_or(true);
        let mut p = MapPanel {
            atlas: Atlas::default(),
            shown: None,
            trouble: String::new(),
            sheet: Sheet::default(),
            pins: BTreeMap::new(),
            marked: None,
            rev: 0,
            edit_rev: 0,
            names: flag("names"),
            key: flag("key"),
            hidden: own["hidden"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect(),
            narrow: saved.shared.text("query").unwrap_or_default().into(),
            keep: Keep::All,
            camera: None,
            first: None,
            card: None,
            said: String::new(),
            editing: false,
            let_go: false,
            picked: None,
            moving: None,
            drawing: None,
            follow: flag("follow"),
            filling: None,
            spread: 30.,
            waiting: None,
            painted: None,
            saving: BTreeSet::new(),
            busy: None,
        };
        p.read(cx, own["map"].as_str());
        p
    }

    /// How large the map is drawn, against its picture; 0 before the canvas has said.
    fn drawn(&self) -> f64 {
        let full = self.shown.as_ref().map_or(WIDE, Shown::full);
        self.camera.map_or(0., |c| c.zoom_x * WIDE / full)
    }

    fn unsaved_edits(&self) -> bool {
        !self.sheet.changed.is_empty() || !self.saving.is_empty()
    }

    /// Read the maps, and show the one of `name` (None: the one showing, or else the world map).
    /// Unsaved edits are kept: then only the notes behind the pins are looked up again.
    fn read(&mut self, cx: &Cx, name: Option<&str>) {
        if !self.unsaved_edits() {
            self.atlas = Atlas::load(&cx.vault.root);
            let maps = &self.atlas.maps;
            let same = |s: &Shown| maps.iter().position(|m| m.data == s.data);
            let i = match name {
                Some(n) => maps.iter().position(|m| m.name == n),
                None => self.shown.as_ref().and_then(same),
            };
            if let Err(why) = self.lay_out(cx.vault, i.unwrap_or(0)) {
                self.shown = None;
                self.trouble = why;
            }
        }
        self.link(cx);
    }

    /// Put map `i` of the atlas on the table.
    fn lay_out(&mut self, vault: &Vault, i: usize) -> Result<(), String> {
        let m = (self.atlas.maps.get(i)).ok_or("This vault has no map (maps/*.json with \"features\").")?;
        let places = crate::map::load(&m.data)?;
        let (w, h) = image::image_dimensions(&m.image).map_err(|e| format!("{}: {e}", m.image.display()))?;
        let picture = m.image.strip_prefix(&vault.root).unwrap_or(&m.image);
        let shown = Shown {
            canvas: format!("map:{}", m.name),
            at: i,
            data: m.data.clone(),
            image: m.image.clone(),
            picture: picture.to_string_lossy().replace('\\', "/"),
            pixels: w.into(),
            tall: f64::from(h) / f64::from(w.max(1)),
        };
        if self.shown.as_ref().is_some_and(|s| s.data == shown.data) {
            self.sheet.read_again(places);
        } else {
            self.sheet = Sheet::new(places);
            self.painted = None;
            self.camera = None;
        }
        self.shown = Some(shown);
        Ok(())
    }

    /// Look up the notes behind the pins, and what the Narrow box lets through.
    fn link(&mut self, cx: &Cx) {
        let v = cx.vault;
        let here = self.shown.as_ref().map(|s| s.at);
        self.pins = (self.sheet.places().keys())
            .map(|name| {
                let note = match v.resolve(name) {
                    Some(Target::Note(i)) => Some(&v.notes[i]),
                    _ => None,
                };
                let pin = Pin {
                    note: note.map(|n| n.rel.clone()),
                    kind: note.map_or("unwritten", |n| kinds::of(&n.components)),
                    inner: self.atlas.of_place(name).filter(|k| Some(*k) != here),
                };
                (name.clone(), pin)
            })
            .collect();
        self.keep = match self.narrow.trim() {
            "" => Keep::All,
            q => match query::parse(q) {
                Ok(q) => Keep::Some(
                    (v.notes.iter())
                        .filter(|n| query::matches(&q, n, cx.schema))
                        .map(|n| n.rel.clone())
                        .collect(),
                ),
                Err(e) => Keep::Bad(e),
            },
        };
        self.mark(cx);
    }

    /// Work out which place is marked as the open note's.
    fn mark(&mut self, cx: &Cx) {
        let open = cx.note.filter(|_| !self.let_go);
        let place = open.map(|n| &cx.vault.notes[self.stand_in(cx, n.rel.as_str())].rel);
        let named = |p: &Pin| place.is_some() && p.note.as_ref() == place;
        self.marked = (self.pins.iter())
            .find(|(_, p)| named(p))
            .map(|(name, _)| name.clone());
        self.changed();
    }

    /// The note the map shows for `note`: itself when it is on a map, otherwise the first placed note
    /// that one of its place fields links to (`location`, `inside`...), so an event or a person shows
    /// where it happened or lives.
    fn stand_in(&self, cx: &Cx, note: &str) -> usize {
        let v = cx.vault;
        let i = v.index_of(note).unwrap_or(0);
        let placed = |k: usize| {
            let n = &v.notes[k];
            !self.atlas.holding(&n.stem).is_empty()
                || self.pins.values().any(|p| p.note.as_ref() == Some(&n.rel))
        };
        if placed(i) {
            return i;
        }
        (cx.schema.map(|s| s.place_fields()).unwrap_or_default().iter())
            .flat_map(|f| v.linked(i, f))
            .find(|&k| k != i && placed(k))
            .unwrap_or(i)
    }

    fn changed(&mut self) {
        self.rev += 1;
        self.edit_rev += 1;
    }

    /// The place that is marked, as a drag has it by now.
    fn marked_place(&self) -> Option<(&str, &Feature)> {
        let name = self.marked.as_deref()?;
        match &self.moving {
            Some(m) if m.name == name => Some((name, &m.now)),
            _ => Some((name, self.sheet.get(name)?)),
        }
    }

    /// Whether a place is on show: its kind isn't switched off, and the Narrow box lets it through.
    fn shows(&self, name: &str) -> bool {
        let Some(pin) = self.pins.get(name) else {
            return false;
        };
        let kept = match &self.keep {
            Keep::Some(k) => pin.note.as_ref().is_some_and(|n| k.contains(n)),
            _ => true,
        };
        self.marked.as_deref() == Some(name) || (kept && !self.hidden.contains(pin.kind))
    }

    /// Bring the marked place into view; false when there is none on this map.
    fn show_marked(&self, cx: &mut Cx) -> bool {
        let (Some((_, f)), Some(s)) = (self.marked_place(), &self.shown) else {
            return false;
        };
        cx.show(&s.canvas, vec![s.point(f.label_at())]);
        true
    }

    /// Bring the open note's place into view, on the map that holds it.
    fn find_open(&mut self, cx: &mut Cx) {
        if self.show_marked(cx) {
            return;
        }
        let (Some(note), Some(s)) = (cx.note, &self.shown) else {
            return;
        };
        let name = &cx.vault.notes[self.stand_in(cx, &note.rel)].stem;
        // Unsaved work isn't left behind, and a city's own map is a good place to be for its note.
        let is_of_it =
            |m: &crate::atlas::MapInfo| m.of.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(name));
        if self.unsaved_edits() || self.drawing.is_some() || self.atlas.maps.get(s.at).is_some_and(is_of_it) {
            return;
        }
        if let Some(&k) = self.atlas.holding(name).first() {
            self.open_map(k, cx);
        }
    }

    /// Show map `i` of the atlas.
    fn open_map(&mut self, i: usize, cx: &mut Cx) {
        let here = self.shown.as_ref().map(|s| s.at);
        let Some(m) = self.atlas.maps.get(i).filter(|_| here != Some(i)) else {
            return;
        };
        if self.unsaved_edits() {
            self.said = format!("Save (or undo) your edits on this map before going to {}", m.name);
            return;
        }
        self.put_down();
        self.said.clear();
        self.card = None;
        cx.share(POINT, None::<&Spot>);
        if let Err(why) = self.lay_out(cx.vault, i) {
            self.said = why;
            return;
        }
        self.link(cx);
        self.show_marked(cx);
    }

    fn zoom(&self, by: f64, about: Option<Point>, cx: &mut Cx) {
        let (Some(c), Some(s)) = (self.camera, &self.shown) else {
            return;
        };
        let about = about.unwrap_or(at(c.x, c.y));
        cx.camera(
            &s.canvas,
            Camera {
                x: about.x + (c.x - about.x) / by,
                y: about.y + (c.y - about.y) / by,
                zoom_x: c.zoom_x * by,
                zoom_y: c.zoom_y * by,
            },
        );
    }

    /// A control has a new value.
    fn set(&mut self, key: &str, value: Value, cx: &mut Cx) -> bool {
        match (key, value) {
            // Leaving the box sends again what typing already did.
            ("narrow", Value::Text(q)) if q != self.narrow => {
                self.narrow = q;
                self.link(cx);
                true
            }
            _ => false,
        }
    }

    /// A button or an entry of the key.
    fn pressed(&mut self, key: &str, cx: &mut Cx) -> bool {
        match key {
            "zoom-in" | "zoom-out" => {
                self.zoom(if key == "zoom-in" { 1.4 } else { 1. / 1.4 }, None, cx);
                return false;
            }
            "fit" => {
                if let Some(s) = &self.shown {
                    cx.show(&s.canvas, vec![at(0., 0.), at(WIDE, WIDE * s.tall)]);
                }
                return false;
            }
            "names" => self.names = !self.names,
            "key" => self.key = !self.key,
            "edit" => {
                self.editing = !self.editing;
                self.card = None;
                self.put_down();
            }
            "card-close" => self.card = None,
            "card-read" => {
                if let Some(note) = self.card.take() {
                    cx.open_as(&note, false, true);
                }
            }
            "stop-job" => {
                cx.request(Request::Stop { key: "save".into() });
                return false;
            }
            _ => {
                if let Some(i) = map_of(key) {
                    self.open_map(i, cx);
                } else if let Some(kind) = key.strip_prefix("kind:") {
                    if !self.hidden.remove(kind) {
                        self.hidden.insert(kind.into());
                    }
                } else {
                    return self.tool(key, cx);
                }
            }
        }
        self.changed();
        true
    }

    /// A click on the map.
    fn clicked(&mut self, c: &Click, cx: &mut Cx) -> bool {
        let Some(s) = &self.shown else { return false };
        let spot = s.fraction(c.at);
        let map = self.atlas.maps.get(s.at).and_then(|m| m.of.clone());
        if self.edit_click(c, spot, cx) {
            return true;
        }
        if c.right {
            return false;
        }
        let Some(name) = shapes::place_of(&c.shape) else {
            if c.count == 2 {
                self.zoom(2., Some(c.at), cx);
                return false;
            }
            let at = crate::edit::round(spot);
            cx.share(POINT, Some(&Spot { map, at }));
            return self.card.take().is_some();
        };
        let Some(pin) = self.pins.get(name) else {
            return false;
        };
        if c.count == 2 {
            let Some(k) = pin.inner else { return false };
            self.open_map(k, cx);
            return true;
        }
        let Some(note) = pin.note.clone() else {
            return false;
        };
        cx.open_as(&note, c.middle || c.mods.ctrl, false);
        // Say where it went: a card by the place, with a way to the note.
        self.card = (!self.editing).then_some(note);
        self.let_go = false;
        self.mark(cx);
        true
    }

    /// A key of the panel's own.
    fn command(&mut self, name: &str, cx: &mut Cx) -> bool {
        if self.editing && self.edit_command(name, cx) {
            return true;
        }
        match name {
            "stop" => self.card.take().is_some(),
            // Not in the middle of an edit, it is the vault's last change that is taken back.
            "undo" if !self.editing => {
                cx.request(Request::Undo { key: "undo".into() });
                false
            }
            _ => false,
        }
    }
}

impl Panel for MapPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(s) = &self.shown else {
            return nothing(self.trouble.as_str());
        };
        let over = [
            self.editing.then(|| (self.toolbox(cx), "top-left")),
            self.key.then(|| (self.legend(), "bottom-left")),
        ];
        let over = (over.into_iter().flatten()).map(|(card, at)| column([card]).pad(10.).prop("at", at));
        let map = stack(std::iter::once(self.canvas(cx, s)).chain(over));
        column([self.toolbar(cx), divider(), map.grow()]).gap(0.)
    }

    fn layer(&mut self, _canvas: &str, layer: &str, _: &Cx) -> Vec<lorewright_panel::Shape> {
        match &self.shown {
            Some(s) => self.shapes(s, layer),
            None => Vec::new(),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        let new = match event {
            Event::Clicked(c) if c.key.starts_with("map:") => self.clicked(&c, cx),
            Event::Clicked(c) => self.pressed(&c.key, cx),
            Event::Changed { key, value, .. } => self.set(&key, value, cx),
            Event::Dragged(d) => self.dragged(&d, cx),
            Event::Command { name, .. } => self.command(&name, cx),
            Event::Camera {
                canvas,
                camera,
                width,
                height,
            } => match &self.shown {
                Some(s) if s.canvas == canvas => {
                    self.camera = Some(camera);
                    self.first = Some(f64::from(width).min(f64::from(height) / s.tall));
                    true
                }
                _ => false,
            },
            Event::NoteOpened => {
                // Opened some other way (the Outliner, a link), it takes the card away.
                if self.card.as_ref() != cx.note.map(|n| &n.rel) {
                    self.card = None;
                }
                self.let_go = false;
                self.picked = None;
                self.moving = None;
                self.mark(cx);
                self.find_open(cx);
                true
            }
            Event::VaultChanged => {
                self.read(cx, None);
                true
            }
            Event::Query(q) => {
                self.narrow = q;
                self.link(cx);
                self.show_kept(cx);
                true
            }
            Event::Tick { .. } => self.paint(cx),
            Event::Progress { key, line, part } if key == "save" => {
                self.busy = Some(Busy { line, part });
                true
            }
            Event::Done { key, result } => self.done(&key, result, cx),
            _ => false,
        };
        if !new {
            cx.same();
        }
    }

    fn save(&self) -> Saved {
        let map = self.shown.as_ref().map(|s| &self.atlas.maps[s.at].name);
        let mut saved = Saved {
            own: serde_json::json!({
                "names": self.names,
                "key": self.key,
                "hidden": self.hidden,
                "follow": self.follow,
                "map": map,
            })
            .to_string(),
            ..Saved::default()
        };
        saved.shared.set("query", self.narrow.as_str());
        saved
    }

    fn unsaved(&self) -> bool {
        self.unsaved_edits() || self.drawing.is_some()
    }
}

impl MapPanel {
    /// Bring every place the Narrow box lets through into view.
    fn show_kept(&self, cx: &mut Cx) {
        let (Keep::Some(_), Some(s)) = (&self.keep, &self.shown) else {
            return;
        };
        let points = (self.sheet.places().iter())
            .filter(|(name, _)| self.shows(name))
            .map(|(_, f)| s.point(f.label_at()));
        cx.show(&s.canvas, points.collect());
    }
}
