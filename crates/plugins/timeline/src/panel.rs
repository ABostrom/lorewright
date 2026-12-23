//! The Timeline panel, as plain data (docs/Panels.md): the vault's history as one zoomable strip.
//! Ages are bands across the top; dated notes sit in lanes below (by `timelines` tag, by kind, by
//! place or by group). A moment is a dot, a span a bar, a life a thin bar; a rough date ("late in the
//! age", "the 400s") is a soft bar; an age without years shows its events in order only. Another
//! teller's date is a faint ghost beside the mark.
//!
//! Lorewright zooms, pans and drags by itself. When the view comes to rest at another zoom the marks
//! are given their rows again, since names take more or less of the axis.
//!
//! Drag a mark to change its date, or a bar's right end to change when it ended; Ctrl Z takes it
//! back. Double-click empty space in a lane to start a new event there. Undated events wait in the
//! tray at the bottom: drag one onto the strip to date it.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_calendar_model::World;
use lorewright_calendar_model::timeline::{How, Kind, Mark, Present, Timeline};
use lorewright_core::note::shorten;
use lorewright_panel::{
    Camera, Click, Cx, Dock, Drag, Drop, Event, Node, Panel, PanelSpec, Point, Request, Saved, Shape, Slot,
    Takes, Value, at, button, canvas, choice, circle, column, divider, group, handle, input, label, layer,
    line, nothing, option, rect, row, scroll, text,
};

use crate::strip::{self, CLOSEST, LANE_MIN, LANE_PAD, Lanes, NewEvent, OTHER, ROW_H, Redate, label_width};

const STRIP: &str = "strip";
/// Width of the lane names on the left, in pixels.
const LEFT: f32 = 150.;
/// Height of the ages, and of the dates under them.
const BAND_H: f32 = 30.;
const SCALE_H: f32 = 22.;
const HEAD_H: f32 = BAND_H + SCALE_H;
/// Height of the words on it.
const TEXT: f32 = 11.;
/// Farther than any window reaches, in pixels.
const FAR: f32 = 10_000.;
/// The scale is drawn this many pixels either side of the middle, to be there while the view moves.
const SCALE_REACH: f64 = 4000.;
/// How wide the strip is taken to be until it says.
const GUESS_W: f64 = 1000.;
/// What is dropped from the tray, before the note's path.
const UNDATED: &str = "undated";
/// The ages' colours, in turn.
const AGES: [&str; 6] = ["#6e5035", "#35536e", "#366e35", "#5c356e", "#6e3535", "#356e5d"];

pub fn spec() -> PanelSpec {
    PanelSpec::new("timeline", "Timeline", Dock::Centre, &|cx, saved| {
        Box::new(TimelinePanel::new(cx, saved))
    })
    .tip("Every dated note on one strip, by age")
    .icon("chart-gantt")
    .slots(vec![Slot::new("Everything", Dock::Centre).order(2)])
    .takes(Takes::new("on timeline", "Draw only these notes on the Timeline").picked())
    .keys(&[("ctrl-z", "undo"), ("escape", "cancel")])
    .was(&["TimelineView"])
}

/// A lane as laid out at the zoom of the moment.
struct Lane {
    name: String,
    /// How many marks are in it, folded or not.
    count: usize,
    top: f32,
    height: f32,
    spots: Vec<Spot>,
}

/// A mark's place in its lane.
struct Spot {
    /// The mark, in the timeline's list.
    mark: usize,
    row: usize,
    name: String,
    /// Too short to be a bar.
    dot: bool,
}

struct TimelinePanel {
    world: World,
    by: Lanes,
    folded: BTreeSet<String>,
    /// Lanes moved up or down by hand, in order.
    order: Vec<String>,
    query: String,
    /// Why the query isn't one (yet).
    wrong: Option<String>,
    /// How many marks the query lets through.
    shown: usize,
    lanes: Vec<Lane>,
    /// Pixels to a unit of the axis, which the lanes are laid out for.
    scale: f64,
    /// How wide the strip is between the lane names and [`TimelinePanel::room`], in pixels.
    wide: f64,
    /// Pixels kept free at the right, for the names of what comes last to run into.
    room: f64,
    /// The middle of the view.
    middle: f64,
    /// Goes up with every new picture.
    rev: u64,
    /// A new event waiting for its name: where on the axis, and its lane.
    new_at: Option<(f64, String)>,
    new_name: String,
    status: String,
    /// What the status says once the change asked for is made.
    then: String,
}

impl TimelinePanel {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let own: serde_json::Value = serde_json::from_str(&saved.own).unwrap_or_default();
        let names = |key: &str| {
            let list = own[key].as_array().into_iter().flatten();
            list.filter_map(|n| Some(n.as_str()?.to_string()))
        };
        let (world, wrong) = strip::read(cx.vault);
        let mut panel = TimelinePanel {
            by: own["lanes"].as_str().map_or(Lanes::Tag, lanes_called),
            folded: names("folded").collect(),
            order: names("order").collect(),
            query: saved.shared.text("query").unwrap_or_default().into(),
            wrong: None,
            shown: 0,
            lanes: Vec::new(),
            scale: 1.,
            wide: GUESS_W,
            room: 0.,
            middle: 0.,
            rev: 0,
            new_at: None,
            new_name: String::new(),
            status: wrong.unwrap_or_default(),
            then: String::new(),
            world,
        };
        let (from, to) = panel.reach();
        panel.room = panel.room_in(GUESS_W);
        panel.wide = GUESS_W - panel.room;
        panel.scale = panel.wide / (to - from);
        panel.middle = (from + to) / 2.;
        panel.lay_out(cx);
        panel
    }

    /// The stretch of the axis the strip shows: all of it, and a little room.
    fn reach(&self) -> (f64, f64) {
        let tl = &self.world.tl;
        let room = (tl.u1 - tl.u0) * 0.03;
        (tl.u0 - room, tl.u1 + room)
    }

    /// The pixels to keep free at the right of a strip this wide, so that the whole of it in view has
    /// every name in view too. Names longer than most of that are still cut.
    fn room_in(&self, wide: f64) -> f64 {
        let tl = &self.world.tl;
        let (from, to) = self.reach();
        let marks = tl.marks.iter().map(|m| (m.u0, label_width(&m.name) + 14.));
        let present = tl
            .present
            .iter()
            .map(|p| (p.pos.u0, label_width(&present_words(p)) + 4.));
        let needs = marks.chain(present).map(|(u, name)| {
            // A name that starts this far along the axis ends inside the strip with this much free.
            let along = (u - from) / (to - from);
            wide - (wide - f64::from(name)) / along
        });
        let most = needs.filter(|n| n.is_finite()).fold(0., f64::max);
        most.min(wide * 0.3).ceil()
    }

    /// The corners of the strip's first view.
    fn corners(&self) -> [Point; 2] {
        let (from, to) = self.reach();
        let height = self.lanes.last().map_or(1., |l| l.top + l.height);
        [spot(from, 0.), spot(to, height)]
    }

    /// Bring the whole strip into view, from the top.
    fn fit(&self, cx: &mut Cx) {
        cx.show(STRIP, self.corners().into());
    }

    /// Sort the marks into lanes and rows for the query, the lanes and the view as they are now. A lane
    /// is as high as its marks in view need.
    fn lay_out(&mut self, cx: &Cx) {
        let tl = &self.world.tl;
        let keep = strip::matching(&self.query, tl, &cx.vault.notes, cx.schema);
        self.wrong = keep.as_ref().err().cloned();
        let keep = keep.unwrap_or_default();
        let shown: Vec<&Mark> = tl
            .marks
            .iter()
            .filter(|m| keep.as_ref().is_none_or(|k| k.contains(&m.note)))
            .collect();
        self.shown = shown.len();
        let on: BTreeSet<usize> = shown.iter().map(|m| m.note).collect();
        // Where each note's mark is in the timeline's list.
        let at: BTreeMap<usize, usize> = tl.marks.iter().enumerate().map(|(k, m)| (m.note, k)).collect();

        let left = self.middle - self.wide / 2. / self.scale;
        let mut top = 0.;
        let mut lanes = Vec::new();
        for (name, marks) in self.by.sort(shown, &self.order) {
            let x = |m: &Mark| {
                let x0 = (m.u0 - left) * self.scale;
                (x0 as f32, (x0 + (m.u1 - m.u0).max(0.) * self.scale) as f32)
            };
            let (seen, rows) = strip::pack(&marks, &on, x, Some((self.wide + self.room) as f32));
            let seen: BTreeMap<usize, usize> = seen.iter().map(|p| (p.mark.note, p.row)).collect();
            // The marks out of view share those rows until the view comes to rest over them.
            let (mut placed, _) = strip::pack(&marks, &on, x, None);
            for p in &mut placed {
                let row = seen.get(&p.mark.note).copied();
                p.row = row.unwrap_or(p.row.min(rows.max(1) - 1));
            }
            let (height, placed) = if self.folded.contains(&name) {
                (LANE_MIN, Vec::new())
            } else {
                (rows.max(1) as f32 * ROW_H + LANE_PAD * 2., placed)
            };
            let spots = placed.iter().map(|p| Spot {
                mark: at[&p.mark.note],
                row: p.row,
                name: p.name(),
                dot: p.dot(),
            });
            lanes.push(Lane {
                name,
                count: marks.len(),
                top,
                height,
                spots: spots.collect(),
            });
            top += height;
        }
        self.lanes = lanes;
        self.redraw();
    }

    fn redraw(&mut self) {
        self.rev += 1;
    }

    /// The view came to rest somewhere. True when that calls for something new to be drawn.
    fn moved(&mut self, camera: Camera, width: f32, cx: &Cx) -> bool {
        let all = f64::from(width - LEFT).max(1.);
        let room = self.room_in(all);
        let wide = all - room;
        let along = (camera.x - self.middle).abs() * camera.zoom_x;
        if along < 1. && wide == self.wide && (camera.zoom_x / self.scale - 1.).abs() < 1e-4 {
            return false;
        }
        (self.scale, self.middle, self.wide, self.room) = (camera.zoom_x, camera.x, wide, room);
        self.lay_out(cx);
        true
    }

    fn set_query(&mut self, query: String, cx: &Cx) {
        self.query = query;
        self.lay_out(cx);
    }

    /// Move a lane one place up or down.
    fn shift(&mut self, lane: &str, down: bool, cx: &Cx) -> bool {
        let mut names: Vec<String> = self.lanes.iter().map(|l| l.name.clone()).collect();
        let Some(i) = names.iter().position(|n| n == lane) else {
            return false;
        };
        let to = if down { i + 1 } else { i.wrapping_sub(1) };
        if to >= names.len() {
            return false;
        }
        names.swap(i, to);
        self.order = names;
        self.lay_out(cx);
        true
    }

    /// Ask for a change; `done` is what to say once it is made.
    fn change(
        &mut self,
        cx: &mut Cx,
        key: &str,
        label: &str,
        done: String,
        write: impl FnOnce(&mut lorewright_core::ops::Ops) -> Result<(), String>,
    ) {
        match cx.change(key, label, write) {
            Ok(()) => self.then = done,
            Err(e) => self.status = e,
        }
    }

    /// Put a note's date, or when it ended, at `u`.
    fn set_date(&mut self, note: usize, end: bool, u: f64, cx: &mut Cx) {
        let World { cal, tl } = &self.world;
        match Redate::at(cal, tl, &cx.vault.notes, note, end, u, self.scale) {
            Ok(r) => self.change(cx, "date", &r.label(), r.done(), |ops| r.write(ops)),
            Err(e) => self.status = e,
        }
    }

    fn create_event(&mut self, cx: &mut Cx) {
        let Some((u, lane)) = &self.new_at else { return };
        let World { cal, tl } = &self.world;
        let (vault, lane) = ((cx.vault, cx.schema), (self.by, lane.as_str()));
        match NewEvent::at((cal, tl), vault, &self.new_name, lane, *u, self.scale) {
            Ok(e) => self.change(cx, "create", &e.label(), e.done(), |ops| e.write(ops)),
            Err(e) => self.status = e,
        }
    }

    /// A click on the strip. True when the picture or the controls change.
    fn clicked_strip(&mut self, click: &Click, cx: &mut Cx) -> bool {
        if click.right {
            return false;
        }
        if click.shape.is_empty() {
            let y = click.at.y as f32;
            let lane = self.lanes.iter().find(|l| y >= l.top && y < l.top + l.height);
            let Some(lane) = lane.filter(|_| click.count == 2) else {
                return false;
            };
            self.new_at = Some((click.at.x, lane.name.clone()));
            self.new_name.clear();
            cx.focus("new-name");
            return true;
        }
        if let Some((what, lane)) = click.shape.split_once(':') {
            match what {
                "lane" => {
                    if !self.folded.remove(lane) {
                        self.folded.insert(lane.into());
                    }
                    self.lay_out(cx);
                    return true;
                }
                "up" | "down" => return self.shift(lane, what == "down", cx),
                _ => {}
            }
        }
        // The second click of a double click has nothing more to open.
        let note = click.shape.strip_prefix("age:").unwrap_or(&click.shape);
        if click.count == 1 && cx.vault.index_of(note).is_some() {
            cx.open_as(note, click.mods.ctrl, false);
        }
        false
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) -> bool {
        match click.key.as_str() {
            STRIP => return self.clicked_strip(click, cx),
            "fit" => {
                self.fit(cx);
                return false;
            }
            "create" => self.create_event(cx),
            "cancel" => self.new_at = None,
            key => {
                if let Some(role) = key.strip_prefix("to:") {
                    cx.hand(role, self.query.as_str());
                } else if let Some(note) = key.strip_prefix("loose:") {
                    cx.open_as(note, click.mods.ctrl || click.middle, false);
                }
                return false;
            }
        }
        true
    }

    fn changed(&mut self, key: &str, value: Value, cx: &mut Cx) -> bool {
        let Value::Text(value) = value else { return false };
        match key {
            "lanes" => {
                self.by = lanes_called(&value);
                self.order.clear();
                self.lay_out(cx);
                // Other lanes are another picture: look at it from the top.
                self.fit(cx);
            }
            // Leaving the box sends again what typing already did.
            "query" if value != self.query => self.set_query(value, cx),
            "new-name" => self.new_name = value,
            _ => return false,
        }
        true
    }

    /// A mark, or the end of one, was dragged: at the end of it, change the date.
    fn dragged(&mut self, d: &Drag, cx: &mut Cx) -> bool {
        if !d.ended {
            return false;
        }
        let (end, note) = match d.shape.strip_prefix("end:") {
            Some(note) => (true, note),
            None => (false, d.shape.as_str()),
        };
        let by = d.to.x - d.from.x;
        let mark = (cx.vault.index_of(note)).and_then(|i| self.world.tl.mark_of(i));
        if let Some(m) = mark.filter(|_| by != 0.) {
            let (i, u) = (m.note, strip::held_at(m, end) + by);
            self.set_date(i, end, u, cx);
        }
        // Back to where it was until the change is made.
        self.redraw();
        true
    }

    /// Something from the tray was dropped on the strip.
    fn dropped(&mut self, drop: &Drop, cx: &mut Cx) -> bool {
        let note = (drop.items.iter()).find_map(|i| i.strip_prefix(UNDATED)?.strip_prefix(':'));
        let Some(i) = note.and_then(|n| cx.vault.index_of(n)) else {
            return false;
        };
        self.set_date(i, false, drop.at.x, cx);
        true
    }

    /// A change, or taking one back, is done.
    fn done(&mut self, key: &str, result: Result<String, String>) -> bool {
        let then = std::mem::take(&mut self.then);
        self.status = match (key, result) {
            ("undo", Ok(what)) => format!("Undid: {what}"),
            ("undo", Err(e)) => format!("Nothing undone: {e}"),
            ("create", Ok(_)) => {
                self.new_at = None;
                then
            }
            (_, Ok(_)) => then,
            (_, Err(e)) => e,
        };
        true
    }
}

impl Panel for TimelinePanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let tl = &self.world.tl;
        let mut all = vec![self.toolbar(cx), divider()];
        all.extend(self.new_box());
        if tl.marks.is_empty() && tl.ages.is_empty() && tl.loose.is_empty() {
            all.push(nothing("No dated notes. Add a date or an age to a note."));
        } else {
            all.push(self.strip());
        }
        all.extend(self.tray(cx));
        if !self.status.is_empty() {
            all.push(divider());
            all.push(small(&self.status).prop("pad-x", 8).prop("pad-y", 2));
        }
        column(all).gap(0.)
    }

    fn layer(&mut self, _canvas: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        match layer {
            "wash" => self.wash(),
            "lines" => self.lane_lines(),
            "marks" => self.mark_shapes(cx),
            "names" => self.lane_names(),
            "head" => self.head(cx),
            _ => corner(),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        let new = match event {
            Event::Camera { camera, width, .. } => self.moved(camera, width, cx),
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::Changed { key, value, .. } => self.changed(&key, value, cx),
            Event::Dragged(d) => self.dragged(&d, cx),
            Event::Dropped(d) => self.dropped(&d, cx),
            Event::Command { name, .. } => match name.as_str() {
                "undo" => {
                    cx.request(Request::Undo { key: name });
                    false
                }
                _ => self.new_at.take().is_some(),
            },
            Event::NoteOpened => {
                self.redraw();
                true
            }
            Event::VaultChanged => {
                let (world, wrong) = strip::read(cx.vault);
                self.world = world;
                let all = self.wide + self.room;
                self.room = self.room_in(all);
                self.wide = all - self.room;
                if let Some(e) = wrong {
                    self.status = e;
                }
                self.lay_out(cx);
                true
            }
            Event::Query(query) | Event::View { query, .. } => {
                self.set_query(query, cx);
                true
            }
            Event::Done { key, result, .. } => self.done(&key, result.map(|a| a.line)),
            _ => false,
        };
        if !new {
            cx.same();
        }
    }

    fn save(&self) -> Saved {
        let lanes = Lanes::ALL.iter().find(|(by, _)| *by == self.by);
        let mut saved = Saved::own(
            serde_json::json!({
                "lanes": lanes.map(|(_, name)| name),
                "folded": self.folded,
                "order": self.order,
            })
            .to_string(),
        );
        saved.shared.set("query", self.query.as_str());
        saved
    }
}

fn lanes_called(name: &str) -> Lanes {
    Lanes::ALL
        .iter()
        .find(|(_, n)| *n == name)
        .map_or(Lanes::Tag, |(by, _)| *by)
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

/// A point of a canvas: a place on the axis, and pixels down.
fn spot(u: f64, y: f32) -> Point {
    at(u, y)
}

// The controls round the strip.
impl TimelinePanel {
    fn toolbar(&self, cx: &Cx) -> Node {
        let by = Lanes::ALL.map(|(_, name)| option(name, name));
        let (_, now) = Lanes::ALL[self.by as usize];
        let mut bar = vec![
            small("Lanes"),
            choice("lanes", now, by).small(),
            button("fit", "Fit")
                .style("ghost")
                .small()
                .tip("Show all of history"),
            input("query", self.query.as_str())
                .prop("placeholder", "Filter: a query, e.g. event && status == canon")
                .prop("live", true)
                .maybe("error", self.wrong.as_ref().map(|e| shorten(e, 60)))
                .small()
                .grow()
                .prop("min-width", 200),
        ];
        // What the strip shows, in any other panel that takes queries.
        if !self.query.trim().is_empty() {
            bar.extend(cx.takers().iter().map(|t| {
                button(format!("to:{}", t.role), t.label(0))
                    .style("ghost")
                    .small()
                    .tip(&t.takes.about)
            }));
        }
        bar.push(small(format!("{} on the strip", self.shown)));
        row(bar)
            .prop("wrap", true)
            .align("center")
            .gap(8.)
            .prop("pad-x", 8)
            .prop("pad-y", 4)
    }

    /// The box that names a new event.
    fn new_box(&self) -> Option<Node> {
        let (u, lane) = self.new_at.as_ref()?;
        let World { cal, tl } = &self.world;
        let when = strip::when(cal, tl, *u, self.scale);
        let lane = if lane == OTHER {
            String::new()
        } else {
            format!(", {lane}")
        };
        let asks = row([
            text(format!("New event, {when}{lane}:")),
            input("new-name", self.new_name.as_str())
                .prop("placeholder", "Name the new event")
                .prop("focus", true)
                .width(260.),
            button("create", "Create").style("primary").prop("enter", true),
            button("cancel", "Cancel").style("ghost"),
        ]);
        Some(
            asks.prop("wrap", true)
                .align("center")
                .gap(8.)
                .prop("pad-x", 8)
                .prop("pad-y", 4)
                .background("surface"),
        )
    }

    /// Events with no date yet, to drag onto the strip.
    fn tray(&self, cx: &Cx) -> Option<Node> {
        let loose = &self.world.tl.loose;
        if loose.is_empty() {
            return None;
        }
        let chips = loose.iter().map(|l| {
            let path = &cx.vault.notes[l.note].rel;
            row([text(&l.name).style("small")])
                .key(format!("loose:{path}"))
                .prop("clicks", true)
                .prop("drag", format!("{UNDATED}:{path}"))
                .tip(&l.reason)
                .prop("border", "border")
                .prop("rounded", 9)
                .prop("pad-x", 8)
        });
        let title = format!("Undated: {} (drag onto the timeline to set a date)", loose.len());
        let chips = row(chips).prop("wrap", true).gap(4.).pad(4.);
        let chips = scroll("tray-chips", [chips]).prop("max-height", 120);
        Some(group("tray", title, [chips]).background("surface"))
    }

    fn strip(&self) -> Node {
        let [from, to] = self.corners();
        // Never closer than a day can be told from the next.
        let first = self.wide / (to.x - from.x);
        canvas(
            STRIP,
            from,
            to,
            [
                layer("wash", self.rev).prop("space", "x"),
                layer("lines", self.rev).prop("space", "y"),
                layer("marks", self.rev),
                layer("names", self.rev).prop("space", "y"),
                layer("head", self.rev).prop("space", "x"),
                layer("corner", 1).prop("space", "screen"),
            ],
        )
        .prop("zoom", "x")
        .prop("min-zoom", 1)
        .prop("max-zoom", (CLOSEST / first).max(1.))
        .prop("keep-inside", true)
        .prop("inset-left", LEFT)
        .prop("inset-top", HEAD_H)
        .prop("inset-right", self.room)
        .prop("watch-camera", true)
        .prop("accept", vec![UNDATED.to_string()])
        .grow()
    }
}

// The strip's layers, back to front.
impl TimelinePanel {
    /// The stretch of the axis the scale is drawn for.
    fn scaled(&self) -> (f64, f64) {
        let half = SCALE_REACH / self.scale;
        (self.middle - half, self.middle + half)
    }

    /// Behind the lanes: ages without years, the edges of the others, festivals and the present day.
    fn wash(&self) -> Vec<Shape> {
        let World { cal, tl } = &self.world;
        let upright = |u: f64, width: f32| line([spot(u, HEAD_H), spot(u, FAR)], width);
        let mut out = Vec::new();
        for a in &tl.ages {
            out.push(if a.vague {
                rect(spot(a.u0, HEAD_H), spot(a.u1, FAR))
                    .size(0.)
                    .fill("muted")
                    .prop("hatch", true)
                    .prop("opacity", 0.07)
            } else {
                upright(a.u0, 1.).colour("border").prop("opacity", 0.6)
            });
        }
        let (lo, hi) = self.scaled();
        for u in strip::festivals(cal, tl, self.scale, lo, hi) {
            out.push(upright(u, 1.).colour("accent").prop("opacity", 0.15));
        }
        for p in &tl.present {
            out.push(upright(p.pos.u0, 2.).colour("accent").prop("opacity", 0.8));
        }
        out
    }

    fn lane_lines(&self) -> Vec<Shape> {
        let under = |l: &Lane| {
            let y = l.top + l.height;
            line([at(0., y), at(FAR, y)], 1.)
                .colour("border")
                .prop("opacity", 0.5)
        };
        self.lanes.iter().map(under).collect()
    }

    /// Each lane's name, which folds it, and the arrows that move it.
    fn lane_names(&self) -> Vec<Shape> {
        // Their column is closed above and below them too, so the strip never shows through it.
        let mut out = vec![rect(at(0., -FAR), at(LEFT, FAR)).size(0.).fill("background")];
        for l in &self.lanes {
            let key = format!("lane:{}", l.name);
            let bottom = l.top + l.height;
            let y = l.top + LANE_MIN / 2.;
            out.push(
                rect(at(0., l.top), at(LEFT, bottom))
                    .key(&key)
                    .size(0.)
                    .fill("surface")
                    .prop("cursor", "pointer"),
            );
            let mark = if self.folded.contains(&l.name) {
                "▸"
            } else {
                "▾"
            };
            out.push(
                label(at(8., y), format!("{mark} {}  {}", l.name, l.count))
                    .key(&key)
                    .size(TEXT)
                    .prop("anchor", "left")
                    .prop("strong", true)
                    .prop("width", LEFT - 48.)
                    .prop("cursor", "pointer")
                    .tip(if self.folded.contains(&l.name) {
                        format!("{}: unfold", l.name)
                    } else {
                        format!("{}: fold", l.name)
                    }),
            );
            for (what, arrow, x) in [("up", "▲", LEFT - 28.), ("down", "▼", LEFT - 12.)] {
                out.push(
                    label(at(x, y), arrow)
                        .key(format!("{what}:{}", l.name))
                        .colour("muted")
                        .prop("cursor", "pointer")
                        .prop("hover-colour", "text")
                        .tip(format!("Move {} {what}", l.name)),
                );
            }
            out.push(line([at(0., bottom), at(LEFT, bottom)], 1.).colour("border"));
        }
        if let Some(l) = self.lanes.last() {
            out.push(line([at(LEFT, 0.), at(LEFT, l.top + l.height)], 1.).colour("border"));
        }
        out
    }

    fn mark_shapes(&self, cx: &Cx) -> Vec<Shape> {
        let open = cx.note.map(|n| n.rel.as_str());
        let mut out = Vec::new();
        for lane in &self.lanes {
            for s in &lane.spots {
                let m = &self.world.tl.marks[s.mark];
                let path = &cx.vault.notes[m.note].rel;
                let top = lane.top + LANE_PAD + s.row as f32 * ROW_H;
                self.ghosts(m, path, top, &mut out);
                self.mark(m, s, path, top, open == Some(path), &mut out);
            }
        }
        out
    }

    /// One mark: a dot, a bar or a soft bar, and its name.
    fn mark(&self, m: &Mark, s: &Spot, path: &str, top: f32, open: bool, out: &mut Vec<Shape>) {
        let colour = format!("trait:{}", m.trait_);
        let tip = format!("{}\n{}", m.name, strip::about(&self.world.tl, m).join("\n"));
        let drags = strip::draggable(m);
        // The dot or bar and the name are one thing, so either can be pointed at and dragged.
        let whole = |shape: Shape| {
            let shape = shape
                .key(path)
                .tip(&tip)
                .prop("cursor", if drags { "grab" } else { "pointer" });
            if drags { shape.prop("drag", "x") } else { shape }
        };
        let name = |at: Point| {
            let mut name = label(at, &s.name)
                .size(TEXT)
                .prop("anchor", "left")
                .prop("opacity", if open { 1. } else { 0.85 });
            if m.kind == Kind::Life {
                name = name.prop("italic", true);
            }
            name
        };
        if s.dot {
            let centre = spot(m.u0, top + ROW_H / 2. - 2.);
            let dot = circle(centre, 5.).prop("outline", 2);
            let dot = match (open, m.start.how == How::Order) {
                (true, true) => dot.colour("accent"),
                (false, true) => dot.colour(&colour),
                (true, false) => dot.fill(&colour).colour("accent"),
                (false, false) => dot.fill(&colour),
            };
            out.push(whole(dot));
            out.push(whole(name(centre).prop("dx", 9)));
            return;
        }
        let height = match m.kind {
            Kind::Life => 3.,
            Kind::Span => 4.,
            Kind::Event => 6.,
        };
        // The name runs along the top of its bar, and stays on screen as long as the bar is.
        let mut over = name(spot(m.u0, top + 5.));
        over.points.push(spot(m.u1, top + 5.));
        out.push(whole(over));
        let y = top + 13.;
        let soft = strip::soft(m);
        let faint = if m.kind == Kind::Span { 0.35 } else { 1. };
        let mut bar = rect(spot(m.u0, y), spot(m.u1, y + height))
            .size(0.)
            .fill(&colour)
            .prop("rounded", height / 2.)
            .prop("opacity", if soft { faint * 0.55 } else { faint });
        if soft {
            bar = bar.prop("fade", "both");
        } else if m.ongoing {
            // A life still going at the present day.
            bar = bar.prop("fade", "end");
        }
        out.push(whole(bar));
        if open {
            out.push(whole(
                rect(spot(m.u0, y - 1.), spot(m.u1, y + height + 1.))
                    .colour("accent")
                    .prop("rounded", height / 2. + 1.),
            ));
        }
        if m.end.is_some() && drags {
            out.push(
                handle(spot(m.u1, y + height / 2.))
                    .key(format!("end:{path}"))
                    .size(7.)
                    .prop("of", path)
                    .prop("vertex", 1)
                    .prop("drag", "x")
                    .prop("near", vec![path.to_string()])
                    .prop("only-near", true)
                    .prop("cursor", "ew-resize")
                    .tip("Drag to change when it ended"),
            );
        }
    }

    /// Other tellers' dates for a mark, in the same row.
    fn ghosts(&self, m: &Mark, path: &str, top: f32, out: &mut Vec<Shape>) {
        for (k, a) in m.accounts.iter().enumerate() {
            let (from, to) = (a.start.u0, a.end.as_ref().map_or(a.start.u1, |e| e.u1));
            let y = top + 3.;
            let shape = || {
                let shape = if ((to - from) * self.scale) < 10. {
                    let dot = rect(spot(from, y + 5.), spot(from, y + 5.));
                    let mut dot = dot.prop("width", 10).prop("height", 10);
                    dot.points.truncate(1);
                    dot
                } else {
                    rect(spot(from, y), spot(to, y + 10.))
                };
                shape.prop("rounded", 5)
            };
            let colour = format!("trait:{}", m.trait_);
            out.push(
                shape()
                    .key(format!("told:{path}#{k}"))
                    .size(0.)
                    .fill(&colour)
                    .prop("opacity", 0.12)
                    .tip(format!(
                        "{}\nAs {} tells it: {}\nElsewhere: {}",
                        m.name, a.teller, a.start.text, m.start.text
                    )),
            );
            out.push(shape().colour(&colour).prop("dash", 3).prop("opacity", 0.7));
        }
    }

    /// Over the lanes: the ages, and the scale of dates in the world's own words.
    fn head(&self, cx: &Cx) -> Vec<Shape> {
        let tl = &self.world.tl;
        let (from, to) = self.reach();
        let (lo, hi) = self.scaled();
        let mut out = vec![
            // It has a key so that a double click here isn't one on the lane behind it.
            rect(spot(from, 0.), spot(to, HEAD_H))
                .key("head")
                .size(0.)
                .fill("background"),
        ];
        for (k, a) in tl.ages.iter().enumerate() {
            let band = rect(spot(a.u0, 0.), spot(a.u1, BAND_H - 2.));
            let band = band.size(0.).fill(AGES[k % AGES.len()]);
            let mut name = label(spot(a.u0, BAND_H / 2. - 1.), age_name(tl, k)).size(13.);
            name.points.push(spot(a.u1, BAND_H / 2. - 1.));
            let name = name
                .prop("anchor", "left")
                .prop("dx", 8)
                .prop("strong", true)
                .prop("width", ((a.u1 - a.u0) * self.scale - 12.).max(1.))
                .colour("#e6e6e6");
            let path = a.note.map(|i| format!("age:{}", cx.vault.notes[i].rel));
            let opens = |shape: Shape| match &path {
                Some(path) => shape.key(path).prop("cursor", "pointer"),
                None => shape,
            };
            out.push(opens(if a.vague { band.prop("hatch", true) } else { band }));
            out.push(opens(name));
            let edge = line([spot(a.u1, 0.), spot(a.u1, BAND_H - 2.)], 1.);
            out.push(edge.colour("background"));
        }

        // The dates step aside for the present day.
        let middle = BAND_H + SCALE_H / 2.;
        let present: Vec<(f64, String)> = tl.present.iter().map(|p| (p.pos.u0, present_words(p))).collect();
        let taken = |u: f64, text: &str| {
            let wide = |t: &str| f64::from(label_width(t)) / self.scale;
            present
                .iter()
                .any(|(p, t)| u < p + wide(t) && u + wide(text) > *p)
        };
        for (u, date) in strip::ticks(tl, self.scale, lo, hi) {
            out.push(line([spot(u, BAND_H), spot(u, HEAD_H)], 1.).colour("border"));
            if !taken(u, &date) {
                out.push(
                    label(spot(u, middle), date)
                        .size(TEXT)
                        .colour("muted")
                        .prop("anchor", "left")
                        .prop("dx", 4),
                );
            }
        }
        for (u, words) in present {
            out.push(line([spot(u, BAND_H), spot(u, HEAD_H)], 2.).colour("accent"));
            out.push(
                label(spot(u, middle), words)
                    .size(TEXT)
                    .colour("accent")
                    .prop("anchor", "left")
                    .prop("dx", 4),
            );
        }
        out.push(line([spot(from, HEAD_H), spot(to, HEAD_H)], 1.).colour("border"));
        out
    }
}

/// What the line of a present day says.
fn present_words(p: &Present) -> String {
    format!("{} · {}", p.label, p.pos.text)
}

/// An age's name on its band.
fn age_name(tl: &Timeline, k: usize) -> String {
    let a = &tl.ages[k];
    if a.vague {
        format!("{}  ·  order only", a.name)
    } else {
        a.name.clone()
    }
}

/// Over where the ages and the lane names meet.
fn corner() -> Vec<Shape> {
    vec![
        rect(at(0., 0.), at(LEFT, HEAD_H))
            .key("corner")
            .size(0.)
            .fill("background"),
        label(at(6., 14.), "Wheel zooms, drag pans")
            .size(TEXT)
            .colour("muted")
            .prop("anchor", "left"),
        line([at(0., HEAD_H), at(LEFT, HEAD_H)], 1.).colour("border"),
        line([at(LEFT, 0.), at(LEFT, HEAD_H)], 1.).colour("border"),
    ]
}
