//! The plugin glue: the `calendar` command and the app's panel entry.

use lorewright_plugin::{Command, CommandCx, Effect, Info, Kind, Plugin};
use lorewright_timeline::Calendar;

use crate::{Day, Days, Unit, World};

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
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "calendar",
            about: "[day <date> | month <year> <month> | year <year> | add <date> <n> days|weeks|months|years | between <date> and <date>]: the world's calendar and date maths",
            help: concat!(
                "With no arguments: the calendar's months, weeks, festivals and moons.\n",
                "Subcommands:\n",
                "  day <date>                  weekday, festivals, moon phases and events on a day\n",
                "  month <year> <month>        a month grid\n",
                "  year <year>                 the year's months, festivals and how many events each holds\n",
                "  add <date> <n> <unit>       a date n days|weeks|months|years later (negative n goes back)\n",
                "  between <date> and <date>   days between two dates\n",
                "A date is written in the world's form (as `lorewright when` prints it) or names a dated note.\n",
                "Examples:\n",
                "  lorewright calendar\n",
                "  lorewright calendar day \"<date>\" --json\n",
                "  lorewright calendar add \"<date>\" 40 days"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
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
            slots: &[],
            takes: None,
            make: crate::view::make,
        }]
    }
}

fn run(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = World::load(cx.vault)?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words.is_empty() {
        return Ok(summary(&w.cal, cx.json));
    }
    let days = w.days(&cx.vault.notes)?;
    let v = &cx.vault.notes[..];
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
    use lorewright_core::Vault;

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
            dry_run: false,
            force: false,
            quiet: false,
            command: "",
            exit: Default::default(),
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
        // ...but it is listed under its year, and a note dated to the day is not.
        let w = crate::World::load(&v).unwrap();
        let year = |t: &str| w.year_of(&v.notes, t).unwrap().floor() as i64;
        let names = |y: i64| -> Vec<String> { w.in_year(y).into_iter().map(|(_, n, _)| n).collect() };
        assert_eq!(names(year("2A 300")), ["The Flood"]);
        assert!(names(year("2A 310")).is_empty(), "the riot is dated to the day");
        let _ = std::fs::remove_dir_all(&root);
    }
}
