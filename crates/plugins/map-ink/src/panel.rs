//! The chart: parchment, a frame, and every place in ink. Click one to open its note; opening a note
//! brings its place into view, on whichever map has it.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::query;
use lorewright_core::vault::Target;
use lorewright_map_api::places::{Map, POINT, Place, Spot};
use lorewright_panel::{
    Camera, Click, Cx, Dock, Event, Node, Panel, PanelSpec, Point, Saved, Shape, Slot, Takes, area, at,
    button, canvas, circle, column, divider, label, layer, line, nothing, rect, row, text,
};

use crate::maps::{self, Pt, Sort};

/// A map is this many units across.
const WIDE: f64 = 1000.;
/// Room for the frame round it.
const EDGE: f64 = 24.;

const PAPER: &str = "#efe3c6";
const INK: &str = "#3b2a1a";
const WASH: &str = "#b89a6a";
const WATER: &str = "#35566e";
const SEAL: &str = "#a3271f";

/// From how many pixels a unit every name shows; those of lands and ranges always do.
const NAMES_FROM: f64 = 1.4;

pub fn spec() -> PanelSpec {
    let slot = |workspace: &str, order| Slot {
        workspace: workspace.into(),
        dock: Dock::Centre,
        stack: 0,
        order,
        height: None,
    };
    PanelSpec {
        role: "map",
        title: "Ink map",
        tip: "The maps as an inked chart: click a place to open its note",
        icon: "map",
        home: Dock::Centre,
        slots: vec![slot("Everything", 1), slot("Map", 0)],
        takes: Some(Takes {
            place: "on map".into(),
            about: "Show only the places among these notes".into(),
            picked: true,
        }),
        keys: &[],
        was: &[],
        make: &|cx, saved| Box::new(Chart::new(cx, saved)),
    }
}

struct Chart {
    maps: Vec<Map>,
    /// Why there are none.
    trouble: String,
    /// The map showing, and its height for its width.
    on: usize,
    tall: f64,
    /// What each place on it is drawn as.
    sorts: BTreeMap<String, Sort>,
    /// The place the open note is, or is at.
    marked: Option<String>,
    query: String,
    /// The notes the query lets through, by path; None without one.
    kept: Option<BTreeSet<String>>,
    camera: Option<Camera>,
    rev: u64,
}

impl Chart {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let own: serde_json::Value = serde_json::from_str(&saved.own).unwrap_or_default();
        let mut c = Chart {
            maps: Vec::new(),
            trouble: String::new(),
            on: 0,
            tall: 1.,
            sorts: BTreeMap::new(),
            marked: None,
            query: saved.shared.text("query").unwrap_or_default().into(),
            kept: None,
            camera: None,
            rev: 0,
        };
        c.read(cx, own["map"].as_str());
        c
    }

    fn key(&self) -> String {
        format!("ink:{}", self.map().map_or("", |m| &m.name))
    }

    fn map(&self) -> Option<&Map> {
        self.maps.get(self.on)
    }

    /// Read the map files, and stay on the map of this name.
    fn read(&mut self, cx: &Cx, name: Option<&str>) {
        (self.maps, self.trouble) = match maps::load(&cx.vault.root) {
            Ok(m) => (m, "This vault has no map yet.".into()),
            Err(why) => (Vec::new(), why),
        };
        let on = self.maps.iter().position(|m| Some(m.name.as_str()) == name);
        self.lay_out(cx, on.unwrap_or(0));
    }

    fn lay_out(&mut self, cx: &Cx, on: usize) {
        self.on = on;
        if let Some(m) = self.maps.get(on) {
            self.tall = maps::tall(m);
            let sort = |(name, p): (&String, &Place)| (name.clone(), maps::sort(cx.vault, name, p));
            self.sorts = m.places.iter().map(sort).collect();
        }
        self.narrow(cx);
        self.mark(cx);
    }

    fn narrow(&mut self, cx: &Cx) {
        let q = query::parse(&self.query)
            .ok()
            .filter(|_| !self.query.trim().is_empty());
        self.kept = q.map(|q| {
            let fits = cx.vault.notes.iter().filter(|n| query::matches(&q, n, cx.schema));
            fits.map(|n| n.rel.clone()).collect()
        });
        self.rev += 1;
    }

    /// The note a name on the map stands for.
    fn note(cx: &Cx, name: &str) -> Option<usize> {
        match cx.vault.resolve(name) {
            Some(Target::Note(i)) => Some(i),
            _ => None,
        }
    }

    /// The open note, or the first note its place fields link to that is on a map.
    fn stands_at(&self, cx: &Cx) -> Option<usize> {
        let v = cx.vault;
        let open = v.index_of(&cx.note?.rel)?;
        let fields = cx.schema.map(|s| s.place_fields()).unwrap_or_default();
        let near = fields.iter().flat_map(|f| v.linked(open, f));
        std::iter::once(open)
            .chain(near)
            .find(|&i| self.maps.iter().any(|m| Self::named(m, cx, i).is_some()))
    }

    /// The name note `i` has on a map.
    fn named(m: &Map, cx: &Cx, i: usize) -> Option<String> {
        let stem = &cx.vault.notes[i].stem;
        (m.places.contains_key(stem).then(|| stem.clone()))
            .or_else(|| m.places.keys().find(|n| Self::note(cx, n) == Some(i)).cloned())
    }

    fn mark(&mut self, cx: &Cx) {
        let here = self.stands_at(cx).zip(self.map());
        self.marked = here.and_then(|(i, m)| Self::named(m, cx, i));
        self.rev += 1;
    }

    /// Bring the open note's place into view, turning to the map that has it.
    fn find(&mut self, cx: &mut Cx) {
        self.mark(cx);
        if self.marked.is_none()
            && let Some(i) = self.stands_at(cx)
            && let Some(k) = self.maps.iter().position(|m| Self::named(m, cx, i).is_some())
        {
            self.lay_out(cx, k);
        }
        let spot = (self.marked.as_ref().zip(self.map())).and_then(|(n, m)| m.places.get(n));
        if let Some(p) = spot {
            cx.show(&self.key(), vec![self.spot(maps::middle(p))]);
        }
    }

    fn spot(&self, [x, y]: Pt) -> Point {
        at(x * WIDE, y * WIDE * self.tall)
    }

    fn shows(&self, cx: &Cx, name: &str) -> bool {
        let Some(kept) = &self.kept else { return true };
        let note = Self::note(cx, name).map(|i| &cx.vault.notes[i].rel);
        self.marked.as_deref() == Some(name) || note.is_some_and(|n| kept.contains(n))
    }

    fn places<'a>(&'a self, cx: &'a Cx) -> impl Iterator<Item = (&'a String, &'a Place, Sort)> {
        let all = self.map().into_iter().flat_map(|m| &m.places);
        all.filter(|(n, _)| self.shows(cx, n))
            .map(|(n, p)| (n, p, self.sorts[n]))
    }

    /// The parchment and its frame.
    fn paper(&self) -> Vec<Shape> {
        let (w, h) = (WIDE, WIDE * self.tall);
        let frame = |by: f64, thick: f32| rect(at(-by, -by), at(w + by, h + by)).colour(INK).size(thick);
        vec![frame(EDGE, 3.).fill(PAPER), frame(EDGE * 0.6, 1.)]
    }

    /// Regions, rivers, roads and ranges.
    fn ground(&self, cx: &Cx) -> Vec<Shape> {
        let mut out = Vec::new();
        for (name, p, sort) in self.places(cx) {
            let on = self.marked.as_ref() == Some(name);
            let ink = if on { SEAL } else { INK };
            for part in &p.parts {
                let pts: Vec<Point> = part.iter().map(|q| self.spot(*q)).collect();
                let s = match sort {
                    _ if p.kind == "area" => area(pts)
                        .fill(if on { SEAL } else { WASH })
                        .prop("hatch", true)
                        .colour(ink)
                        .size(if on { 2.5 } else { 1.2 }),
                    Sort::Water => line(pts, if on { 4. } else { 2. })
                        .prop("curve", "smooth")
                        .colour(if on { SEAL } else { WATER }),
                    Sort::Peaks => {
                        for peak in maps::peaks(part, WIDE, self.tall, 13.) {
                            let peak = peak.map(|[x, y]| at(x, y));
                            let s = area(peak).fill(PAPER).colour(ink).size(1.4);
                            out.push(s.key(format!("place:{name}")).tip(name));
                        }
                        continue;
                    }
                    _ => line(pts, if on { 2.5 } else { 1.2 }).prop("dash", 5).colour(ink),
                };
                out.push(s.key(format!("place:{name}")).tip(name));
            }
        }
        out
    }

    /// Towns as ringed dots, sites as little diamonds, and a seal's red round the open note's.
    fn points(&self, cx: &Cx) -> Vec<Shape> {
        let mut out = Vec::new();
        for (name, p, sort) in self.places(cx).filter(|(_, p, _)| p.at.is_some()) {
            let here = self.spot(maps::middle(p));
            let on = self.marked.as_ref() == Some(name);
            let ink = if on { SEAL } else { INK };
            let mut add = |s: Shape| out.push(s.key(format!("place:{name}")).tip(name));
            if on {
                add(circle(here, 11.).colour(SEAL).prop("outline", 2));
            }
            if sort == Sort::Town {
                add(circle(here, 6.).fill(PAPER).colour(ink).prop("outline", 2));
                add(circle(here, 2.).fill(ink));
            } else {
                add(circle(here, 3.).fill(ink));
            }
            if maps::of_place(&self.maps, name).is_some() {
                add(circle(here, 14.).colour(ink).prop("outline", 1));
            }
        }
        out
    }

    /// The names in one of the layers that have them: the open note's (`here`), those of lands and
    /// ranges (`lands`), or the rest.
    fn names(&self, cx: &Cx, layer: &str) -> Vec<Shape> {
        let layer_of = |name: &String, sort: Sort| match sort {
            _ if self.marked.as_ref() == Some(name) => "here",
            Sort::Land | Sort::Peaks => "lands",
            _ => "names",
        };
        let mut all: Vec<_> = (self.places(cx))
            .filter(|(n, _, sort)| layer_of(n, *sort) == layer)
            .collect();
        // Where two would overlap, the first stays.
        all.sort_by_key(|(_, _, sort)| *sort != Sort::Land);
        let named = all.into_iter().map(|(name, p, sort)| {
            let on = self.marked.as_ref() == Some(name);
            let words = match sort {
                Sort::Land => name.to_uppercase(),
                _ => name.clone(),
            };
            let l = label(self.spot(maps::middle(p)), words)
                .colour(match sort {
                    _ if on => SEAL,
                    Sort::Water => WATER,
                    _ => INK,
                })
                .size(if sort == Sort::Land { 13. } else { 12. })
                .prop("italic", sort != Sort::Town)
                .prop("strong", sort == Sort::Town)
                .prop("halo", PAPER)
                .prop("cull", !on)
                .key(format!("place:{name}"));
            match sort {
                _ if p.at.is_some() => l.prop("dy", -15),
                Sort::Peaks => l.prop("dy", -20),
                _ => l,
            }
        });
        named.collect()
    }

    fn toolbar(&self) -> Node {
        let mut bar = Vec::new();
        for i in maps::trail(&self.maps, self.on) {
            let b = button(format!("turn:{i}"), self.maps[i].name.as_str()).small();
            bar.push(if i == self.on {
                b
            } else {
                b.style("ghost").tip("Back to this map")
            });
        }
        bar.push(button("fit", "Whole chart").small().style("ghost"));
        if self.kept.is_some() {
            bar.push(
                button("all", format!("Only {}  ×", self.query))
                    .small()
                    .tip("Show every place"),
            );
        }
        let n = self.map().map_or(0, |m| m.places.len());
        bar.push(
            text(format!("{n} places, drawn from the map file"))
                .style("small")
                .muted(),
        );
        row(bar)
            .prop("wrap", true)
            .align("center")
            .gap(4.)
            .prop("pad-x", 6)
            .prop("pad-y", 4)
    }

    fn turn(&mut self, on: usize, cx: &mut Cx) {
        if on != self.on && on < self.maps.len() {
            cx.share(POINT, None::<&Spot>);
            self.camera = None;
            self.lay_out(cx, on);
        }
    }

    fn clicked(&mut self, c: &Click, cx: &mut Cx) {
        if let Some(name) = c.shape.strip_prefix("place:") {
            if c.count == 2 {
                if let Some(k) = maps::of_place(&self.maps, name) {
                    self.turn(k, cx);
                }
            } else if let Some(i) = Self::note(cx, name) {
                cx.open_as(&cx.vault.notes[i].rel.clone(), c.middle || c.mods.ctrl, false);
            }
            return;
        }
        // A spot of bare paper: where Generate may put something new.
        let on = |v: f64, whole: f64| ((v / whole).clamp(0., 1.) * 1e4).round() / 1e4;
        let spot = Spot {
            map: self.map().and_then(|m| m.of.clone()),
            at: [on(c.at.x, WIDE), on(c.at.y, WIDE * self.tall)],
        };
        cx.share(POINT, Some(&spot));
        cx.same();
    }
}

impl Panel for Chart {
    fn view(&mut self, _: &Cx) -> Node {
        if self.maps.is_empty() {
            return nothing(self.trouble.as_str());
        }
        let zoom = self.camera.map_or(0., |c| c.zoom_x);
        let layers = [
            layer("paper", 0),
            layer("ground", self.rev),
            // Under the towns: a name's backing covers what is behind it.
            layer("lands", self.rev),
            layer("points", self.rev),
            layer("names", self.rev).prop("hidden", zoom < NAMES_FROM),
            layer("here", self.rev),
        ];
        let (from, to) = (-1.5 * EDGE, 1.5 * EDGE);
        let chart = canvas(
            &self.key(),
            at(from, from),
            at(WIDE + to, WIDE * self.tall + to),
            layers,
        );
        let chart = chart
            .prop("min-zoom", 0.5)
            .prop("max-zoom", 20)
            .prop("watch-camera", true);
        column([self.toolbar(), divider(), chart.grow()]).gap(0.)
    }

    fn layer(&mut self, _: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        match layer {
            "paper" => self.paper(),
            "ground" => self.ground(cx),
            "points" => self.points(cx),
            _ => self.names(cx, layer),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) if c.key.starts_with("ink:") => self.clicked(&c, cx),
            Event::Clicked(c) => match (c.key.as_str(), c.key.strip_prefix("turn:")) {
                (_, Some(i)) => self.turn(i.parse().unwrap_or(0), cx),
                ("all", _) => {
                    self.query.clear();
                    self.narrow(cx);
                }
                _ => cx.show(
                    &self.key(),
                    vec![at(-EDGE, -EDGE), at(WIDE + EDGE, WIDE * self.tall + EDGE)],
                ),
            },
            Event::Camera { canvas, camera, .. } if canvas == self.key() => {
                let names = |c: Option<Camera>| c.is_some_and(|c| c.zoom_x >= NAMES_FROM);
                let as_before = self.camera.is_some() && names(self.camera) == names(Some(camera));
                self.camera = Some(camera);
                if as_before {
                    cx.same();
                }
            }
            Event::NoteOpened => self.find(cx),
            Event::VaultChanged => {
                let name = self.map().map(|m| m.name.clone());
                self.read(cx, name.as_deref());
            }
            Event::Query(q) => {
                self.query = q;
                self.narrow(cx);
                let kept: Vec<Point> = self
                    .places(cx)
                    .map(|(_, p, _)| self.spot(maps::middle(p)))
                    .collect();
                cx.show(&self.key(), kept);
            }
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let mut saved = Saved {
            own: serde_json::json!({"map": self.map().map(|m| &m.name)}).to_string(),
            ..Saved::default()
        };
        saved.shared.set("query", self.query.as_str());
        saved
    }
}
