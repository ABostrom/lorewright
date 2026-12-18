//! Right panel: the current note's traits, fields, problems and backlinks.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::state::{Lore, LoreEvent};

pub struct Details {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    backlinks: Option<(usize, Vec<usize>)>,
    _subs: Vec<Subscription>,
}

impl Details {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.subscribe(&lore, |this: &mut Self, _, _: &LoreEvent, cx| {
            this.backlinks = None;
            cx.notify();
        })];
        Details {
            focus_handle: cx.focus_handle(),
            lore,
            backlinks: None,
            _subs: subs,
        }
    }
}

/// One clickable link to another note.
fn link_chip(
    id: impl Into<ElementId>,
    target: String,
    shown: String,
    lore: &Entity<Lore>,
    cx: &App,
) -> AnyElement {
    let lore = lore.clone();
    div()
        .id(id.into())
        .text_color(cx.theme().link)
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(shown)
        .on_click(move |_, _, cx| {
            lore.update(cx, |l, cx| {
                l.follow(&target, cx);
            });
        })
        .into_any_element()
}

/// A field value: its links become chips, anything else is plain text.
fn value_view(key: &str, raw: &str, lore: &Entity<Lore>, cx: &App) -> AnyElement {
    let link_re = regex_link();
    let mut parts: Vec<AnyElement> = Vec::new();
    for (n, line) in raw.lines().enumerate() {
        let line = line.trim().trim_start_matches("- ").trim();
        if line.is_empty() {
            continue;
        }
        let mut found = false;
        for (m, c) in link_re.captures_iter(line).enumerate() {
            found = true;
            let target = c.get(1).map_or("", |m| m.as_str()).trim().to_string();
            let shown = c
                .get(2)
                .map(|m| m.as_str().trim().to_string())
                .unwrap_or_else(|| target.clone());
            parts.push(link_chip(
                SharedString::from(format!("f-{key}-{n}-{m}")),
                target,
                shown,
                lore,
                cx,
            ));
        }
        if !found {
            let text = line.trim_matches(|c| c == '\'' || c == '"').to_string();
            if !text.is_empty() && text != "[]" {
                parts.push(div().child(text).into_any_element());
            }
        }
    }
    if parts.is_empty() {
        return div()
            .text_color(cx.theme().muted_foreground)
            .child("—")
            .into_any_element();
    }
    v_flex().gap_0p5().children(parts).into_any_element()
}

fn regex_link() -> &'static regex::Regex {
    use std::sync::LazyLock;
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\[\[([^\[\]|#^]*)(?:[#^][^\[\]|]*)?(?:\|([^\[\]]*))?\]\]").unwrap()
    });
    &RE
}

impl EventEmitter<PanelEvent> for Details {}

impl Focusable for Details {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for Details {
    fn panel_name(&self) -> &'static str {
        "Details"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for Details {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Details"
    }
}

fn section(title: &str, cx: &App) -> Div {
    div()
        .mt_3()
        .mb_1()
        .text_xs()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(title.to_uppercase())
}

impl Render for Details {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lore_e = self.lore.clone();
        if let Some(i) = self.lore.read(cx).current
            && self.backlinks.as_ref().is_none_or(|(n, _)| *n != i)
            && let Some(v) = self.lore.read(cx).vault.as_ref()
        {
            self.backlinks = Some((i, v.backlinks(i)));
        }
        let lore = self.lore.read(cx);
        let mut body = v_flex().p_3().gap_1().text_sm();
        let (Some(vault), Some(i)) = (lore.vault.as_ref(), lore.current) else {
            return div().id("details").size_full().child(body.child("No note open."));
        };
        let note = &vault.notes[i];
        body = body.child(div().text_lg().font_semibold().child(note.stem.clone()));
        body = body.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(note.rel.clone()),
        );

        // Traits.
        let mut traits = h_flex().flex_wrap().gap_1().mt_2();
        if note.components.is_empty() {
            traits = traits.child(Tag::warning().small().child("no traits"));
        }
        for c in &note.components {
            traits = traits.child(Tag::primary().small().outline().child(c.clone()));
        }
        body = body.child(traits);

        // Fields.
        body = body.child(section("Fields", cx));
        for (k, v) in &note.meta {
            if k == "components" {
                continue;
            }
            body = body.child(
                h_flex()
                    .items_start()
                    .gap_2()
                    .py_0p5()
                    .child(
                        div()
                            .w(px(110.))
                            .flex_shrink_0()
                            .text_color(cx.theme().muted_foreground)
                            .child(k.clone()),
                    )
                    .child(div().flex_1().min_w_0().child(value_view(k, v, &lore_e, cx))),
            );
        }

        // Problems.
        if let Some(list) = lore.problems.get(&note.rel) {
            body = body.child(section("Problems", cx));
            for (kind, msg) in list {
                let color = if lorewright_core::check::WARNINGS.contains(kind) {
                    cx.theme().warning
                } else {
                    cx.theme().danger
                };
                body = body.child(
                    v_flex()
                        .py_0p5()
                        .child(div().text_xs().text_color(color).child(kind.to_string()))
                        .child(div().child(msg.clone())),
                );
            }
        }

        // Backlinks.
        let back = self
            .backlinks
            .as_ref()
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        body = body.child(section(&format!("Linked from ({})", back.len()), cx));
        for j in back {
            let n = &vault.notes[j];
            body = body.child(link_chip(
                SharedString::from(format!("bl-{j}")),
                n.rel.trim_end_matches(".md").to_string(),
                n.stem.clone(),
                &lore_e,
                cx,
            ));
        }

        div().id("details").size_full().overflow_y_scroll().child(body)
    }
}
