//! What the Timeline panel shows, without the drawing: which lane each mark is in, the row it takes
//! there, the scale's ticks, and what dragging a mark or adding an event writes.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_calendar_model::timeline::{self, How, Kind, Mark, Seg, Timeline};
use lorewright_calendar_model::{Calendar, World};
use lorewright_core::ops::Ops;
use lorewright_core::{Note, Schema, Vault, query};

/// A row's height in a lane, and the room over the first and under the last.
pub const ROW_H: f32 = 22.;
pub const LANE_PAD: f32 = 6.;
/// The least a lane takes: its name's line.
pub const LANE_MIN: f32 = 22.;
/// A stretch narrower than this is drawn as a dot.
pub const DOT: f32 = 6.;
/// A parent event opens out to show what happened inside it once its bar is this wide.
const OPEN_AT: f32 = 140.;
/// The closest look at the strip, in pixels to a unit of the axis (a year, where there are years).
pub const CLOSEST: f64 = 400.;
/// The most ticks on the scale at once.
const MOST_TICKS: usize = 400;
/// Festivals show once a year is this many pixels wide.
const FESTIVALS_FROM: f64 = 60.;

/// The lane of what belongs in none.
pub const OTHER: &str = "Other";

/// What the lanes are made by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lanes {
    Tag,
    Kind,
    Place,
    Group,
    One,
}

impl Lanes {
    pub const ALL: [(Lanes, &'static str); 5] = [
        (Lanes::Tag, "Tag"),
        (Lanes::Kind, "Kind"),
        (Lanes::Place, "Place"),
        (Lanes::Group, "Group"),
        (Lanes::One, "One lane"),
    ];

    /// The lanes a mark is in: one for each of its tags, and otherwise one.
    fn of(self, m: &Mark) -> Vec<String> {
        let or_other = |name: &Option<String>| vec![name.clone().unwrap_or_else(|| OTHER.into())];
        match self {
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
            Lanes::Place => or_other(&m.place),
            Lanes::Group => or_other(&m.group),
            Lanes::One => vec!["Everything".into()],
        }
    }

    /// The marks in their lanes: those moved by hand in `order`, then the fullest first.
    pub fn sort<'a>(
        self,
        marks: impl IntoIterator<Item = &'a Mark>,
        order: &[String],
    ) -> Vec<(String, Vec<&'a Mark>)> {
        let mut lanes: BTreeMap<String, Vec<&Mark>> = BTreeMap::new();
        for m in marks {
            for name in self.of(m) {
                lanes.entry(name).or_default().push(m);
            }
        }
        let mut lanes: Vec<_> = lanes.into_iter().collect();
        lanes.sort_by_cached_key(|(name, marks)| {
            (
                order.iter().position(|o| o == name).unwrap_or(usize::MAX),
                name == OTHER,
                std::cmp::Reverse(marks.len()),
                name.to_lowercase(),
            )
        });
        lanes
    }
}

/// The notes on the strip that match a query; None for all of them, when it is empty.
pub fn matching(
    text: &str,
    tl: &Timeline,
    notes: &[Note],
    schema: Option<&Schema>,
) -> Result<Option<BTreeSet<usize>>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let q = query::parse(text)?;
    let on = tl.marks.iter().map(|m| m.note);
    Ok(Some(
        on.filter(|&i| query::matches(&q, &notes[i], schema)).collect(),
    ))
}

/// About how wide a label is, in pixels.
pub fn label_width(text: &str) -> f32 {
    text.chars().count() as f32 * 6.4 + 10.
}

/// A mark in its lane.
pub struct Placed<'a> {
    pub mark: &'a Mark,
    /// Where it starts and ends, in pixels.
    pub x0: f32,
    pub x1: f32,
    /// Its row from the top of the lane.
    pub row: usize,
    /// How many events are folded away in it, for its bar being too narrow to open.
    pub inside: usize,
}

impl Placed<'_> {
    pub fn dot(&self) -> bool {
        self.x1 - self.x0 < DOT
    }

    /// Its name as drawn: with how many events it holds, or that it is inside another.
    pub fn name(&self) -> String {
        if self.inside > 0 {
            format!("{}  +{}", self.mark.name, self.inside)
        } else if self.mark.parent.is_some() {
            format!("↳ {}", self.mark.name)
        } else {
            self.mark.name.clone()
        }
    }
}

/// Give a lane's marks rows, so that no name lies on another: from the left, and an event before the
/// ones inside it. Also says how many rows that took.
///
/// `shown` is every note on the strip, `x` where a mark starts and ends in pixels. With `within`, a
/// mark that lies outside the first that many pixels is left out.
pub fn pack<'a>(
    lane: &[&'a Mark],
    shown: &BTreeSet<usize>,
    x: impl Fn(&Mark) -> (f32, f32),
    within: Option<f32>,
) -> (Vec<Placed<'a>>, usize) {
    let widths: BTreeMap<usize, f32> = lane
        .iter()
        .map(|m| {
            let (x0, x1) = x(m);
            (m.note, x1 - x0)
        })
        .collect();
    let mut hidden_in: BTreeMap<usize, usize> = BTreeMap::new();
    let mut placed: Vec<Placed> = Vec::new();
    for &mark in lane {
        if let Some(p) = mark.parent.filter(|p| shown.contains(p))
            && widths.get(&p).is_some_and(|w| *w < OPEN_AT)
        {
            *hidden_in.entry(p).or_default() += 1;
            continue;
        }
        let (x0, x1) = x(mark);
        placed.push(Placed {
            mark,
            x0,
            x1,
            row: 0,
            inside: 0,
        });
    }
    // From its left edge to the end of its name or its bar.
    let reach = |p: &Placed| {
        let count = if p.inside > 0 { 24. } else { 0. };
        let name = label_width(&p.mark.name) + count;
        if p.dot() {
            (p.x0 - 6., p.x0 + 8. + name)
        } else {
            (p.x0, p.x1.max(p.x0 + name))
        }
    };
    if let Some(width) = within {
        placed.retain(|p| reach(p).1 >= -20. && p.x0 <= width + 20.);
    }
    placed.sort_by(|a, b| {
        a.x0.total_cmp(&b.x0)
            .then(a.mark.parent.is_some().cmp(&b.mark.parent.is_some()))
    });
    let mut rows: Vec<f32> = Vec::new();
    for p in &mut placed {
        p.inside = hidden_in.get(&p.mark.note).copied().unwrap_or(0);
        let (start, end) = reach(p);
        p.row = rows.iter().position(|&r| r + 6. < start).unwrap_or_else(|| {
            rows.push(f32::MIN);
            rows.len() - 1
        });
        rows[p.row] = end;
    }
    (placed, rows.len())
}

/// Whether dragging a mark can change its date: not a rough, relative or ordered one, which only the
/// note can say.
pub fn draggable(m: &Mark) -> bool {
    matches!(m.start.how, How::Exact | How::Around) && m.start.years.is_some()
}

/// Whether a mark's dates are rough, so that it is drawn soft.
pub fn soft(m: &Mark) -> bool {
    m.start.soft() || m.end.as_ref().is_some_and(|e| e.soft())
}

/// Where dragging a mark, or its end, starts from on the axis.
pub fn held_at(m: &Mark, end: bool) -> f64 {
    if end {
        m.end.as_ref().map_or(m.u1, |e| e.u1)
    } else {
        m.start.u0
    }
}

/// What is known of a mark besides its name, a line each.
pub fn about(tl: &Timeline, m: &Mark) -> Vec<String> {
    let mut lines = vec![match &m.end {
        Some(e) => format!("{} – {}", m.start.text, e.text),
        None => m.start.text.clone(),
    }];
    let how = match &m.start.how {
        How::Exact => None,
        How::Around => Some("roughly"),
        How::Age => Some("somewhere in the age"),
        How::Order => Some("order only: this age keeps no years"),
        How::Relative { .. } => Some("placed from another note"),
    };
    lines.extend(how.map(str::to_string));
    lines.extend(m.start.age.map(|k| tl.ages[k].name.clone()));
    lines.extend(m.place.as_ref().map(|p| format!("at {p}")));
    for a in &m.accounts {
        lines.push(format!("{} tells it: {}", a.teller, a.start.text));
    }
    if !m.tags.is_empty() {
        lines.push(m.tags.join(", "));
    }
    lines
}

/// A tidy number of years between ticks, at this many pixels to a year.
pub fn step(scale: f64) -> f64 {
    let raw = 90. / scale;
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

/// The year at `u` inside one stretch of the axis.
fn year_in(s: &Seg, u: f64) -> f64 {
    s.y0 + (u - s.u0)
}

/// The scale's ticks from `lo` to `hi` on the axis, where there are years: where each goes, and its
/// date.
pub fn ticks(tl: &Timeline, scale: f64, lo: f64, hi: f64) -> Vec<(f64, String)> {
    let step = step(scale);
    let mut out = Vec::new();
    for s in &tl.axis {
        let (from, to) = (year_in(s, lo.max(s.u0)), year_in(s, hi.min(s.u1)));
        let mut y = (from / step).ceil() * step;
        while y <= to && out.len() < MOST_TICKS {
            out.push((s.u0 + (y - s.y0), tl.world(y)));
            y += step;
        }
    }
    out
}

/// Every festival's days from `lo` to `hi` on the axis, once single years are wide enough to see.
pub fn festivals(cal: &Calendar, tl: &Timeline, scale: f64, lo: f64, hi: f64) -> Vec<f64> {
    if scale <= FESTIVALS_FROM {
        return Vec::new();
    }
    let days = cal.year_days() as f64;
    let mut out = Vec::new();
    for f in &cal.festivals {
        let Some(month) = cal.month_named(&f.month) else {
            continue;
        };
        let before: u32 = cal.months[..month].iter().map(|m| m.days).sum();
        let part = (before + f.day.saturating_sub(1)) as f64 / days;
        for s in &tl.axis {
            let mut y = year_in(s, lo.max(s.u0)).floor();
            let last = year_in(s, hi.min(s.u1)).ceil();
            while y <= last {
                out.push(s.u0 + (y + part - s.y0));
                y += 1.;
            }
        }
    }
    out
}

/// A year as near as the zoom can show it: whole years at least, or as it is once days can be told
/// apart.
fn snap(cal: &Calendar, y: f64, scale: f64) -> f64 {
    let s = step(scale) / 10.;
    if s < 1. && !cal.months.is_empty() {
        return y;
    }
    let unit = if s < 1. { 1. } else { 10f64.powf(s.log10().floor()) };
    (y / unit).round() * unit
}

/// The date at `u`, in the world's own words; None in an age without years.
pub fn date_at(cal: &Calendar, tl: &Timeline, u: f64, scale: f64) -> Option<String> {
    Some(tl.world(snap(cal, tl.u_to_year(u)?, scale)))
}

/// [`date_at`], or the age where there are no years.
pub fn when(cal: &Calendar, tl: &Timeline, u: f64, scale: f64) -> String {
    date_at(cal, tl, u, scale)
        .or_else(|| tl.age_at(u).map(|k| tl.ages[k].name.clone()))
        .unwrap_or_default()
}

/// A new date for a note: the field it goes in, and what is written there.
pub struct Redate {
    /// The note, by path.
    pub note: String,
    pub name: String,
    field: String,
    value: String,
    end: bool,
}

impl Redate {
    /// Put a note's date, or its `end`, at `u`.
    pub fn at(
        cal: &Calendar,
        tl: &Timeline,
        notes: &[Note],
        note: usize,
        end: bool,
        u: f64,
        scale: f64,
    ) -> Result<Redate, String> {
        let Some(date) = date_at(cal, tl, u, scale) else {
            let age = tl.age_at(u).map(|k| tl.ages[k].name.as_str()).unwrap_or_default();
            return Err(format!(
                "{age} keeps no years: set this one by its age or order instead."
            ));
        };
        let (field, value) = timeline::write_target(tl, notes, cal, note, end, &date)?;
        Ok(Redate {
            note: notes[note].rel.clone(),
            name: notes[note].stem.clone(),
            field,
            value,
            end,
        })
    }

    pub fn write(&self, ops: &mut Ops) -> Result<(), String> {
        match self.value.parse() {
            Ok(year) => ops.set_number(&self.note, &self.field, year),
            Err(_) => ops.set(&self.note, &self.field, std::slice::from_ref(&self.value)),
        }
    }

    /// The change's name, for undo.
    pub fn label(&self) -> String {
        format!("date {}", self.name)
    }

    /// What to say once it is done.
    pub fn done(&self) -> String {
        let verb = if self.end { "ends" } else { "now" };
        format!("{}: {verb} {} (Ctrl Z takes it back)", self.name, self.value)
    }
}

/// An event to be made from an empty place on the strip.
pub struct NewEvent {
    pub name: String,
    pub date: String,
    folder: String,
    fields: Vec<(String, Vec<String>)>,
}

impl NewEvent {
    /// An event called `name` at `u`: dated, or in its age where there are no years, belonging to the
    /// lane it was put in, and filed beside the event nearest in time.
    pub fn at(
        world: (&Calendar, &Timeline),
        (vault, schema): (&Vault, Option<&Schema>),
        name: &str,
        (by, lane): (Lanes, &str),
        u: f64,
        scale: f64,
    ) -> Result<NewEvent, String> {
        let (cal, tl) = world;
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the new event a name.".into());
        }
        let age = || {
            let i = tl.ages[tl.age_at(u)?].note?;
            Some(format!("[[{}]]", vault.notes[i].stem))
        };
        let date = date_at(cal, tl, u, scale).or_else(age).unwrap_or_default();
        let nearest = tl
            .marks
            .iter()
            .filter(|m| m.kind == Kind::Event)
            .min_by(|a, b| (a.u0 - u).abs().total_cmp(&(b.u0 - u).abs()));
        let folder = nearest
            .and_then(|m| vault.notes[m.note].rel.rsplit_once('/'))
            .map(|(folder, _)| folder.to_string())
            .unwrap_or_default();

        let event = ["event".to_string()];
        let mut fields: Vec<(String, Vec<String>)> = Vec::new();
        if !date.is_empty() && date.parse::<f64>().is_err() {
            let field = if date.starts_with("[[") { "era" } else { "date" };
            fields.push((field.into(), vec![date.clone()]));
        }
        if lane != OTHER {
            let link = vec![format!("[[{lane}]]")];
            match by {
                Lanes::Tag => fields.push(("timelines".into(), vec![lane.into()])),
                // The field the types mark as where an event was.
                Lanes::Place => {
                    let field = schema.and_then(|s| s.place_field(&event));
                    fields.extend(field.map(|f| (f.to_string(), link)));
                }
                Lanes::Group if schema.is_none_or(|s| s.field(&event, "participants").is_some()) => {
                    fields.push(("participants".into(), link));
                }
                _ => {}
            }
        }
        Ok(NewEvent {
            name: name.into(),
            date,
            folder,
            fields,
        })
    }

    pub fn write(&self, ops: &mut Ops) -> Result<(), String> {
        ops.create(&["event".to_string()], &self.name, &self.folder, &self.fields)?;
        match self.date.parse() {
            Ok(year) => ops.set_number(&self.name, "date", year),
            Err(_) => Ok(()),
        }
    }

    pub fn label(&self) -> String {
        format!("new event {}", self.name)
    }

    pub fn done(&self) -> String {
        format!("Made {} ({}).", self.name, self.date)
    }
}

/// Read the vault's calendar and lay its notes out; with what is wrong with the calendar file, when
/// that has to be done without it.
pub fn read(vault: &Vault) -> (World, Option<String>) {
    let (cal, wrong) = match Calendar::load(&vault.root) {
        Ok(cal) => (cal, None),
        Err(e) => (Calendar::default(), Some(e)),
    };
    (World::new(cal, &vault.notes), wrong)
}
