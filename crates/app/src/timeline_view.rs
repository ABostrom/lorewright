//! The vault's history in order: ages as bands, events by year inside them. A note is on the
//! timeline when it has a start year (`start`, `date`, `year`, or the Timelines plugin's
//! `aat-event-start-date`), or is an event or era. Events with no year sit under their era.
//! Chips filter by the `timelines` tags; click any row to open the note.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::note::{Note, scalar};
use lorewright_core::vault::{Target, Vault};

use crate::state::{Lore, LoreEvent};

const START: &[&str] = &["start", "date", "year", "aat-event-start-date"];
const END: &[&str] = &["end", "aat-event-end-date"];

fn year(n: &Note, keys: &[&str]) -> Option<i64> {
    keys.iter()
        .filter_map(|k| n.field(k))
        .find_map(|v| scalar(v).trim().parse::<i64>().ok())
}

fn tags(n: &Note) -> Vec<String> {
    n.field("timelines")
        .map(lorewright_core::fm::list_items)
        .unwrap_or_default()
        .into_iter()
        .map(|t| scalar(&t).trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

struct Entry {
    i: usize,
    start: Option<i64>,
    end: Option<i64>,
    tags: Vec<String>,
}

struct Era {
    entry: Entry,
    events: Vec<Entry>,
}

/// Eras in order, each with its events; then events that fall in no era.
fn gather(v: &Vault) -> (Vec<Era>, Vec<Entry>) {
    let mut eras: Vec<Era> = Vec::new();
    let mut events: Vec<(Entry, Option<usize>)> = Vec::new();
    for (i, n) in v.notes.iter().enumerate() {
        let is_era = n.components.iter().any(|c| c == "era");
        let is_event = n.components.iter().any(|c| c == "event");
        let start = year(n, START);
        if !is_era && !is_event && start.is_none() {
            continue;
        }
        let entry = Entry {
            i,
            start,
            end: year(n, END),
            tags: tags(n),
        };
        if is_era {
            eras.push(Era {
                entry,
                events: Vec::new(),
            });
        } else {
            let era = n.field("era").and_then(|e| {
                lorewright_core::note::links(e)
                    .first()
                    .and_then(|t| match v.resolve(t) {
                        Some(Target::Note(j)) => Some(j),
                        _ => None,
                    })
            });
            events.push((entry, era));
        }
    }
    // Ages with a year first, in order; the rest keep the order of their names (First, Second...).
    let ordinal = |name: &str| {
        ["first", "second", "third", "fourth", "fifth", "sixth"]
            .iter()
            .position(|w| name.to_lowercase().contains(w))
            .unwrap_or(99)
    };
    eras.sort_by_key(|e| (ordinal(&v.notes[e.entry.i].stem), e.entry.start));
    let mut loose = Vec::new();
    for (e, era) in events {
        let home = era
            .and_then(|j| eras.iter().position(|x| x.entry.i == j))
            .or_else(|| {
                let y = e.start?;
                eras.iter()
                    .position(|x| x.entry.start.is_some_and(|s| s <= y) && x.entry.end.is_none_or(|t| y <= t))
            });
        match home {
            Some(k) => eras[k].events.push(e),
            None => loose.push(e),
        }
    }
    let key = |e: &Entry| (e.start.is_none(), e.start, v.notes[e.i].stem.to_lowercase());
    for era in &mut eras {
        era.events.sort_by_key(key);
    }
    loose.sort_by_key(key);
    (eras, loose)
}

pub struct TimelineView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    only: BTreeSet<String>,
    _subs: Vec<Subscription>,
}

impl TimelineView {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.subscribe(&lore, |_: &mut Self, _, _: &LoreEvent, cx| cx.notify())];
        TimelineView {
            focus_handle: cx.focus_handle(),
            lore,
            only: BTreeSet::new(),
            _subs: subs,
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
        "TimelineView"
    }
}

impl Panel for TimelineView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Timeline"
    }
}

fn span(e: &Entry) -> String {
    match (e.start, e.end) {
        (Some(s), Some(t)) if t != s => format!("{s}–{t}"),
        (Some(s), _) => s.to_string(),
        _ => "—".into(),
    }
}

impl Render for TimelineView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let lore = self.lore.read(cx);
        let Some(v) = lore.vault.as_ref() else {
            return div().size_full().p_3().child("No vault open.");
        };
        let current = lore.current;
        let (eras, loose) = gather(v);

        let mut all_tags: BTreeMap<String, usize> = BTreeMap::new();
        for e in eras.iter().flat_map(|e| e.events.iter()).chain(loose.iter()) {
            for t in &e.tags {
                *all_tags.entry(t.clone()).or_default() += 1;
            }
        }
        let keep = |e: &Entry| self.only.is_empty() || e.tags.iter().any(|t| self.only.contains(t));

        let mut chips = h_flex()
            .flex_wrap()
            .gap_1()
            .p_2()
            .border_b_1()
            .border_color(theme.border);
        for (t, n) in all_tags {
            let on = self.only.contains(&t);
            let key = t.clone();
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("tl-{t}")))
                    .px_2()
                    .rounded_full()
                    .border_1()
                    .text_xs()
                    .cursor_pointer()
                    .border_color(if on { theme.primary } else { theme.border })
                    .when(on, |d| d.bg(theme.primary.opacity(0.2)))
                    .child(format!("{t} {n}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.only.remove(&key) {
                            this.only.insert(key.clone());
                        }
                        cx.notify();
                    })),
            );
        }

        let row = |e: &Entry, cx: &Context<Self>| {
            let n = &v.notes[e.i];
            let i = e.i;
            let trait_ = n.components.first().cloned().unwrap_or_default();
            h_flex()
                .id(("tl-row", i))
                .gap_3()
                .px_2()
                .py_0p5()
                .text_sm()
                .cursor_pointer()
                .when(current == Some(i), |d| d.bg(theme.accent))
                .hover(|d| d.bg(theme.secondary_hover))
                .child(
                    div()
                        .w(px(110.))
                        .flex_shrink_0()
                        .text_right()
                        .text_color(theme.muted_foreground)
                        .child(span(e)),
                )
                .child(
                    div()
                        .size(px(9.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(crate::editor::trait_colour(&trait_)),
                )
                .child(div().flex_1().truncate().child(n.stem.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(e.tags.join(", ")),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.lore.update(cx, |l, cx| l.open_note(i, cx));
                }))
        };

        let mut list = v_flex().pb_4();
        for era in &eras {
            let shown: Vec<&Entry> = era.events.iter().filter(|e| keep(e)).collect();
            if shown.is_empty() && !self.only.is_empty() {
                continue;
            }
            let i = era.entry.i;
            list =
                list.child(
                    h_flex()
                        .id(("tl-era", i))
                        .mt_2()
                        .px_2()
                        .py_1()
                        .gap_3()
                        .cursor_pointer()
                        .bg(theme.secondary)
                        .border_l_4()
                        .border_color(crate::editor::trait_colour("era"))
                        .child(div().font_weight(FontWeight::BOLD).child(v.notes[i].stem.clone()))
                        .child(div().text_xs().text_color(theme.muted_foreground).child(
                            match era.entry.start {
                                Some(_) => span(&era.entry),
                                None => "years not set".into(),
                            },
                        ))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} events", shown.len())),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.lore.update(cx, |l, cx| l.open_note(i, cx));
                        })),
                );
            for e in shown {
                list = list.child(row(e, &*cx));
            }
        }
        let shown: Vec<&Entry> = loose.iter().filter(|e| keep(e)).collect();
        if !shown.is_empty() {
            list = list.child(
                div()
                    .mt_2()
                    .px_2()
                    .py_1()
                    .bg(theme.secondary)
                    .text_color(theme.muted_foreground)
                    .child("In no age yet"),
            );
            for e in shown {
                list = list.child(row(e, &*cx));
            }
        }

        v_flex().size_full().child(chips).child(
            div()
                .id("tl-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(list),
        )
    }
}
