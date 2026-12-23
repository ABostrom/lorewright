//! The background tasks in the bottom bar, the way Rider shows them: what's running now with a
//! spinner (and how far along, when that's known), a finished task's outcome for a few seconds
//! after, and the whole list of this session's tasks one click away.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::tasks::{self, State, Task};

use crate::Workspace;

/// "12:31", local time.
fn clock(t: std::time::SystemTime) -> String {
    jiff::Timestamp::try_from(t)
        .map(|ts| {
            ts.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// "4s", "1m 20s".
fn took(t: &Task) -> String {
    let s = t.took().as_secs();
    if s < 60 {
        format!("{s}s")
    } else {
        format!("{}m {}s", s / 60, s % 60)
    }
}

fn state_icon(t: &Task, cx: &App) -> AnyElement {
    let theme = cx.theme();
    match t.state {
        State::Running => Spinner::new().xsmall().into_any_element(),
        State::Done => Icon::new(IconName::CircleCheck)
            .xsmall()
            .text_color(theme.success)
            .into_any_element(),
        State::Failed => Icon::new(IconName::TriangleAlert)
            .xsmall()
            .text_color(theme.danger)
            .into_any_element(),
    }
}

/// One line: "Checking for updates · Downloading 1.0.1-pre.103".
fn line(t: &Task) -> String {
    if t.detail.is_empty() {
        t.label.to_string()
    } else {
        format!("{} · {}", t.label, t.detail)
    }
}

/// The bottom bar's tasks button: running tasks, else a fresh outcome, else the last one quietly.
pub fn indicator(ws: WeakEntity<Workspace>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let (running, fresh, last): (Vec<Task>, Option<Task>, Option<Task>) = match tasks::read(cx) {
        Some(t) => (
            t.running().cloned().collect(),
            t.last_ended().filter(|t| t.fresh()).cloned(),
            t.last_ended().cloned(),
        ),
        None => (Vec::new(), None, None),
    };

    let face: AnyElement = if let Some(first) = running.last() {
        h_flex()
            .gap_1p5()
            .items_center()
            .child(Spinner::new().xsmall())
            .child(div().text_xs().max_w(px(420.)).truncate().child(line(first)))
            .when_some(first.progress, |d, p| {
                d.child(
                    div()
                        .w(px(80.))
                        .child(Progress::new("task-progress").value(p * 100.)),
                )
            })
            .when(running.len() > 1, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("and {} more", running.len() - 1)),
                )
            })
            .into_any_element()
    } else if let Some(t) = fresh {
        h_flex()
            .gap_1p5()
            .items_center()
            .child(state_icon(&t, cx))
            .child(div().text_xs().max_w(px(420.)).truncate().child(line(&t)))
            .into_any_element()
    } else {
        h_flex()
            .gap_1p5()
            .items_center()
            .text_color(muted)
            .child(Icon::new(IconName::Inbox).xsmall())
            .child(div().text_xs().max_w(px(360.)).truncate().child(match &last {
                // How the last one went, and when: "Up to date (1.0.1-pre.102, latest) · 12:31".
                Some(t) if !t.detail.is_empty() => format!("{} · {}", t.detail, clock(t.started_at)),
                Some(t) => format!("{} · {}", t.label, clock(t.started_at)),
                None => "Nothing running".to_string(),
            }))
            .into_any_element()
    };

    Popover::new("tasks-popover")
        .anchor(Anchor::BottomRight)
        .trigger(
            Button::new("tasks")
                .ghost()
                .xsmall()
                .child(face)
                .tooltip("Background tasks: what's running, and how the last ones went"),
        )
        .content(move |_, _, cx| list(ws.clone(), cx).into_any_element())
}

/// The popover: every task this session, newest first.
fn list(ws: WeakEntity<Workspace>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let all: Vec<Task> = tasks::read(cx)
        .map(|t| t.all().iter().rev().cloned().collect())
        .unwrap_or_default();
    let checking = all
        .iter()
        .any(|t| t.running() && t.label.as_ref() == crate::CHECK_LABEL);
    v_flex()
        .w(px(440.))
        .max_h(px(420.))
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Background tasks"),
                )
                .child(
                    Button::new("check-updates-now")
                        .ghost()
                        .xsmall()
                        .icon(IconName::RefreshCw)
                        .label(if checking {
                            "Checking…"
                        } else {
                            "Check for updates"
                        })
                        .disabled(checking)
                        .on_click(move |_, _, cx| {
                            let _ = ws.update(cx, |w, cx| w.check_for_updates(cx));
                        }),
                ),
        )
        .child(
            v_flex()
                .id("tasks-list")
                .overflow_y_scroll()
                .gap_1p5()
                .when(all.is_empty(), |d| {
                    d.child(div().text_xs().text_color(muted).child("Nothing has run yet."))
                })
                .children(all.into_iter().map(|t| {
                    h_flex()
                        .gap_2()
                        .items_start()
                        .child(div().pt(px(2.)).child(state_icon(&t, cx)))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t.label.clone()),
                                )
                                .when(!t.detail.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(if t.state == State::Failed {
                                                cx.theme().danger
                                            } else {
                                                muted
                                            })
                                            .child(t.detail.clone()),
                                    )
                                })
                                .when_some(t.progress, |d, p| {
                                    d.child(
                                        Progress::new(SharedString::from(format!("p-{:?}", t.id)))
                                            .value(p * 100.),
                                    )
                                }),
                        )
                        .child(div().text_xs().text_color(muted).flex_none().child(format!(
                            "{} · {}",
                            clock(t.started_at),
                            took(&t)
                        )))
                })),
        )
}
