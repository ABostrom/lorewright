//! The Calendar panel, as plain data: the world's calendar a month (or a year) at a time, with
//! weekdays, festivals, the moons and the notes dated to each day. It follows the open note: open
//! one dated to a day and the panel turns to its month.

use lorewright_calendar_model::days::phase_glyph;
use lorewright_calendar_model::{Day, Days, World};
use lorewright_panel::*;

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "calendar",
        title: "Calendar",
        tip: "The world's calendar: a month at a time, with festivals, moons and what happened each day",
        icon: "calendar",
        home: Dock::Centre,
        slots: Vec::new(),
        takes: None,
        keys: &[],
        was: &["CalendarView"],
        make: &make,
    }
}

pub fn make(cx: &Cx, saved: Saved) -> Box<dyn Panel> {
    let shown = saved
        .own
        .split_once(' ')
        .and_then(|(y, m)| Some((y.parse().ok()?, m.parse().ok()?)));
    Box::new(Calendar {
        world: World::load(cx.vault),
        shown,
        by_year: saved.shared.text("mode") == Some("year"),
    })
}

struct Calendar {
    /// The calendar and timeline, read again when the vault changes; the error when the file is bad.
    world: Result<World, String>,
    /// The year and month on show; `None` until there is a calendar to start from.
    shown: Option<(i64, usize)>,
    by_year: bool,
}

const NO_MONTHS: &str = "This vault's calendar has no months yet. Add [[month]] entries (and weekdays, festivals and \
     moons, if the world has them) to .lorewright/calendar.toml: docs/Calendar.md shows how.";

fn small(t: impl Into<String>) -> Node {
    text(t).style("small")
}

/// What a page of the calendar is worked out from.
struct Page<'a> {
    w: &'a World,
    days: Days<'a>,
    today: Option<Day>,
    year: i64,
    cx: &'a Cx<'a>,
}

impl Page<'_> {
    /// A link to a dated note, under the name its date goes by.
    fn event(&self, of: usize, name: &str) -> Node {
        note(&self.cx.vault.notes[of].rel).prop("text", name)
    }

    fn month(&self, month: usize) -> Vec<Node> {
        let (cal, days) = (&self.w.cal, &self.days);
        let first = Day {
            year: self.year,
            month,
            day: 1,
        };
        let on = self.w.on_days(days);
        // Without weekdays there are no weeks: rows of ten.
        let cols = if cal.weekdays.is_empty() {
            10
        } else {
            cal.weekdays.len()
        };
        let lead = days
            .weekday(first)
            .and_then(|wd| cal.weekdays.iter().position(|x| x == wd))
            .unwrap_or(0);
        let mut squares: Vec<Node> = (0..lead).map(|_| space()).collect();
        squares.extend((1..=cal.months[month].days).map(|day| {
            let d = Day { day, ..first };
            let now = self.today == Some(d);
            // One moon shows every day; of several, only the new and the full.
            let moons = days
                .moons(d)
                .into_iter()
                .filter(|(_, p)| cal.moons.len() == 1 || p.name == "new" || p.name == "full")
                .map(|(m, p)| {
                    small(phase_glyph(p.at))
                        .muted()
                        .tip(format!("{}: {}", m.name, p.name))
                });
            let number = text(day.to_string())
                .style("strong")
                .when(now, |n| n.colour("accent"));
            let festivals = days
                .festivals(d)
                .into_iter()
                .map(|f| small(&f.name).colour("warning").prop("lines", 1).tip(&f.name));
            let events = on.iter().filter(|(x, _)| *x == d).map(|(_, m)| {
                self.event(m.note, &m.name)
                    .style("small")
                    .prop("lines", 1)
                    .tip(&m.name)
            });
            card([row([number, space().grow()]).children(moons).gap(4.)])
                .children(festivals)
                .children(events)
                .gap(2.)
                .pad(4.)
                .prop("min-height", 64)
                .when(now, |c| c.prop("border", "accent"))
        }));
        while !squares.len().is_multiple_of(cols) {
            squares.push(space());
        }
        let mut grid = Vec::new();
        if !cal.weekdays.is_empty() {
            let names = cal.weekdays.iter();
            grid.push(row(names.map(|wd| small(wd).muted().prop("lines", 1).grow())).gap(1.));
        }
        let mut squares = squares.into_iter().map(Node::grow).peekable();
        while squares.peek().is_some() {
            let week: Vec<Node> = squares.by_ref().take(cols).collect();
            grid.push(row(week).gap(1.).align("stretch"));
        }
        let moons = days.moons(first).into_iter().map(|(m, p)| {
            small(format!(
                "{}: {} on the 1st ({} days from full to full)",
                m.name, p.name, m.cycle
            ))
            .muted()
        });
        vec![column(grid).gap(1.), column(moons).gap(2.)]
    }

    fn months(&self) -> Vec<Node> {
        let (cal, on) = (&self.w.cal, self.w.on_days(&self.days));
        let tiles = cal.months.iter().enumerate().map(|(k, m)| {
            let festivals = cal
                .festivals
                .iter()
                .filter(|f| f.month.eq_ignore_ascii_case(&m.name))
                .map(|f| small(format!("{} {}", f.day, f.name)).colour("warning"));
            let dated = on
                .iter()
                .filter(|(d, _)| d.year == self.year && d.month == k)
                .count();
            let here = self.today.is_some_and(|t| t.year == self.year && t.month == k);
            card([
                row([heading(3, &m.name), small(format!("{} days", m.days)).muted()])
                    .prop("justify", "between"),
            ])
            .key(format!("month:{k}"))
            .children(festivals)
            .when(dated > 0, |c| {
                let s = if dated == 1 { "" } else { "s" };
                c.child(small(format!("{dated} dated note{s}")).colour("link"))
            })
            .gap(2.)
            .pad(8.)
            .width(200.)
            .prop("clicks", true)
            .when(here, |c| c.prop("border", "accent"))
        });
        vec![
            small(format!(
                "{} days in a year. Click a month to open it.",
                self.days.year_len()
            ))
            .muted(),
            row(tiles).prop("wrap", true).gap(8.).align("start"),
        ]
    }

    /// What can't be put on a day: notes dated to the year alone.
    fn rest_of_year(&self) -> Option<Node> {
        let notes = self.w.in_year(self.year);
        let title = format!("In {}, day unknown", self.w.year_text(self.year));
        (!notes.is_empty()).then(|| {
            column([heading(3, title)])
                .children(notes.iter().map(|(n, name, what)| {
                    row([self.event(*n, name)])
                        .when(!what.is_empty(), |r| r.child(text(*what).muted()))
                        .gap(4.)
                }))
                .gap(2.)
        })
    }
}

impl Calendar {
    fn page(&self, cx: &Cx) -> Result<Node, String> {
        let w = self
            .world
            .as_ref()
            .map_err(|e| format!("The calendar file has a problem: {e}"))?;
        if w.cal.months.is_empty() {
            return Err(NO_MONTHS.into());
        }
        let days = w.days(&cx.vault.notes)?;
        let (year, month) = self.shown.unwrap_or_else(|| w.start(&days));
        let month = month.min(w.cal.months.len() - 1);
        let today = w.today(&days);
        let page = Page {
            w,
            days,
            today,
            year,
            cx,
        };
        let (span, title) = if self.by_year {
            ("year", w.year_text(year))
        } else {
            (
                "month",
                format!("{} · {}", w.cal.months[month].name, w.year_text(year)),
            )
        };
        let mut bar = vec![
            icon_button("prev", "chevron-left", format!("The {span} before")).small(),
            row([heading(3, title)])
                .prop("min-width", 180)
                .prop("justify", "center"),
            icon_button("next", "chevron-right", format!("The {span} after")).small(),
            space().grow(),
        ];
        if let Some(t) = today {
            let day = page.days.text(&w.tl.ages, t);
            bar.push(button("today", "Present day").style("ghost").small().tip(day));
        }
        let modes = [option("month", "Month"), option("year", "Year")];
        bar.push(choice("mode", span, modes).small());
        let body = if self.by_year {
            page.months()
        } else {
            page.month(month)
        };
        Ok(column([
            row(bar).gap(4.).prop("pad-x", 8).prop("pad-y", 4).align("center"),
            divider(),
            scroll(
                "page",
                [column(body.into_iter().chain(page.rest_of_year()))
                    .gap(8.)
                    .pad(8.)],
            )
            .grow(),
        ])
        .gap(0.))
    }

    /// Settle which month is on show, once there is a calendar to start from.
    fn start(&mut self, cx: &Cx) {
        if self.shown.is_none()
            && let Ok(w) = &self.world
            && let Ok(days) = w.days(&cx.vault.notes)
        {
            self.shown = Some(w.start(&days));
        }
    }

    fn step(&mut self, by: i64) {
        let (Ok(w), Some((y, m))) = (&self.world, self.shown) else {
            return;
        };
        let n = w.cal.months.len() as i64;
        self.shown = Some(if self.by_year {
            (y + by, m)
        } else {
            let k = y * n + m as i64 + by;
            (k.div_euclid(n), k.rem_euclid(n) as usize)
        });
    }

    fn show_today(&mut self, cx: &Cx) {
        if let Ok(w) = &self.world
            && let Ok(days) = w.days(&cx.vault.notes)
            && let Some(t) = w.today(&days)
        {
            self.shown = Some((t.year, t.month));
            self.by_year = false;
        }
    }

    /// Turn to the open note's month, or to its year when it is dated to a year alone.
    fn follow(&mut self, cx: &Cx) {
        let (Ok(w), Some(i)) = (&self.world, cx.note.and_then(|n| cx.vault.index_of(&n.rel))) else {
            return;
        };
        let Ok(days) = w.days(&cx.vault.notes) else {
            return;
        };
        if let Some((d, _)) = w.on_days(&days).into_iter().find(|(_, m)| m.note == i) {
            self.shown = Some((d.year, d.month));
            self.by_year = false;
        } else if let Some((y, _)) = w.tl.mark_of(i).and_then(|m| m.start.years) {
            self.shown = Some((y.floor() as i64, self.shown.map_or(0, |s| s.1)));
            self.by_year = true;
        }
    }
}

impl Panel for Calendar {
    fn view(&mut self, cx: &Cx) -> Node {
        self.start(cx);
        self.page(cx).unwrap_or_else(nothing)
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) => match c.key.as_str() {
                "prev" => self.step(-1),
                "next" => self.step(1),
                "today" => self.show_today(cx),
                key => {
                    let month = key.strip_prefix("month:").and_then(|k| k.parse().ok());
                    if let (Some(k), Some((y, _))) = (month, self.shown) {
                        self.shown = Some((y, k));
                        self.by_year = false;
                    }
                }
            },
            Event::Changed {
                key,
                value: Value::Text(mode),
                ..
            } if key == "mode" => self.by_year = mode == "year",
            Event::NoteOpened => self.follow(cx),
            Event::VaultChanged => self.world = World::load(cx.vault),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            shared: Props::new().with("mode", if self.by_year { "year" } else { "month" }),
            own: self.shown.map(|(y, m)| format!("{y} {m}")).unwrap_or_default(),
        }
    }
}
