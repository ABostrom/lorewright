//! The strip's head: the age bands, the scale of world dates, and the wash drawn down the lanes
//! (vague ages, age edges, festivals, the present day).
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BAND_H, LEFT, SCALE_H, TimelineView, timeline_u_to_year};
use lorewright_calendar_model::{Calendar, Timeline};

/// The three layers of the strip's head.
pub(super) struct Head {
    /// The age bands across the top.
    pub bands: Div,
    /// The ticks in world dates, and the present day's label.
    pub scale: Div,
    /// Drawn behind the lanes.
    pub wash: Div,
}

impl TimelineView {
    pub(super) fn head(&self, cal: &Calendar, tl: &Timeline, cx: &mut Context<Self>) -> Head {
        let theme = cx.theme().clone();
        let strip_w = self.strip_w();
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
        // Where the present-day labels sit, so the tick labels under them step aside (a rough
        // width: small text runs about 6.5 px a character).
        let text_w = |t: &str| t.chars().count() as f32 * 6.5 + 8.;
        let present: Vec<(f32, String)> = tl
            .present
            .iter()
            .map(|p| (self.x_of(p.pos.u0), format!("{} · {}", p.label, p.pos.text)))
            .collect();
        let taken: Vec<(f32, f32)> = present
            .iter()
            .map(|(x, t)| (x - 2., x + 3. + text_w(t)))
            .collect();
        for s in &tl.axis {
            let y0 = timeline_u_to_year(s, lo_u.max(s.u0));
            let y1 = timeline_u_to_year(s, hi_u.min(s.u1));
            if y1 < y0 {
                continue;
            }
            let mut y = (y0 / step).ceil() * step;
            while y <= y1 && ticks < 400 {
                let x = self.x_of(s.u0 + (y - s.y0));
                let label = tl.world(y);
                let (a, b) = (x, x + text_w(&label));
                let hidden = taken.iter().any(|&(l, r)| a < r && b > l);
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
                        .when(!hidden, |d| d.child(label)),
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
        for (p, (_, label)) in tl.present.iter().zip(present) {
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
                    .whitespace_nowrap()
                    .text_color(theme.primary)
                    .child(label),
            );
        }
        Head { bands, scale, wash }
    }
}
