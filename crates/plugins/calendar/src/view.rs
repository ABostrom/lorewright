//! The Calendar panel: the world's calendar a month (or a year) at a time, with weekdays,
//! festivals, the moons and the notes dated to each day. It follows the open note: open a note
//! dated to a day and the panel turns to its month.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_calendar_model::days::phase_glyph;
use lorewright_calendar_model::{Day, World, world};
use lorewright_plugin_ui::{HostEvent, HostRef, MadeView};

/// Makes the panel for the app.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| CalendarView::new(host, cx)))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Month,
    Year,
}

pub struct CalendarView {
    focus_handle: FocusHandle,
    host: HostRef,
    /// The calendar and timeline, rebuilt when the vault changes; the error when the file is bad.
    world: Option<Result<World, String>>,
    /// The year and month on show; `None` until there is a calendar to start from.
    shown: Option<(i64, usize)>,
    mode: Mode,
    _subs: Vec<Subscription>,
}

/// One day's square, worked out before drawing.
struct Cell {
    day: u32,
    weekday: bool,
    festivals: Vec<String>,
    /// A moon's glyph and phase, where it is new or full that day (or every day, for one moon).
    moons: Vec<(String, String)>,
    events: Vec<(usize, String)>,
    today: bool,
}

impl CalendarView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |e, cx| {
                let _ = me.update(cx, |this, cx| {
                    if e.vault_changed() {
                        this.world = None;
                        if e == HostEvent::VaultOpened {
                            this.shown = None;
                        }
                    }
                    if e == HostEvent::NoteOpened {
                        this.follow(cx);
                    }
                    cx.notify();
                });
            }),
        )];
        CalendarView {
            focus_handle: cx.focus_handle(),
            host,
            world: None,
            shown: None,
            mode: Mode::Month,
            _subs: subs,
        }
    }

    fn ensure(&mut self, cx: &App) {
        if self.world.is_none()
            && let Some(v) = self.host.vault(cx)
        {
            self.world = Some(World::load(v));
        }
    }

    /// Turn to the month of the open note's day, when it has one.
    fn follow(&mut self, cx: &mut Context<Self>) {
        self.ensure(cx);
        let (Some(Ok(w)), Some(v), Some(i)) = (&self.world, self.host.vault(cx), self.host.current(cx))
        else {
            return;
        };
        let Ok(days) = w.days(&v.notes) else { return };
        if let Some((d, _)) = w.on_days(&days).into_iter().find(|(_, m)| m.note == i) {
            self.shown = Some((d.year, d.month));
            self.mode = Mode::Month;
        } else if let Some(y) =
            w.tl.marks
                .iter()
                .find(|m| m.note == i)
                .and_then(|m| m.start.years)
                .map(|y| y.0.floor() as i64)
        {
            // Dated to a year alone: show that year, where it is listed under the months.
            self.shown = Some((y, self.shown.map_or(0, |s| s.1)));
            self.mode = Mode::Year;
        }
    }

    fn step(&mut self, by: i64) {
        let Some(Ok(w)) = &self.world else { return };
        let n = w.cal.months.len() as i64;
        if let Some((y, m)) = self.shown {
            self.shown = Some(match self.mode {
                Mode::Year => (y + by, m),
                Mode::Month => {
                    let k = y * n + m as i64 + by;
                    (k.div_euclid(n), k.rem_euclid(n) as usize)
                }
            });
        }
    }
}

impl EventEmitter<PanelEvent> for CalendarView {}

impl Focusable for CalendarView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for CalendarView {
    fn panel_name(&self) -> &'static str {
        "CalendarView"
    }
}

impl Panel for CalendarView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Calendar"
    }
}

impl Render for CalendarView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let muted = |text: String| {
            div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        self.ensure(cx);
        let Some(v) = host.vault(cx) else {
            return muted("Open a vault to see its calendar.".into());
        };
        let w = match &self.world {
            Some(Ok(w)) => w,
            Some(Err(e)) => return muted(format!("The calendar file has a problem: {e}")),
            None => return muted("Open a vault to see its calendar.".into()),
        };
        if w.cal.months.is_empty() {
            return muted(
                "This vault's calendar has no months yet. Add [[month]] entries (and weekdays, festivals and moons, if the world has them) to .lorewright/calendar.toml: docs/Calendar.md shows how."
                    .into(),
            );
        }
        let days = match w.days(&v.notes) {
            Ok(d) => d,
            Err(e) => return muted(e),
        };
        let (year, month) = match self.shown {
            Some(s) => s,
            None => {
                let s = w.start(&days);
                self.shown = Some(s);
                s
            }
        };
        let month = month.min(w.cal.months.len() - 1);
        let on = w.on_days(&days);
        let today =
            w.tl.present
                .iter()
                .find_map(|p| p.pos.years.map(|y| days.from_years(y.0)));
        let heading = host.heading_font(cx);
        let mode = self.mode;
        let first = Day { year, month, day: 1 };
        let year_text = world(&w.tl.ages, &[], year as f64);
        let label = match mode {
            Mode::Month => format!("{} · {year_text}", w.cal.months[month].name),
            Mode::Year => year_text.clone(),
        };

        let toolbar = h_flex()
            .gap_1()
            .px_2()
            .py_1()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new("cal-prev")
                    .xsmall()
                    .ghost()
                    .label("‹")
                    .tooltip(if mode == Mode::Month {
                        "The month before"
                    } else {
                        "The year before"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step(-1);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .min_w(px(180.))
                    .text_center()
                    .font_family(heading.clone())
                    .font_weight(FontWeight::BOLD)
                    .child(label),
            )
            .child(
                Button::new("cal-next")
                    .xsmall()
                    .ghost()
                    .label("›")
                    .tooltip(if mode == Mode::Month {
                        "The month after"
                    } else {
                        "The year after"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step(1);
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .when_some(today, |d, t| {
                d.child(
                    Button::new("cal-today")
                        .xsmall()
                        .ghost()
                        .label("Present day")
                        .tooltip(days.text(&w.tl.ages, t))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.shown = Some((t.year, t.month));
                            this.mode = Mode::Month;
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("cal-month")
                    .xsmall()
                    .map(|b| {
                        if mode == Mode::Month {
                            b.outline()
                        } else {
                            b.ghost()
                        }
                    })
                    .label("Month")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.mode = Mode::Month;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("cal-year")
                    .xsmall()
                    .map(|b| {
                        if mode == Mode::Year {
                            b.outline()
                        } else {
                            b.ghost()
                        }
                    })
                    .label("Year")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.mode = Mode::Year;
                        cx.notify();
                    })),
            );

        // What the calendar can't put on a day: notes dated to the year alone.
        let in_year = w.in_year(year);
        let year_list = (!in_year.is_empty()).then(|| {
            v_flex()
                .pt_3()
                .gap_0p5()
                .child(
                    div()
                        .font_family(heading.clone())
                        .font_weight(FontWeight::BOLD)
                        .child(format!("In {year_text}, day unknown")),
                )
                .children(in_year.into_iter().enumerate().map(|(i, (n, name, what))| {
                    h_flex()
                        .gap_1()
                        .text_sm()
                        .child(
                            div()
                                .id(SharedString::from(format!("cal-yr-{i}")))
                                .text_color(theme.link)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .child(name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.host.open_note(n, cx);
                                })),
                        )
                        .when(!what.is_empty(), |d| {
                            d.child(div().text_color(theme.muted_foreground).child(what))
                        })
                }))
        });
        let body = match mode {
            Mode::Month => {
                let mo = &w.cal.months[month];
                let one_moon = w.cal.moons.len() == 1;
                let cells: Vec<Cell> = (1..=mo.days)
                    .map(|day| {
                        let d = Day { year, month, day };
                        Cell {
                            day,
                            weekday: false,
                            festivals: days.festivals(d).iter().map(|f| f.name.clone()).collect(),
                            moons: days
                                .moons(d)
                                .into_iter()
                                .filter(|(_, p)| one_moon || p.name == "new" || p.name == "full")
                                .map(|(m, p)| {
                                    (phase_glyph(p.at).to_string(), format!("{}: {}", m.name, p.name))
                                })
                                .collect(),
                            events: on
                                .iter()
                                .filter(|(x, _)| *x == d)
                                .map(|(_, m)| (m.note, m.name.clone()))
                                .collect(),
                            today: today == Some(d),
                        }
                    })
                    .collect();
                let cols = if w.cal.weekdays.is_empty() {
                    10
                } else {
                    w.cal.weekdays.len()
                };
                let lead = days
                    .weekday(first)
                    .and_then(|wd| w.cal.weekdays.iter().position(|x| x == wd))
                    .unwrap_or(0);
                let mut grid = v_flex().gap_px().w_full();
                if !w.cal.weekdays.is_empty() {
                    grid = grid.child(
                        h_flex()
                            .w_full()
                            .gap_px()
                            .children(w.cal.weekdays.iter().map(|wd| {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_1()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .overflow_hidden()
                                    .child(wd.clone())
                            })),
                    );
                }
                let mut slots: Vec<Option<Cell>> = (0..lead).map(|_| None).collect();
                slots.extend(cells.into_iter().map(Some));
                while !slots.len().is_multiple_of(cols) {
                    slots.push(None);
                }
                let mut rows = Vec::new();
                let mut it = slots.into_iter().peekable();
                let mut r = 0;
                while it.peek().is_some() {
                    let row: Vec<Option<Cell>> = it.by_ref().take(cols).collect();
                    let mut line = h_flex().w_full().gap_px().items_stretch();
                    for (k, c) in row.into_iter().enumerate() {
                        let Some(mut c) = c else {
                            line = line.child(div().flex_1().min_w_0());
                            continue;
                        };
                        c.weekday = !w.cal.weekdays.is_empty();
                        let mut sq = v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h(px(64.))
                            .p_1()
                            .gap_0p5()
                            .bg(theme.muted.opacity(0.35))
                            .rounded_sm()
                            .when(c.today, |d| d.border_1().border_color(theme.primary))
                            .child(
                                h_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .when(c.today, |d| d.text_color(theme.primary))
                                            .child(c.day.to_string()),
                                    )
                                    .child(div().flex_1())
                                    .children(c.moons.iter().map(|(g, tip)| {
                                        div()
                                            .id(SharedString::from(format!("cal-moon-{r}-{k}-{tip}")))
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(g.clone())
                                            .tooltip({
                                                let tip = tip.clone();
                                                move |w, cx| {
                                                    gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                                        .build(w, cx)
                                                }
                                            })
                                    })),
                            );
                        for f in &c.festivals {
                            sq = sq.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.warning)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(f.clone()),
                            );
                        }
                        for (n, name) in c.events {
                            sq = sq.child(
                                div()
                                    .id(SharedString::from(format!("cal-ev-{n}")))
                                    .text_xs()
                                    .text_color(theme.link)
                                    .cursor_pointer()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .hover(|s| s.underline())
                                    .child(name)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.host.open_note(n, cx);
                                    })),
                            );
                        }
                        line = line.child(sq);
                    }
                    rows.push(line);
                    r += 1;
                }
                let notes = v_flex()
                    .gap_0p5()
                    .pt_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(days.moons(first).into_iter().map(|(m, p)| {
                        format!(
                            "{}: {} on the 1st ({} days from full to full)",
                            m.name, p.name, m.cycle
                        )
                    }));
                div()
                    .id("cal-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_2()
                    .child(grid.children(rows))
                    .child(notes)
                    .children(year_list)
                    .into_any_element()
            }
            Mode::Year => {
                let tiles = w.cal.months.iter().enumerate().map(|(k, mo)| {
                    let fest: Vec<String> = w
                        .cal
                        .festivals
                        .iter()
                        .filter(|f| f.month.eq_ignore_ascii_case(&mo.name))
                        .map(|f| format!("{} {}", f.day, f.name))
                        .collect();
                    let n = on.iter().filter(|(x, _)| x.year == year && x.month == k).count();
                    let here = today.is_some_and(|t| t.year == year && t.month == k);
                    v_flex()
                        .id(SharedString::from(format!("cal-mo-{k}")))
                        .w(px(200.))
                        .p_2()
                        .gap_0p5()
                        .rounded_sm()
                        .bg(theme.muted.opacity(0.35))
                        .when(here, |d| d.border_1().border_color(theme.primary))
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.muted.opacity(0.6)))
                        .child(
                            h_flex()
                                .child(
                                    div()
                                        .font_family(heading.clone())
                                        .font_weight(FontWeight::BOLD)
                                        .child(mo.name.clone()),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(format!("{} days", mo.days)),
                                ),
                        )
                        .children(
                            fest.into_iter()
                                .map(|f| div().text_xs().text_color(theme.warning).child(f)),
                        )
                        .when(n > 0, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.link)
                                    .child(format!("{n} dated note{}", if n == 1 { "" } else { "s" })),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some((y, _)) = this.shown {
                                this.shown = Some((y, k));
                            }
                            this.mode = Mode::Month;
                            cx.notify();
                        }))
                });
                div()
                    .id("cal-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .pb_2()
                            .child(format!(
                                "{} days in a year. Click a month to open it.",
                                days.year_len()
                            )),
                    )
                    .child(h_flex().flex_wrap().items_start().gap_2().children(tiles))
                    .children(year_list)
                    .into_any_element()
            }
        };

        v_flex().size_full().child(toolbar).child(body).into_any_element()
    }
}
