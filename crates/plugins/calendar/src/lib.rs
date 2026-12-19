//! The calendar plugin: the vault's own calendar, read from the timeline's calendar file
//! (`.lorewright/calendar.toml`: months, weekdays, festivals, moons, ages). [`days`] does the day
//! maths; the CLI gets `lorewright calendar` (a day, a month, a year, adding and counting days),
//! and the app the Calendar panel ([`view`], behind the `ui` feature).
//!
//! Nothing here names a world: every month, weekday, festival and moon comes from the vault.

#[cfg(feature = "plugin")]
mod cli;
pub mod days;
#[cfg(feature = "ui")]
pub mod view;

use lorewright_core::note::Note;
use lorewright_timeline::{Calendar, How, Mark, Timeline};

#[cfg(feature = "plugin")]
pub use cli::{CALENDAR, CalendarPlugin};
pub use days::{Day, Days, Phase, Unit};

/// A vault's calendar with its timeline, ready to read dates and do day maths.
pub struct World {
    pub cal: Calendar,
    pub tl: Timeline,
}

impl World {
    pub fn load(vault: &lorewright_core::Vault) -> Result<World, String> {
        Ok(World::new(Calendar::load(&vault.root)?, &vault.notes))
    }

    /// From a calendar and the notes alone (the browser has no vault on disk).
    pub fn new(cal: Calendar, notes: &[Note]) -> World {
        let tl = Timeline::build(notes, &cal);
        World { cal, tl }
    }

    /// The day maths, with each moon's full day read from its `full` date.
    pub fn days(&self, notes: &[Note]) -> Result<Days<'_>, String> {
        // A first pass with no moons pinned, to read the moons' own dates.
        let plain = Days::new(&self.cal, vec![])?;
        let full = self
            .cal
            .moons
            .iter()
            .map(|m| {
                (!m.full.trim().is_empty())
                    .then(|| self.year_of(notes, &m.full).ok())
                    .flatten()
                    .map(|y| plain.from_years(y))
            })
            .collect();
        Days::new(&self.cal, full)
    }

    /// A date as a year with a fraction (the timeline's form); it must name a day or a year.
    pub fn year_of(&self, notes: &[Note], text: &str) -> Result<f64, String> {
        let p = self.tl.read(notes, &self.cal, text)?;
        match (&p.how, p.years) {
            (How::Exact, Some((y, _))) => Ok(y),
            (_, Some((y0, y1))) if (y1 - y0).abs() < 1e-9 => Ok(y0),
            _ => Err(format!("'{text}' isn't one day or year")),
        }
    }

    /// A date as a day. A year alone is its first day; `<year> <month>` is that month's first day.
    pub fn day_of(&self, notes: &[Note], days: &Days, text: &str) -> Result<Day, String> {
        let t = text.trim();
        if let Some((rest, last)) = t.rsplit_once(' ')
            && let Some(m) = self.cal.month_named(last)
            && self.year_of(notes, t).is_err()
        {
            let y = self.year_of(notes, rest)?;
            let d = days.from_years(y.floor());
            return Ok(Day {
                year: d.year,
                month: m,
                day: 1,
            });
        }
        Ok(days.from_years(self.year_of(notes, t)?))
    }

    /// Notes dated to a day, by that day: what happened when.
    pub fn on_days(&self, days: &Days) -> Vec<(Day, &Mark)> {
        let mut out: Vec<(Day, &Mark)> = self
            .tl
            .marks
            .iter()
            .filter(|m| m.start.how == How::Exact)
            .filter_map(|m| {
                let (y, _) = m.start.years?;
                // Only dates written to the day: a bare year is the year, not its first day.
                (y.fract().abs() > 1e-9 || m.start.text.split_whitespace().count() > 2)
                    .then(|| (days.from_years(y), m))
            })
            .collect();
        out.sort_by_key(|(d, m)| (*d, m.name.clone()));
        out
    }
}

impl World {
    /// Where a calendar view opens: the present day, else the first day anything happened, else
    /// the first dated age's first year.
    pub fn start(&self, days: &Days) -> (i64, usize) {
        if let Some(y) = self.today(days) {
            return (y.year, y.month);
        }
        if let Some((d, _)) = self.on_days(days).first() {
            return (d.year, d.month);
        }
        let y = self.tl.ages.iter().find_map(|a| a.start).unwrap_or(0.);
        (y as i64, 0)
    }

    /// The present day, when the calendar (or a campaign) sets one.
    pub fn today(&self, days: &Days) -> Option<Day> {
        self.tl
            .present
            .iter()
            .find_map(|p| p.pos.years.map(|y| days.from_years(y.0)))
    }

    /// A year as the world writes it (`2A 310`).
    pub fn year_text(&self, year: i64) -> String {
        lorewright_timeline::world(&self.tl.ages, &[], year as f64)
    }

    /// One month for a calendar page: its name, the weekday it starts on, and each day's
    /// festivals, moon phases (glyph and words) and dated notes (indices).
    pub fn month_json(&self, days: &Days, year: i64, month: usize) -> serde_json::Value {
        let month = month.min(self.cal.months.len().saturating_sub(1));
        let Some(mo) = self.cal.months.get(month) else {
            return serde_json::json!(null);
        };
        let first = Day { year, month, day: 1 };
        let lead = days
            .weekday(first)
            .and_then(|wd| self.cal.weekdays.iter().position(|x| x == wd))
            .unwrap_or(0);
        let on = self.on_days(days);
        let today = self.today(days);
        let list: Vec<serde_json::Value> = (1..=mo.days)
            .map(|day| {
                let d = Day { year, month, day };
                serde_json::json!({
                    "day": day,
                    "weekday": days.weekday(d),
                    "festivals": days.festivals(d).iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
                    "moons": days.moons(d).into_iter().map(|(m, p)| serde_json::json!({
                        "moon": m.name, "phase": p.name, "glyph": days::phase_glyph(p.at)
                    })).collect::<Vec<_>>(),
                    "notes": on.iter().filter(|(x, _)| *x == d).map(|(_, m)| m.note).collect::<Vec<_>>(),
                    "today": today == Some(d),
                })
            })
            .collect();
        serde_json::json!({
            "year": year, "month": month, "name": mo.name, "year_text": self.year_text(year),
            "weekdays": self.cal.weekdays, "lead": lead, "days": list,
        })
    }

    /// What happened in `year` that isn't dated to a day (those sit on the month's squares):
    /// births and deaths, events, and the starts and ends of longer spans. Each is (note, name,
    /// what: "born", "died", "begins", "ends" or "" for an event), in order of the year.
    pub fn in_year(&self, year: i64) -> Vec<(usize, String, &'static str)> {
        let y = year as f64;
        let within = |p: &lorewright_timeline::Pos| p.years.is_some_and(|(a, _)| a.floor() == y);
        let to_the_day = |p: &lorewright_timeline::Pos| {
            p.how == How::Exact
                && p.years
                    .is_some_and(|(a, _)| a.fract().abs() > 1e-9 || p.text.split_whitespace().count() > 2)
        };
        let mut out = Vec::new();
        for m in &self.tl.marks {
            let life = m.kind == lorewright_timeline::Kind::Life;
            if within(&m.start) && !to_the_day(&m.start) {
                let what = match (life, m.end.is_some()) {
                    (true, _) => "born",
                    (false, true) => "begins",
                    (false, false) => "",
                };
                out.push((m.start.u0, m.note, m.name.clone(), what));
            }
            if let Some(e) = &m.end
                && within(e)
                && !to_the_day(e)
            {
                out.push((e.u0, m.note, m.name.clone(), if life { "died" } else { "ends" }));
            }
        }
        out.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.2.cmp(&b.2))
        });
        out.into_iter()
            .map(|(_, n, name, what)| (n, name, what))
            .collect()
    }

    /// One year: each month's length, festivals and how many notes are dated to its days.
    pub fn year_json(&self, days: &Days, year: i64) -> serde_json::Value {
        let on = self.on_days(days);
        let today = self.today(days);
        let months: Vec<serde_json::Value> = self
            .cal
            .months
            .iter()
            .enumerate()
            .map(|(k, mo)| {
                serde_json::json!({
                    "name": mo.name,
                    "days": mo.days,
                    "festivals": self.cal.festivals.iter()
                        .filter(|f| f.month.eq_ignore_ascii_case(&mo.name))
                        .map(|f| serde_json::json!({"day": f.day, "name": f.name}))
                        .collect::<Vec<_>>(),
                    "dated": on.iter().filter(|(x, _)| x.year == year && x.month == k).count(),
                    "today": today.is_some_and(|t| t.year == year && t.month == k),
                })
            })
            .collect();
        serde_json::json!({ "year": year, "year_text": self.year_text(year), "year_days": days.year_len(), "months": months })
    }
}
