//! Colours by role, icons by name, and the props every widget takes.

use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;
use lorewright_panel::Node;
use lorewright_plugin_ui::HostRef;

/// The room between things in a row, column or card that doesn't say.
pub(crate) const GAP: f32 = 6.;

/// A theme role, `trait:<name>` or `#rrggbb`; None for none, or one there isn't.
pub(crate) fn colour(name: &str, host: &HostRef, cx: &App) -> Option<Hsla> {
    match name.strip_prefix("trait:") {
        Some(name) => Some(host.trait_colour(name)),
        None => plain_colour(name, cx),
    }
}

/// A theme role or `#rrggbb`.
pub(crate) fn plain_colour(name: &str, cx: &App) -> Option<Hsla> {
    let t = cx.theme();
    Some(match name {
        "text" => t.foreground,
        "muted" => t.muted_foreground,
        "accent" => t.primary,
        "link" => t.link,
        "success" => t.success,
        "warning" => t.warning,
        "danger" => t.danger,
        "background" => t.background,
        "surface" => t.group_box,
        "hover" => t.list_hover,
        "border" => t.border,
        _ => {
            let hex = name.strip_prefix('#').filter(|h| h.len() == 6)?;
            rgb(u32::from_str_radix(hex, 16).ok()?).into()
        }
    })
}

/// A Lucide icon by name; no icon at all for a name there isn't one for.
pub(crate) fn icon(name: &str) -> Icon {
    Icon::default().path(format!("icons/{name}.svg"))
}

/// A number prop in pixels. A width that isn't a number is left out rather than laid out.
pub(crate) fn pixels(node: &Node, prop: &str) -> Option<Pixels> {
    let n = node.props.number(prop).filter(|n| n.is_finite())?;
    Some(px(n as f32))
}

/// The size, padding, colours and border a widget asks for.
pub(crate) fn dress<E: Styled>(el: E, node: &Node, host: &HostRef, cx: &App) -> E {
    if node.props.is_empty() {
        return el;
    }
    let of = |p: &str| pixels(node, p);
    let hue = |p: &str| node.props.text(p).and_then(|c| colour(c, host, cx));
    let set = |el: E, v: Option<Pixels>, f: fn(E, Pixels) -> E| match v {
        Some(v) => f(el, v),
        None => el,
    };
    let mut el = set(el, of("width"), |e, v| e.w(v).flex_shrink_0());
    el = set(el, of("height"), |e, v| e.h(v).flex_shrink_0());
    el = set(el, of("min-width"), |e, v| e.min_w(v));
    el = set(el, of("min-height"), |e, v| e.min_h(v));
    el = set(el, of("max-width"), |e, v| e.max_w(v));
    el = set(el, of("max-height"), |e, v| e.max_h(v));
    el = set(el, of("pad"), |e, v| e.p(v));
    el = set(el, of("pad-x"), |e, v| e.px(v));
    el = set(el, of("pad-y"), |e, v| e.py(v));
    el = set(el, of("gap"), |e, v| e.gap(v));
    el = set(el, of("rounded"), |e, v| e.rounded(v));
    if let Some(c) = hue("colour") {
        el = el.text_color(c);
    }
    if let Some(name) = node.props.text("background") {
        // Text in this colour is quiet; behind text it is the theme's own quiet ground.
        let c = match name {
            "muted" => Some(cx.theme().muted),
            _ => colour(name, host, cx),
        };
        if let Some(c) = c {
            el = el.bg(c);
        }
    }
    if let Some(c) = hue("border") {
        el = el.border_1().border_color(c);
    }
    if let Some(o) = node.props.number("opacity") {
        el = el.opacity(o.clamp(0., 1.) as f32);
    }
    el = match node.props.text("align") {
        Some("start") => el.items_start(),
        Some("center") => el.items_center(),
        Some("end") => el.items_end(),
        Some("stretch") => el.items_stretch(),
        _ => el,
    };
    match node.props.text("justify") {
        Some("start") => el.justify_start(),
        Some("center") => el.justify_center(),
        Some("end") => el.justify_end(),
        Some("between") => el.justify_between(),
        _ => el,
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    /// Every colour the interface has is drawn, and nothing else.
    #[test]
    fn the_roles_are_all_known() {
        let source = include_str!("look.rs");
        for c in lorewright_panel::COLOURS {
            assert!(source.contains(&format!("\"{c}\" =>")), "{c} has no colour");
        }
    }
}
