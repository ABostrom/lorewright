//! The strip's extras: the tray of undated events, and the cards shown on hover.
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;

use super::{Drag, TimelineView};
use lorewright_calendar_model::{How, Timeline};

impl TimelineView {
    /// The tray: events with no date yet.
    pub(super) fn tray(&self, tl: &Timeline, cx: &mut Context<Self>) -> Option<Div> {
        let theme = cx.theme().clone();
        (!tl.loose.is_empty()).then(|| {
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
        })
    }

    /// The card for the mark under the mouse.
    pub(super) fn hover_card(&self, tl: &Timeline, cx: &App) -> Option<Div> {
        let theme = cx.theme();
        self.hover.filter(|_| self.drag.is_none()).and_then(|(note, at)| {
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
        })
    }

    /// The card for another teller's ghost mark under the mouse.
    pub(super) fn ghost_card(&self, tl: &Timeline, cx: &App) -> Option<Div> {
        let theme = cx.theme();
        self.hover_ghost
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
            })
    }
}
