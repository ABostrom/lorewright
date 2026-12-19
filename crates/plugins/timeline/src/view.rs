//! The vault's history as one zoomable strip. Ages are bands across the top; dated notes sit in
//! lanes below (by `timelines` tag, by kind, by place or by group). A moment is a dot, a span a bar,
//! a life a thin bar; a rough date ("late in the age", "the 400s") is a soft bar; an age without
//! years shows its events in order only. Another teller's date is a faint ghost beside the mark.
//!
//! Wheel zooms about the cursor (Shift + wheel, or a touchpad, pans). Drag a mark to change its
//! date (drag a bar's right end to change when it ended); Ctrl Z takes it back. Double-click empty
//! space in a lane to start a new event there. Undated events wait in the tray at the bottom: drag
//! one onto the strip to date it. All of the date logic is in [`crate::model`].

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::model::{self as timeline, Calendar, How, Kind, Mark, Timeline};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::query;

use lorewright_plugin_ui::{HostEvent, HostRef, MadeView};

/// Width of the lane names on the left.
const LEFT: f32 = 150.;
const BAND_H: f32 = 30.;
const SCALE_H: f32 = 22.;
const ROW_H: f32 = 22.;
const LANE_PAD: f32 = 6.;
/// A parent event opens out to show what happened inside it once its bar is this wide.
const OPEN_AT: f32 = 140.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lanes {
    Tag,
    Kind,
    Place,
    Group,
    One,
}

impl Lanes {
    const ALL: [(Lanes, &'static str); 5] = [
        (Lanes::Tag, "Tag"),
        (Lanes::Kind, "Kind"),
        (Lanes::Place, "Place"),
        (Lanes::Group, "Group"),
        (Lanes::One, "One lane"),
    ];
}

const OTHER: &str = "Other";
/// The panel's name, which other views hand queries to.
pub const PANEL: &str = "TimelineView";

fn lane_keys(m: &Mark, mode: Lanes) -> Vec<String> {
    match mode {
        Lanes::Tag if m.tags.is_empty() => vec![OTHER.into()],
        Lanes::Tag => m.tags.clone(),
        Lanes::Kind => vec![match m.kind {
            Kind::Event => "Events".into(),
            Kind::Life => "People".into(),
            Kind::Span => {
                let mut t = m.trait_.clone();
                if let Some(c) = t.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                if t.is_empty() { OTHER.into() } else { t }
            }
        }],
        Lanes::Place => vec![m.place.clone().unwrap_or_else(|| OTHER.into())],
        Lanes::Group => vec![m.group.clone().unwrap_or_else(|| OTHER.into())],
        Lanes::One => vec!["Everything".into()],
    }
}

/// A mark being dragged to a new date.
struct Drag {
    note: usize,
    /// Dragging the end of a span rather than the whole mark.
    end: bool,
    from: Point<Pixels>,
    dx: f32,
    /// Dragged in from the tray (no mark yet).
    from_tray: bool,
}

/// Makes the panel for the app.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| TimelineView::new(host, cx)))
}

pub struct TimelineView {
    focus_handle: FocusHandle,
    host: HostRef,
    /// The laid-out history, rebuilt when the vault changes.
    built: Option<(Calendar, Timeline)>,
    dirty: bool,
    /// Pixels per unit of the axis, and the unit at the left edge of the strip.
    ppu: f64,
    left_u: f64,
    fitted: bool,
    /// How far the lanes are scrolled down.
    vscroll: f32,
    mode: Lanes,
    collapsed: BTreeSet<String>,
    /// Lanes moved up or down by hand, in order.
    order: Vec<String>,
    query: Option<Entity<InputState>>,
    name: Option<Entity<InputState>>,
    filter: String,
    filter_error: Option<String>,
    hover: Option<(usize, Point<Pixels>)>,
    hover_ghost: Option<(usize, usize, Point<Pixels>)>,
    /// A query handed over by another view ("Show on timeline"), applied at the next draw.
    incoming: Option<String>,
    drag: Option<Drag>,
    pan: Option<Point<Pixels>>,
    panned: f32,
    /// A new event waiting for its name: where on the axis, and its lane.
    new_at: Option<(f64, String)>,
    tray_open: bool,
    status: String,
    view: Rc<Cell<Bounds<Pixels>>>,
    _subs: Vec<Subscription>,
}

impl TimelineView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |e, cx| {
                let _ = me.update(cx, |this, cx| {
                    if e == HostEvent::QueryHandedOver
                        && let Some(q) = this.host.clone().take_query(PANEL, cx)
                    {
                        this.incoming = Some(q);
                    }
                    if e.vault_changed() {
                        this.dirty = true;
                        if e == HostEvent::VaultOpened {
                            this.fitted = false;
                        }
                    }
                    cx.notify()
                });
            }),
        )];
        TimelineView {
            focus_handle: cx.focus_handle(),
            host,
            built: None,
            dirty: true,
            ppu: 0.05,
            left_u: 0.,
            fitted: false,
            vscroll: 0.,
            mode: Lanes::Tag,
            collapsed: BTreeSet::new(),
            order: Vec::new(),
            query: None,
            name: None,
            filter: String::new(),
            filter_error: None,
            hover: None,
            hover_ghost: None,
            incoming: None,
            drag: None,
            pan: None,
            panned: 0.,
            new_at: None,
            tray_open: true,
            status: String::new(),
            view: Rc::new(Cell::new(Bounds::default())),
            _subs: subs,
        }
    }

    fn rebuild(&mut self, cx: &App) {
        if !self.dirty && self.built.is_some() {
            return;
        }
        self.dirty = false;
        let host = self.host.clone();
        let Some(v) = host.vault(cx) else {
            self.built = None;
            return;
        };
        let cal = match Calendar::load(&v.root) {
            Ok(c) => c,
            Err(e) => {
                self.status = e;
                Calendar::default()
            }
        };
        let tl = Timeline::build(&v.notes, &cal);
        self.built = Some((cal, tl));
    }

    /// Width of the strip (without the lane names).
    fn strip_w(&self) -> f32 {
        (f32::from(self.view.get().size.width) - LEFT).max(100.)
    }

    fn fit(&mut self) {
        let Some((_, tl)) = &self.built else { return };
        let w = self.strip_w() as f64;
        let span = (tl.u1 - tl.u0).max(1.);
        self.ppu = (w * 0.94) / span;
        self.left_u = tl.u0 - span * 0.03;
        self.fitted = true;
    }

    fn x_of(&self, u: f64) -> f32 {
        ((u - self.left_u) * self.ppu) as f32
    }

    fn u_at(&self, window_x: Pixels) -> f64 {
        let x = f32::from(window_x - self.view.get().origin.x) - LEFT;
        self.left_u + x as f64 / self.ppu
    }

    fn zoom_at(&mut self, factor: f64, window_x: Pixels, cx: &mut Context<Self>) {
        let u = self.u_at(window_x);
        let max = 400.;
        let min = self
            .built
            .as_ref()
            .map(|(_, tl)| self.strip_w() as f64 * 0.2 / (tl.u1 - tl.u0).max(1.))
            .unwrap_or(1e-6);
        self.ppu = (self.ppu * factor).clamp(min, max);
        let x = f32::from(window_x - self.view.get().origin.x) - LEFT;
        self.left_u = u - x as f64 / self.ppu;
        cx.notify();
    }

    fn pan_px(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        self.left_u -= dx as f64 / self.ppu;
        self.vscroll = (self.vscroll - dy).max(0.);
        cx.notify();
    }

    /// A tidy step between ticks, in years, for the current zoom.
    fn step(&self) -> f64 {
        let raw = 90. / self.ppu;
        let mag = 10f64.powf(raw.log10().floor());
        let n = raw / mag;
        let m = if n < 1.5 {
            1.
        } else if n < 3.5 {
            2.
        } else if n < 7.5 {
            5.
        } else {
            10.
        };
        m * mag
    }

    /// Snap a year to the unit the zoom shows: whole years at least, or days when months exist.
    fn snap(&self, y: f64, months: bool) -> f64 {
        let s = self.step() / 10.;
        if s < 1. && months {
            return y;
        }
        let unit = if s < 1. { 1. } else { 10f64.powf(s.log10().floor()) };
        (y / unit).round() * unit
    }

    fn set_date(&mut self, note: usize, end: bool, u: f64, cx: &mut Context<Self>) {
        let Some((cal, tl)) = &self.built else { return };
        let Some(y) = tl.u_to_year(u) else {
            let age = tl.age_at(u).map(|k| tl.ages[k].name.clone()).unwrap_or_default();
            self.status = format!("{age} keeps no years: set this one by its age or order instead.");
            cx.notify();
            return;
        };
        let y = self.snap(y, !cal.months.is_empty());
        let value = tl.world(y);
        let host = self.host.clone();
        let Some(v) = host.vault(cx) else { return };
        let target = timeline::write_target(tl, &v.notes, cal, note, end, &value);
        let name = v.notes[note].stem.clone();
        let (field, value) = match target {
            Ok(t) => t,
            Err(e) => {
                self.status = e;
                cx.notify();
                return;
            }
        };
        let plain = value.parse::<f64>().ok();
        let label = format!("date {name}");
        let result = self.host.clone().run(
            &label,
            Box::new(|ops| match plain {
                Some(y) => ops.set_number(&name, &field, y),
                None => ops.set(&name, &field, std::slice::from_ref(&value)),
            }),
            cx,
        );
        self.status = match result {
            Ok(_) => format!(
                "{name}: {} {value} (Ctrl Z takes it back)",
                if end { "ends" } else { "now" }
            ),
            Err(e) => e,
        };
        self.dirty = true;
        cx.notify();
    }

    fn create_event(&mut self, cx: &mut Context<Self>) {
        let Some((u, lane)) = self.new_at.clone() else {
            return;
        };
        let name = self
            .name
            .as_ref()
            .map(|n| n.read(cx).value().to_string())
            .unwrap_or_default();
        let name = name.trim().to_string();
        if name.is_empty() {
            self.status = "Give the new event a name.".into();
            cx.notify();
            return;
        }
        let Some((cal, tl)) = &self.built else { return };
        let date = match tl.u_to_year(u) {
            Some(y) => tl.world(self.snap(y, !cal.months.is_empty())),
            // In an age without years, the event belongs to the age.
            None => match tl.age_at(u).and_then(|k| tl.ages[k].note) {
                Some(i) => format!("[[{}]]", self.host.vault(cx).unwrap().notes[i].stem),
                None => String::new(),
            },
        };
        let host = self.host.clone();
        let Some(v) = host.vault(cx) else { return };
        // File it beside the nearest event in time.
        let folder = tl
            .marks
            .iter()
            .filter(|m| m.kind == Kind::Event)
            .min_by(|a, b| {
                (a.u0 - u)
                    .abs()
                    .partial_cmp(&(b.u0 - u).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|m| {
                let rel = &v.notes[m.note].rel;
                rel.rsplit_once('/')
                    .map(|(d, _)| d.to_string())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let has = |field: &str| {
            host.schema(cx)
                .is_none_or(|s| s.field(&["event".to_string()], field).is_some())
        };
        let mut fields: Vec<(String, Vec<String>)> = Vec::new();
        let year = date.parse::<f64>().ok();
        if !date.is_empty() && year.is_none() {
            let key = if date.starts_with("[[") { "era" } else { "date" };
            fields.push((key.into(), vec![date.clone()]));
        }
        if lane != OTHER {
            match self.mode {
                Lanes::Tag => fields.push(("timelines".into(), vec![lane.clone()])),
                Lanes::Place if has("location") => {
                    fields.push(("location".into(), vec![format!("[[{lane}]]")]))
                }
                Lanes::Group if has("participants") => {
                    fields.push(("participants".into(), vec![format!("[[{lane}]]")]))
                }
                _ => {}
            }
        }
        let result = self.host.clone().run(
            &format!("new event {name}"),
            Box::new(|ops| {
                ops.create(&["event".to_string()], &name, &folder, &fields)?;
                if let Some(y) = year {
                    ops.set_number(&name, "date", y)?;
                }
                Ok(())
            }),
            cx,
        );
        self.status = match result {
            Ok(_) => format!("Made {name} ({date})."),
            Err(e) => e,
        };
        self.new_at = None;
        self.dirty = true;
        cx.notify();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let r = self.host.clone().undo(cx);
        self.status = match r {
            Ok(label) => format!("Undid: {label}"),
            Err(e) => format!("Nothing undone: {e}"),
        };
        self.dirty = true;
        cx.notify();
    }

    fn ensure_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_none() {
            let q = cx.new(|cx| {
                InputState::new(window, cx).placeholder("Narrow: a query, e.g. event && timelines == vecna")
            });
            self._subs
                .push(cx.subscribe(&q, |this: &mut Self, s, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.filter = s.read(cx).value().to_string();
                        cx.notify();
                    }
                }));
            self.query = Some(q);
        }
        if let (Some(q), Some(input)) = (self.incoming.take(), self.query.clone()) {
            self.filter = q.clone();
            input.update(cx, |s, cx| s.set_value(q, window, cx));
        }
        if self.name.is_none() {
            let n = cx.new(|cx| InputState::new(window, cx).placeholder("Name the new event"));
            self._subs
                .push(cx.subscribe(&n, |this: &mut Self, _, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. }) {
                        this.create_event(cx);
                    }
                }));
            self.name = Some(n);
        }
    }
}

impl EventEmitter<PanelEvent> for TimelineView {}

impl Focusable for TimelineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for TimelineView {
    fn panel_name(&self) -> &'static str {
        PANEL
    }
}

impl Panel for TimelineView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Timeline"
    }
}

/// Rough width of a label in pixels (text_xs).
fn label_w(s: &str) -> f32 {
    s.chars().count() as f32 * 6.4 + 10.
}

struct Placed<'a> {
    m: &'a Mark,
    x0: f32,
    x1: f32,
    row: usize,
    /// Its parent is too narrow to open: it hides inside, and the parent shows how many.
    inside: usize,
}

impl Render for TimelineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_inputs(window, cx);
        self.rebuild(cx);
        let theme = cx.theme().clone();
        let view = self.view.clone();
        let measure = canvas(
            move |bounds, window, _| {
                if view.get() != bounds {
                    view.set(bounds);
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        let Some((_, _)) = self.built.as_ref() else {
            return div()
                .size_full()
                .p_3()
                .child("No vault open.")
                .child(measure)
                .into_any_element();
        };
        if !self.fitted && f32::from(self.view.get().size.width) > 0. {
            self.fit();
        }
        let (cal, tl) = self.built.clone().unwrap();
        let (cal, tl) = (&cal, &tl);
        let host = self.host.clone();
        let current = host.current(cx);
        let notes = host.vault(cx).map(|v| v.notes.as_slice()).unwrap_or(&[]);
        let dragged_name = self
            .drag
            .as_ref()
            .and_then(|d| notes.get(d.note))
            .map(|n| n.stem.clone())
            .unwrap_or_default();

        // Narrow by query.
        let (keep, filter_error): (Option<BTreeSet<usize>>, Option<String>) = if self.filter.trim().is_empty()
        {
            (None, None)
        } else {
            match query::parse(&self.filter) {
                Ok(e) => (
                    Some(
                        tl.marks
                            .iter()
                            .filter(|m| query::matches(&e, &notes[m.note], host.schema(cx)))
                            .map(|m| m.note)
                            .collect(),
                    ),
                    None,
                ),
                Err(e) => (None, Some(e)),
            }
        };
        self.filter_error = filter_error;
        let shown: Vec<&Mark> = tl
            .marks
            .iter()
            .filter(|m| keep.as_ref().is_none_or(|k| k.contains(&m.note)))
            .collect();

        let strip_w = self.strip_w();
        let drag_note = self
            .drag
            .as_ref()
            .filter(|d| !d.from_tray)
            .map(|d| (d.note, d.end, d.dx));

        // Lanes, biggest first, unless moved by hand.
        let mut lanes: BTreeMap<String, Vec<&Mark>> = BTreeMap::new();
        for m in &shown {
            for k in lane_keys(m, self.mode) {
                lanes.entry(k).or_default().push(m);
            }
        }
        let mut names: Vec<String> = lanes.keys().cloned().collect();
        names.sort_by_key(|k| (k == OTHER, std::cmp::Reverse(lanes[k].len()), k.to_lowercase()));
        let rank = |k: &String| self.order.iter().position(|o| o == k).unwrap_or(usize::MAX);
        names.sort_by_key(|k| rank(k));

        // Ages: bands across the top, and a faint wash down the lanes for ages without years.
        let mut bands = div().relative().h(px(BAND_H)).w_full().overflow_hidden();
        let mut wash = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(LEFT))
            .right_0()
            .overflow_hidden();
        for (k, a) in tl.ages.iter().enumerate() {
            let x0 = self.x_of(a.u0);
            let x1 = self.x_of(a.u1);
            if x1 < 0. || x0 > strip_w {
                continue;
            }
            let hue = [0.08, 0.58, 0.33, 0.78, 0.0, 0.45][k % 6];
            let colour = hsla(hue, 0.35, 0.32, 1.);
            let note = a.note;
            let label = if a.vague {
                format!("{}  ·  order only", a.name)
            } else {
                a.name.clone()
            };
            bands = bands.child(
                div()
                    .id(("tl-age", k))
                    .absolute()
                    .top_0()
                    .h(px(BAND_H - 2.))
                    .left(px(LEFT + x0))
                    .w(px((x1 - x0).max(2.)))
                    .bg(colour)
                    .border_r_1()
                    .border_color(theme.background)
                    .when(a.vague, |d| d.bg(pattern_slash(colour, 2., 6.)))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui_kit::white().opacity(0.9))
                    .cursor_pointer()
                    // The name stays in view while the band runs off the left edge.
                    .child(div().pl(px(8. + (-x0).max(0.))).pr_2().truncate().child(label))
                    .when_some(note, |d, i| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.host.open_note(i, cx);
                        }))
                    }),
            );
            if a.vague {
                wash = wash.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(x0))
                        .w(px((x1 - x0).max(2.)))
                        .bg(pattern_slash(theme.muted.opacity(0.35), 1., 10.)),
                );
            } else {
                wash = wash.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(x0))
                        .w(px(1.))
                        .bg(theme.border.opacity(0.6)),
                );
            }
        }

        // The scale: ticks in world dates, inside ages that have years.
        let mut scale = div()
            .relative()
            .h(px(SCALE_H))
            .w_full()
            .overflow_hidden()
            .border_b_1()
            .border_color(theme.border);
        let step = self.step();
        let lo_u = self.left_u;
        let hi_u = self.left_u + strip_w as f64 / self.ppu;
        let mut ticks = 0;
        for s in &tl.axis {
            let y0 = timeline_u_to_year(s, lo_u.max(s.u0));
            let y1 = timeline_u_to_year(s, hi_u.min(s.u1));
            if y1 < y0 {
                continue;
            }
            let mut y = (y0 / step).ceil() * step;
            while y <= y1 && ticks < 400 {
                let x = self.x_of(s.u0 + (y - s.y0));
                scale = scale.child(
                    div()
                        .absolute()
                        .left(px(LEFT + x))
                        .top_0()
                        .h_full()
                        .border_l_1()
                        .border_color(theme.border)
                        .pl_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(tl.world(y)),
                );
                y += step;
                ticks += 1;
            }
        }
        // Festivals, when zoomed in far enough to see single years.
        if self.ppu > 60. && !cal.months.is_empty() {
            let days: u32 = cal.months.iter().map(|m| m.days).sum::<u32>().max(1);
            for f in &cal.festivals {
                let Some(mi) = cal
                    .months
                    .iter()
                    .position(|m| m.name.eq_ignore_ascii_case(&f.month))
                else {
                    continue;
                };
                let before: u32 = cal.months[..mi].iter().map(|m| m.days).sum();
                let frac = (before + f.day.saturating_sub(1)) as f64 / days as f64;
                for s in &tl.axis {
                    let y0 = timeline_u_to_year(s, lo_u.max(s.u0)).floor();
                    let y1 = timeline_u_to_year(s, hi_u.min(s.u1)).ceil();
                    let mut y = y0;
                    while y <= y1 {
                        let x = self.x_of(s.u0 + (y + frac - s.y0));
                        wash = wash.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(px(x))
                                .w(px(1.))
                                .bg(theme.primary.opacity(0.15)),
                        );
                        y += 1.;
                    }
                }
            }
        }
        // The present day.
        for p in &tl.present {
            let x = self.x_of(p.pos.u0);
            wash = wash.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(x))
                    .w(px(2.))
                    .bg(theme.primary.opacity(0.8)),
            );
            scale = scale.child(
                div()
                    .absolute()
                    .left(px(LEFT + x + 3.))
                    .top_0()
                    .text_xs()
                    .text_color(theme.primary)
                    .child(format!("{} · {}", p.label, p.pos.text)),
            );
        }

        // The lanes.
        let mut body = div().relative().w_full();
        let mut y_top = -self.vscroll;
        let on = shown.iter().map(|m| m.note).collect::<BTreeSet<_>>();
        for key in &names {
            let list = &lanes[key];
            let collapsed = self.collapsed.contains(key);
            // Which children are hidden in a parent too narrow to open.
            let parent_w = |p: usize| -> Option<f32> {
                let m = list.iter().find(|m| m.note == p)?;
                Some(((m.u1 - m.u0) * self.ppu) as f32)
            };
            let mut placed: Vec<Placed> = Vec::new();
            let mut hidden_in: BTreeMap<usize, usize> = BTreeMap::new();
            for m in list.iter() {
                if let Some(p) = m.parent.filter(|p| on.contains(p))
                    && parent_w(p).is_some_and(|w| w < OPEN_AT)
                {
                    *hidden_in.entry(p).or_default() += 1;
                    continue;
                }
                let mut x0 = self.x_of(m.u0);
                let mut x1 = self.x_of(m.u1).max(x0);
                if let Some((n, end, dx)) = drag_note
                    && n == m.note
                {
                    if end {
                        x1 += dx;
                    } else {
                        x0 += dx;
                        x1 += dx;
                    }
                }
                let point = x1 - x0 < 6.;
                let reach = if point {
                    x0 + 8. + label_w(&m.name)
                } else {
                    x1.max(x0 + label_w(&m.name))
                };
                if reach < -20. || x0 > strip_w + 20. {
                    placed.push(Placed {
                        m,
                        x0,
                        x1,
                        row: usize::MAX,
                        inside: 0,
                    });
                    continue;
                }
                placed.push(Placed {
                    m,
                    x0,
                    x1,
                    row: 0,
                    inside: 0,
                });
            }
            for p in &mut placed {
                p.inside = hidden_in.get(&p.m.note).copied().unwrap_or(0);
            }
            // Pack into rows: parents before their children, then left to right.
            let mut rows: Vec<f32> = Vec::new();
            let mut order: Vec<usize> = (0..placed.len())
                .filter(|&i| placed[i].row != usize::MAX)
                .collect();
            order.sort_by(|&a, &b| {
                placed[a]
                    .x0
                    .partial_cmp(&placed[b].x0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then((placed[a].m.parent.is_some()).cmp(&placed[b].m.parent.is_some()))
            });
            for i in order {
                let p = &placed[i];
                let point = p.x1 - p.x0 < 6.;
                let start = if point { p.x0 - 6. } else { p.x0 };
                let mut label = label_w(&p.m.name);
                if p.inside > 0 {
                    label += 24.;
                }
                let end = if point {
                    p.x0 + 8. + label
                } else {
                    p.x1.max(p.x0 + label)
                };
                let row = rows.iter().position(|&r| r + 6. < start).unwrap_or_else(|| {
                    rows.push(f32::MIN);
                    rows.len() - 1
                });
                rows[row] = end;
                placed[i].row = row;
            }
            let nrows = if collapsed { 0 } else { rows.len().max(1) };
            let lane_h = nrows as f32 * ROW_H + LANE_PAD * 2.;
            let head_h: f32 = 22.;
            let total_h = head_h.max(if collapsed { head_h } else { lane_h });
            let k1 = key.clone();
            let k2 = key.clone();
            let k3 = key.clone();
            let header = h_flex()
                .absolute()
                .left_0()
                .top(px(y_top))
                .w(px(LEFT))
                .h(px(total_h))
                .px_2()
                .gap_1()
                .items_start()
                .pt_1()
                .bg(theme.secondary)
                .border_b_1()
                .border_r_1()
                .border_color(theme.border)
                .text_xs()
                .child(
                    div()
                        .id(SharedString::from(format!("tl-lane-{key}")))
                        .cursor_pointer()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!(
                            "{} {}  {}",
                            if collapsed { "▸" } else { "▾" },
                            key,
                            list.len()
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.collapsed.remove(&k1) {
                                this.collapsed.insert(k1.clone());
                            }
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("tl-up-{key}")))
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .hover(|d| d.text_color(theme.foreground))
                        .child("▲")
                        .on_click(cx.listener({
                            let names = names.clone();
                            move |this, _, _, cx| {
                                this.order = names.clone();
                                if let Some(i) = this.order.iter().position(|o| *o == k2)
                                    && i > 0
                                {
                                    this.order.swap(i, i - 1);
                                }
                                cx.notify();
                            }
                        })),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("tl-down-{key}")))
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .hover(|d| d.text_color(theme.foreground))
                        .child("▼")
                        .on_click(cx.listener({
                            let names = names.clone();
                            move |this, _, _, cx| {
                                this.order = names.clone();
                                if let Some(i) = this.order.iter().position(|o| *o == k3)
                                    && i + 1 < this.order.len()
                                {
                                    this.order.swap(i, i + 1);
                                }
                                cx.notify();
                            }
                        })),
                );
            let lane_key = key.clone();
            let mut lane = div()
                .id(SharedString::from(format!("tl-body-{key}")))
                .absolute()
                .left(px(LEFT))
                .right_0()
                .top(px(y_top))
                .h(px(total_h))
                .border_b_1()
                .border_color(theme.border.opacity(0.5))
                .overflow_hidden()
                // Double-click empty space: a new event here.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        if e.click_count == 2 {
                            let u = this.u_at(e.position.x);
                            this.new_at = Some((u, lane_key.clone()));
                            if let Some(n) = &this.name {
                                n.update(cx, |s, cx| {
                                    s.set_value("", window, cx);
                                    s.focus(window, cx);
                                });
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }),
                );
            if !collapsed {
                for p in placed.iter().filter(|p| p.row != usize::MAX) {
                    lane = lane.child(self.mark(p, current, &theme, cx));
                }
            }
            body = body.child(lane).child(header);
            y_top += total_h;
        }
        let content_h = y_top + self.vscroll;

        // The tray: events with no date yet.
        let tray = (!tl.loose.is_empty()).then(|| {
            let mut chips = h_flex().flex_wrap().gap_1().p_1();
            if self.tray_open {
                for l in &tl.loose {
                    let i = l.note;
                    chips = chips.child(
                        div()
                            .id(("tl-loose", i))
                            .px_2()
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .cursor_grab()
                            .hover(|d| d.bg(theme.secondary_hover))
                            .child(l.name.clone())
                            .tooltip({
                                let r = l.reason.clone();
                                move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(r.clone()).build(window, cx)
                                }
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    this.drag = Some(Drag {
                                        note: i,
                                        end: false,
                                        from: e.position,
                                        dx: 0.,
                                        from_tray: true,
                                    });
                                    cx.stop_propagation();
                                }),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.host.open_note(i, cx);
                            })),
                    );
                }
            }
            v_flex()
                .border_t_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .child(
                    div()
                        .id("tl-tray-head")
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "{} Not placed yet: {} (drag one onto the strip to date it)",
                            if self.tray_open { "▾" } else { "▸" },
                            tl.loose.len()
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tray_open = !this.tray_open;
                            cx.notify();
                        })),
                )
                .child(chips)
        });

        // Hover card.
        let card = self.hover.filter(|_| self.drag.is_none()).and_then(|(note, at)| {
            let m = tl.mark_of(note)?;
            let origin = self.view.get().origin;
            let mut lines = vec![m.start.text.clone()];
            if let Some(e) = &m.end {
                lines[0] = format!("{} – {}", m.start.text, e.text);
            }
            let how = match &m.start.how {
                How::Exact => None,
                How::Around => Some("roughly".to_string()),
                How::Age => Some("somewhere in the age".to_string()),
                How::Order => Some("order only: this age keeps no years".to_string()),
                How::Relative { .. } => Some("placed from another note".to_string()),
            };
            if let Some(h) = how {
                lines.push(h);
            }
            if let Some(k) = m.start.age {
                lines.push(tl.ages[k].name.clone());
            }
            if let Some(p) = &m.place {
                lines.push(format!("at {p}"));
            }
            for a in &m.accounts {
                lines.push(format!("{} tells it: {}", a.teller, a.start.text));
            }
            if !m.tags.is_empty() {
                lines.push(m.tags.join(", "));
            }
            Some(
                v_flex()
                    .absolute()
                    .left(at.x - origin.x + px(14.))
                    .top(at.y - origin.y + px(14.))
                    .max_w(px(320.))
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .shadow_md()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(m.name.clone()),
                    )
                    .children(
                        lines
                            .into_iter()
                            .map(|l| div().text_xs().text_color(theme.muted_foreground).child(l)),
                    ),
            )
        });
        let ghost_card = self
            .hover_ghost
            .filter(|_| self.drag.is_none())
            .and_then(|(note, k, at)| {
                let m = tl.mark_of(note)?;
                let a = m.accounts.get(k)?;
                let origin = self.view.get().origin;
                Some(
                    v_flex()
                        .absolute()
                        .left(at.x - origin.x + px(14.))
                        .top(at.y - origin.y + px(14.))
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.popover)
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .child(m.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .child(format!("As {} tells it: {}", a.teller, a.start.text)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("Elsewhere: {}", m.start.text)),
                        ),
                )
            });

        // A dragged tray chip follows the mouse.
        let tray_ghost = self.drag.as_ref().filter(|d| d.from_tray && d.dx != 0.).map(|d| {
            let origin = self.view.get().origin;
            let name = dragged_name.clone();
            div()
                .absolute()
                .left(d.from.x - origin.x + px(d.dx))
                .top(px(BAND_H + SCALE_H + 8.))
                .px_2()
                .rounded_full()
                .bg(theme.primary.opacity(0.8))
                .text_xs()
                .child(name)
        });

        let modes = h_flex().gap_1().children(Lanes::ALL.iter().map(|(m, label)| {
            let m = *m;
            Button::new(SharedString::from(format!("tl-mode-{label}")))
                .xsmall()
                .label(*label)
                .when(self.mode == m, |b| b.primary())
                .when(self.mode != m, |b| b.ghost())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.mode = m;
                    this.order.clear();
                    this.vscroll = 0.;
                    cx.notify();
                }))
        }));
        let new_box = self.new_at.as_ref().map(|(u, lane)| {
            let when = tl
                .u_to_year(*u)
                .map(|y| tl.world(self.snap(y, !cal.months.is_empty())))
                .or_else(|| tl.age_at(*u).map(|k| tl.ages[k].name.clone()))
                .unwrap_or_default();
            h_flex()
                .gap_2()
                .px_2()
                .py_1()
                .items_center()
                .bg(theme.secondary)
                .border_b_1()
                .border_color(theme.border)
                .text_sm()
                .child(format!(
                    "New event, {when}{}:",
                    if lane == OTHER {
                        String::new()
                    } else {
                        format!(", {lane}")
                    }
                ))
                .child(
                    div()
                        .w(px(260.))
                        .child(Input::new(self.name.as_ref().unwrap()).small()),
                )
                .child(
                    Button::new("tl-new-ok")
                        .small()
                        .primary()
                        .label("Create")
                        .on_click(cx.listener(|this, _, _, cx| this.create_event(cx))),
                )
                .child(
                    Button::new("tl-new-cancel")
                        .small()
                        .ghost()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.new_at = None;
                            cx.notify();
                        })),
                )
        });

        let toolbar = h_flex()
            .gap_2()
            .px_2()
            .py_1()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .child(div().text_xs().text_color(theme.muted_foreground).child("Lanes"))
            .child(modes)
            .child(
                Button::new("tl-fit")
                    .xsmall()
                    .ghost()
                    .label("Fit")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.fit();
                        this.vscroll = 0.;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(Input::new(self.query.as_ref().unwrap()).xsmall()),
            )
            .when(!self.filter.trim().is_empty(), |d| {
                d.child(
                    Button::new("tl-to-browser")
                        .xsmall()
                        .ghost()
                        .label("Show in browser")
                        .tooltip("Open what the strip shows in the content browser")
                        .on_click(cx.listener(|this, _, _, cx| {
                            let q = this.filter.clone();
                            this.host.clone().hand_query("ContentBrowser", q, cx);
                        })),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(if self.filter_error.is_some() {
                        theme.danger
                    } else {
                        theme.muted_foreground
                    })
                    .child(match &self.filter_error {
                        Some(e) => e.clone(),
                        None => format!("{} on the strip", shown.len()),
                    }),
            );

        let status = (!self.status.is_empty()).then(|| {
            div()
                .px_2()
                .py_0p5()
                .text_xs()
                .text_color(theme.muted_foreground)
                .border_t_1()
                .border_color(theme.border)
                .child(self.status.clone())
        });

        let max_scroll = (content_h - 100.).max(0.);
        if self.vscroll > max_scroll {
            self.vscroll = max_scroll;
        }

        v_flex()
            .id("timeline")
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if (k.modifiers.control || k.modifiers.platform) && k.key == "z" {
                    this.undo(cx);
                    cx.stop_propagation();
                } else if k.key == "escape" {
                    this.new_at = None;
                    this.drag = None;
                    cx.notify();
                }
            }))
            .child(toolbar)
            .children(new_box)
            .child(
                div()
                    .id("tl-strip")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(measure)
                    .child(
                        v_flex()
                            .size_full()
                            .child(
                                div()
                                    .relative()
                                    .child(bands)
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .w(px(LEFT))
                                            .h(px(BAND_H + SCALE_H))
                                            .bg(theme.background)
                                            .border_r_1()
                                            .border_b_1()
                                            .border_color(theme.border)
                                            .p_1()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Wheel zooms, drag pans"),
                                    )
                                    .child(scale),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_hidden()
                                    .child(wash)
                                    .child(body),
                            ),
                    )
                    .children(card)
                    .children(ghost_card)
                    .children(tray_ghost)
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                        match e.delta {
                            ScrollDelta::Lines(d) if e.modifiers.shift => this.pan_px(d.y * 60., 0., cx),
                            ScrollDelta::Lines(d) => {
                                if d.y.abs() > 0. {
                                    this.zoom_at(1.2f64.powf(d.y as f64), e.position.x, cx)
                                } else {
                                    this.pan_px(d.x * 60., 0., cx)
                                }
                            }
                            ScrollDelta::Pixels(d) if e.modifiers.control => {
                                this.zoom_at(1.01f64.powf(f32::from(d.y) as f64), e.position.x, cx)
                            }
                            ScrollDelta::Pixels(d) => this.pan_px(f32::from(d.x), f32::from(d.y), cx),
                        }
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            if this.drag.is_none() {
                                this.pan = Some(e.position);
                                this.panned = 0.;
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                            this.pan = Some(e.position);
                            this.panned = 0.;
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        if let Some(d) = this.drag.as_mut() {
                            if e.pressed_button == Some(MouseButton::Left) {
                                d.dx = f32::from(e.position.x - d.from.x);
                                cx.notify();
                            } else {
                                this.drag = None;
                                cx.notify();
                            }
                            return;
                        }
                        if let Some(last) = this.pan {
                            if e.pressed_button.is_none() {
                                this.pan = None;
                                return;
                            }
                            let d = e.position - last;
                            this.panned += f32::from(d.x).abs() + f32::from(d.y).abs();
                            this.pan = Some(e.position);
                            this.pan_px(f32::from(d.x), f32::from(d.y), cx);
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseUpEvent, _, cx| {
                            this.pan = None;
                            if let Some(d) = this.drag.take() {
                                if d.dx.abs() > 3. {
                                    let u = if d.from_tray {
                                        this.u_at(e.position.x)
                                    } else {
                                        let Some((_, tl)) = &this.built else { return };
                                        let Some(m) = tl.mark_of(d.note) else { return };
                                        let base = if d.end {
                                            m.end.as_ref().map(|x| x.u1).unwrap_or(m.u1)
                                        } else {
                                            m.start.u0
                                        };
                                        base + d.dx as f64 / this.ppu
                                    };
                                    this.set_date(d.note, d.end, u, cx);
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Right,
                        cx.listener(|this, _, _, _| {
                            this.pan = None;
                        }),
                    ),
            )
            .children(tray)
            .children(status)
            .into_any_element()
    }
}

/// The year at `u` inside one stretch of the axis.
fn timeline_u_to_year(s: &timeline::Seg, u: f64) -> f64 {
    s.y0 + (u - s.u0)
}

impl TimelineView {
    /// One mark: a dot, a bar or a soft bar, its name, and any other tellers' dates as ghosts.
    fn mark(
        &self,
        p: &Placed,
        current: Option<usize>,
        theme: &gpui_kit::component::Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = p.m;
        let i = m.note;
        let colour = self.host.trait_colour(&m.trait_);
        let top = LANE_PAD + p.row as f32 * ROW_H;
        let selected = current == Some(i);
        let point = p.x1 - p.x0 < 6.;
        let soft = m.start.soft() || m.end.as_ref().is_some_and(|e| e.soft());
        let draggable = matches!(m.start.how, How::Exact | How::Around) && m.start.years.is_some();
        let bar_h = match m.kind {
            Kind::Life => 3.,
            Kind::Span => 4.,
            Kind::Event => 6.,
        };
        let name = if p.inside > 0 {
            format!("{}  +{}", m.name, p.inside)
        } else if m.parent.is_some() {
            format!("↳ {}", m.name)
        } else {
            m.name.clone()
        };
        let accent = theme.primary;
        let mut el = div()
            .id(("tl-mark", i))
            .absolute()
            .top(px(top))
            .h(px(ROW_H - 4.))
            .left(px(if point { p.x0 - 6. } else { p.x0 }))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer();
        let shape = if point {
            div()
                .size(px(10.))
                .flex_shrink_0()
                .rounded_full()
                .when(m.start.how == How::Order, |d| d.border_2().border_color(colour))
                .when(m.start.how != How::Order, |d| d.bg(colour))
                .when(selected, |d| d.border_2().border_color(accent))
                .into_any_element()
        } else {
            let w = p.x1 - p.x0;
            let fill = match m.kind {
                Kind::Span => colour.opacity(0.35),
                _ => colour,
            };
            let bg: Background = if soft {
                linear_gradient(
                    90.,
                    linear_color_stop(fill.opacity(0.05), 0.),
                    linear_color_stop(fill.opacity(0.55), 0.5),
                )
            } else {
                fill.into()
            };
            div()
                .relative()
                .w(px(w))
                .h(px(bar_h))
                .flex_shrink_0()
                .rounded(px(bar_h / 2.))
                .bg(bg)
                .when(soft, |d| {
                    d.child(
                        // Fade out on the right too.
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w_1_2()
                            .rounded(px(bar_h / 2.))
                            .bg(linear_gradient(
                                90.,
                                linear_color_stop(fill.opacity(0.55), 0.),
                                linear_color_stop(fill.opacity(0.05), 1.),
                            )),
                    )
                })
                .when(selected, |d| d.border_1().border_color(accent))
                // The right end, to change when it ended.
                .when(m.end.is_some() && draggable, |d| {
                    d.child(
                        div()
                            .id(("tl-end", i))
                            .absolute()
                            .right_0()
                            .top_0()
                            .h_full()
                            .w(px(6.))
                            .cursor_ew_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                    this.drag = Some(Drag {
                                        note: i,
                                        end: true,
                                        from: e.position,
                                        dx: 0.,
                                        from_tray: false,
                                    });
                                    cx.stop_propagation();
                                }),
                            ),
                    )
                })
                .into_any_element()
        };
        let text = div()
            .text_xs()
            .whitespace_nowrap()
            .text_color(if selected {
                theme.foreground
            } else {
                theme.foreground.opacity(0.85)
            })
            .when(m.kind == Kind::Life, |d| d.italic())
            .child(name);
        if point {
            el = el.child(shape).child(text);
        } else {
            let text = text.ml(px((-p.x0).max(0.)));
            // Bars carry their name just above the bar.
            el = el
                .flex_col()
                .items_start()
                .gap_0()
                .justify_center()
                .child(text)
                .child(shape);
        }
        let el = el
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if this.drag.is_none() {
                    this.hover = Some((i, e.position));
                    this.hover_ghost = None;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                if !*h && this.hover.is_some_and(|(n, _)| n == i) {
                    this.hover = None;
                    cx.notify();
                }
            }))
            .when(draggable, |d| {
                d.cursor_grab().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus_handle, cx);
                        this.drag = Some(Drag {
                            note: i,
                            end: false,
                            from: e.position,
                            dx: 0.,
                            from_tray: false,
                        });
                        cx.stop_propagation();
                    }),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.drag.is_some() {
                    return;
                }
                this.host.open_note(i, cx);
            }));

        // Ghosts: other tellers' dates, in the same row.
        let ghosts: Vec<AnyElement> = m
            .accounts
            .iter()
            .enumerate()
            .map(|(k, a)| {
                let gx = self.x_of(a.start.u0);
                let gw = (self.x_of(a.end.as_ref().map(|e| e.u1).unwrap_or(a.start.u1)) - gx).max(10.);
                div()
                    .id(SharedString::from(format!("tl-ghost-{i}-{k}")))
                    .absolute()
                    .top(px(top + 3.))
                    .left(px(gx - if gw <= 10. { 5. } else { 0. }))
                    .h(px(10.))
                    .w(px(gw))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(colour.opacity(0.7))
                    .bg(colour.opacity(0.12))
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                        this.hover_ghost = Some((i, k, e.position));
                        this.hover = None;
                        cx.notify();
                    }))
                    .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                        if !*h {
                            this.hover_ghost = None;
                            cx.notify();
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        if ghosts.is_empty() {
            el.into_any_element()
        } else {
            div().children(ghosts).child(el).into_any_element()
        }
    }
}
