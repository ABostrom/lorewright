//! The calendar plugin: the vault's own calendar, read from the timeline's calendar file
//! (`.lorewright/calendar.toml`: months, weekdays, festivals, moons, ages). [`days`] does the day
//! maths; the CLI gets `lorewright calendar` (a day, a month, a year, adding and counting days),
//! and the app the Calendar panel ([`view`], behind the `ui` feature).
//!
//! Nothing here names a world: every month, weekday, festival and moon comes from the vault.

pub mod days;
#[cfg(feature = "ui")]
pub mod view;

use lorewright_core::Vault;
use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};
use lorewright_timeline::{Calendar, How, Mark, Timeline};

pub use days::{Day, Days, Phase, Unit};

pub struct CalendarPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static CALENDAR: CalendarPlugin = CalendarPlugin;

impl Plugin for CalendarPlugin {
    fn info(&self) -> Info {
        Info {
            id: "calendar",
            name: "Calendar",
            about: "The world's own calendar: weekdays, festivals and moons on any day, date maths, and a month view",
            kind: Kind::View,
            on_by_default: true,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "calendar",
            about: "calendar [day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> <date>]: the world's calendar and date maths",
            run,
        }]
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for CalendarPlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "CalendarView",
            label: "Calendar",
            tooltip: "The world's calendar: a month at a time, with festivals, moons and what happened each day",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}

/// A vault's calendar with its timeline, ready to read dates and do day maths.
pub struct World {
    pub cal: Calendar,
    pub tl: Timeline,
}

impl World {
    pub fn load(vault: &Vault) -> Result<World, String> {
        let cal = Calendar::load(&vault.root)?;
        let tl = Timeline::build(&vault.notes, &cal);
        Ok(World { cal, tl })
    }

    /// The day maths, with each moon's full day read from its `full` date.
    pub fn days(&self, vault: &Vault) -> Result<Days<'_>, String> {
        // A first pass with no moons pinned, to read the moons' own dates.
        let plain = Days::new(&self.cal, vec![])?;
        let full = self
            .cal
            .moons
            .iter()
            .map(|m| {
                (!m.full.trim().is_empty())
                    .then(|| self.year_of(vault, &m.full).ok())
                    .flatten()
                    .map(|y| plain.from_years(y))
            })
            .collect();
        Days::new(&self.cal, full)
    }

    /// A date as a year with a fraction (the timeline's form); it must name a day or a year.
    pub fn year_of(&self, vault: &Vault, text: &str) -> Result<f64, String> {
        let p = self.tl.read(&vault.notes, &self.cal, text)?;
        match (&p.how, p.years) {
            (How::Exact, Some((y, _))) => Ok(y),
            (_, Some((y0, y1))) if (y1 - y0).abs() < 1e-9 => Ok(y0),
            _ => Err(format!("'{text}' isn't one day or year")),
        }
    }

    /// A date as a day. A year alone is its first day; `<year> <month>` is that month's first day.
    pub fn day_of(&self, vault: &Vault, days: &Days, text: &str) -> Result<Day, String> {
        let t = text.trim();
        if let Some((rest, last)) = t.rsplit_once(' ')
            && let Some(m) = self.cal.month_named(last)
            && self.year_of(vault, t).is_err()
        {
            let y = self.year_of(vault, rest)?;
            let d = days.from_years(y.floor());
            return Ok(Day {
                year: d.year,
                month: m,
                day: 1,
            });
        }
        Ok(days.from_years(self.year_of(vault, t)?))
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

fn run(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = World::load(cx.vault)?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words.is_empty() {
        return Ok(summary(&w.cal, cx.json));
    }
    let days = w.days(cx.vault)?;
    let v = cx.vault;
    let text = |d: Day| days.text(&w.tl.ages, d);
    match words[0] {
        "day" => {
            let d = w.day_of(v, &days, &words[1..].join(" "))?;
            let fest: Vec<&str> = days.festivals(d).iter().map(|f| f.name.as_str()).collect();
            let moons: Vec<(String, &str)> = days
                .moons(d)
                .into_iter()
                .map(|(m, p)| (m.name.clone(), p.name))
                .collect();
            let events: Vec<String> = w
                .on_days(&days)
                .into_iter()
                .filter(|(x, _)| *x == d)
                .map(|(_, m)| m.name.clone())
                .collect();
            if cx.json {
                return Ok(serde_json::json!({
                    "date": text(d), "weekday": days.weekday(d), "day_of_year": days.day_of_year(d),
                    "year_days": days.year_len(), "festivals": fest,
                    "moons": moons.iter().map(|(n, p)| serde_json::json!({"moon": n, "phase": p})).collect::<Vec<_>>(),
                    "events": events,
                })
                .to_string());
            }
            let mut s = text(d);
            if let Some(wd) = days.weekday(d) {
                s = format!("{wd}, {s}");
            }
            s.push_str(&format!("  (day {} of {})", days.day_of_year(d), days.year_len()));
            if !fest.is_empty() {
                s.push_str(&format!("\n  festival: {}", fest.join(", ")));
            }
            for (n, p) in moons {
                s.push_str(&format!("\n  {n}: {p}"));
            }
            if !events.is_empty() {
                s.push_str(&format!("\n  on this day: {}", events.join(", ")));
            }
            Ok(s)
        }
        "month" => {
            let d = w.day_of(v, &days, &words[1..].join(" "))?;
            Ok(month_grid(&w, &days, d.year, d.month))
        }
        "year" => {
            let d = w.day_of(v, &days, &words[1..].join(" "))?;
            let on = w.on_days(&days);
            let mut s = format!(
                "{}  ({} days)",
                lorewright_timeline::world(&w.tl.ages, &[], d.year as f64),
                days.year_len()
            );
            for (k, mo) in w.cal.months.iter().enumerate() {
                let fest: Vec<String> = w
                    .cal
                    .festivals
                    .iter()
                    .filter(|f| f.month.eq_ignore_ascii_case(&mo.name))
                    .map(|f| format!("{} ({})", f.name, f.day))
                    .collect();
                let n = on
                    .iter()
                    .filter(|(x, _)| x.year == d.year && x.month == k)
                    .count();
                s.push_str(&format!("\n{:<14} {:>3} days", mo.name, mo.days));
                if !fest.is_empty() {
                    s.push_str(&format!("   {}", fest.join(", ")));
                }
                if n > 0 {
                    s.push_str(&format!("   {n} dated note{}", if n == 1 { "" } else { "s" }));
                }
            }
            Ok(s)
        }
        "add" => {
            // add <date...> <n> <unit>
            if words.len() < 4 {
                return Err("calendar add <date> <n> days|weeks|months|years".into());
            }
            let unit =
                Unit::parse(words[words.len() - 1]).ok_or("the unit is days, weeks, months or years")?;
            let n: i64 = words[words.len() - 2]
                .trim_start_matches('+')
                .parse()
                .map_err(|_| format!("'{}' isn't a whole number", words[words.len() - 2]))?;
            let d = w.day_of(v, &days, &words[1..words.len() - 2].join(" "))?;
            let r = days.add(d, n, unit);
            Ok(if cx.json {
                serde_json::json!({"date": text(r), "weekday": days.weekday(r)}).to_string()
            } else {
                match days.weekday(r) {
                    Some(wd) => format!("{wd}, {}", text(r)),
                    None => text(r),
                }
            })
        }
        "between" => {
            // between <date> and <date>, or two dates split by "and" / "to"
            let rest = words[1..].join(" ");
            let (a, b) = rest
                .split_once(" and ")
                .or_else(|| rest.split_once(" to "))
                .ok_or("calendar between <date> and <date>")?;
            let (a, b) = (w.day_of(v, &days, a)?, w.day_of(v, &days, b)?);
            let n = days.between(a, b);
            Ok(if cx.json {
                serde_json::json!({"days": n}).to_string()
            } else {
                format!("{n} day{}", if n.abs() == 1 { "" } else { "s" })
            })
        }
        other => Err(format!(
            "unknown: calendar {other}. Use day, month, year, add or between"
        )),
    }
}

/// The calendar file's shape, in a few lines.
fn summary(cal: &Calendar, json: bool) -> String {
    if json {
        return serde_json::json!({
            "months": cal.months.iter().map(|m| serde_json::json!({"name": m.name, "days": m.days})).collect::<Vec<_>>(),
            "weekdays": cal.weekdays,
            "festivals": cal.festivals.iter().map(|f| serde_json::json!({"name": f.name, "month": f.month, "day": f.day})).collect::<Vec<_>>(),
            "moons": cal.moons.iter().map(|m| serde_json::json!({"name": m.name, "cycle": m.cycle, "full": m.full})).collect::<Vec<_>>(),
            "present": cal.present,
        })
        .to_string();
    }
    if cal.months.is_empty() {
        return "No months yet: the calendar file (.lorewright/calendar.toml) has no [[month]] entries. See docs/Calendar.md.".into();
    }
    let mut s = format!(
        "{} months, {} days a year: {}",
        cal.months.len(),
        cal.year_days(),
        cal.months
            .iter()
            .map(|m| format!("{} ({})", m.name, m.days))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if !cal.weekdays.is_empty() {
        s.push_str(&format!(
            "\n{}-day week: {}",
            cal.weekdays.len(),
            cal.weekdays.join(", ")
        ));
    }
    if !cal.festivals.is_empty() {
        s.push_str(&format!(
            "\nfestivals: {}",
            cal.festivals
                .iter()
                .map(|f| format!("{} ({} {})", f.name, f.month, f.day))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for m in &cal.moons {
        s.push_str(&format!("\nmoon {}: {} days", m.name, m.cycle));
    }
    if !cal.present.is_empty() {
        s.push_str(&format!("\npresent: {}", cal.present));
    }
    s
}

/// A month as text: weekday columns (or rows of ten without weeks), festivals and events beneath.
fn month_grid(w: &World, days: &Days, year: i64, month: usize) -> String {
    let mo = &w.cal.months[month];
    let first = Day { year, month, day: 1 };
    let mut s = format!("{}\n", days.text(&w.tl.ages, first).trim_end_matches(" 1"));
    let cols = if w.cal.weekdays.is_empty() {
        10
    } else {
        w.cal.weekdays.len()
    };
    let lead = if w.cal.weekdays.is_empty() {
        0
    } else {
        let wd = days.weekday(first).unwrap_or("");
        w.cal.weekdays.iter().position(|x| x == wd).unwrap_or(0)
    };
    if !w.cal.weekdays.is_empty() {
        let head: Vec<String> = w
            .cal
            .weekdays
            .iter()
            .map(|d| format!("{:>4}", d.chars().take(3).collect::<String>()))
            .collect();
        s.push_str(&head.join(""));
        s.push('\n');
    }
    let fest_days: Vec<u32> = (1..=mo.days)
        .filter(|&day| !days.festivals(Day { year, month, day }).is_empty())
        .collect();
    let event_days: Vec<u32> = w
        .on_days(days)
        .iter()
        .filter(|(d, _)| d.year == year && d.month == month)
        .map(|(d, _)| d.day)
        .collect();
    let mut cell = lead;
    s.push_str(&"    ".repeat(lead));
    for day in 1..=mo.days {
        let mark = if fest_days.contains(&day) {
            '*'
        } else if event_days.contains(&day) {
            '+'
        } else {
            ' '
        };
        s.push_str(&format!("{day:>3}{mark}"));
        cell += 1;
        if cell.is_multiple_of(cols) {
            s.push('\n');
        }
    }
    if !cell.is_multiple_of(cols) {
        s.push('\n');
    }
    for day in 1..=mo.days {
        let d = Day { year, month, day };
        for f in days.festivals(d) {
            s.push_str(&format!("\n* {day}: {}", f.name));
        }
    }
    for (d, m) in w.on_days(days) {
        if d.year == year && d.month == month {
            s.push_str(&format!("\n+ {}: {}", d.day, m.name));
        }
    }
    for (m, p) in days.moons(first) {
        s.push_str(&format!("\n{} on the 1st: {}", m.name, p.name));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The docs' example calendar, two age notes and two events: one to the day, one to the year.
    fn vault() -> (Vault, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("lw-calendar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        std::fs::write(
            root.join(".lorewright/calendar.toml"),
            include_str!("../../../../docs/examples/calendar.toml"),
        )
        .unwrap();
        for (name, extra) in [
            ("The First Age", ""),
            ("The Second Age", ""),
            ("The Fair Riot", "date: 2A 310 Harvest 15\n"),
            ("The Flood", "date: 2A 300\n"),
        ] {
            let comp = if extra.is_empty() { "era" } else { "event" };
            std::fs::write(
                root.join(format!("{name}.md")),
                format!("---\ncomponents: [{comp}]\n{extra}---\n"),
            )
            .unwrap();
        }
        (Vault::open(&root).unwrap(), root)
    }

    fn say(v: &Vault, root: &std::path::Path, words: &str) -> String {
        let cx = CommandCx {
            root,
            vault: v,
            schema: None,
            json: false,
        };
        let args: Vec<String> = words.split_whitespace().map(String::from).collect();
        run(&cx, &args).unwrap()
    }

    #[test]
    fn the_example_calendar_answers() {
        let (v, root) = vault();
        assert!(say(&v, &root, "").starts_with("6 months, 180 days a year"));
        let day = say(&v, &root, "day 2A 310 Harvest 15");
        assert!(
            day.starts_with("Fourthday, 2A 310 Harvest 15  (day 106 of 180)"),
            "{day}"
        );
        assert!(day.contains("festival: Harvest Fair"));
        assert!(day.contains("on this day: The Fair Riot"));
        assert!(say(&v, &root, "day 2A 1 Thaw 14").contains("Pale: full"));
        assert_eq!(
            say(&v, &root, "add 2A 310 Deepcold 29 1 days"),
            "Firstday, 2A 311 Thaw 1"
        );
        assert_eq!(
            say(&v, &root, "add 2A 310 Highsun 31 1 months"),
            "Firstday, 2A 310 Harvest 30"
        );
        assert_eq!(
            say(&v, &root, "between 2A 310 Thaw 1 and 2A 311 Thaw 1"),
            "180 days"
        );
        let month = say(&v, &root, "month 2A 310 Harvest");
        assert!(
            month.contains(" 15*") && month.contains("+ 15: The Fair Riot"),
            "{month}"
        );
        // A note dated to a year alone isn't put on its first day.
        assert!(!say(&v, &root, "month 2A 300 Thaw").contains("The Flood"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
