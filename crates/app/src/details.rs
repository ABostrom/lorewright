//! Right panel: the current note's traits, fields, problems and backlinks.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::fm::list_items;
use lorewright_core::search::{Mention, unlinked_mentions};

use crate::state::{Lore, LoreEvent};

pub struct Details {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    backlinks: Option<(usize, Vec<usize>)>,
    /// Notes that name the current one in plain text, worked out once per note.
    mentions: Option<(usize, Vec<Mention>)>,
    /// The field being edited ("+trait" for adding a trait) and its input.
    editing: Option<(String, Entity<InputState>, Subscription)>,
    /// What the last edit did, or why it was refused.
    status: Option<(bool, String)>,
    _subs: Vec<Subscription>,
}

impl Details {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| {
            this.backlinks = None;
            this.mentions = None;
            if matches!(ev, LoreEvent::NoteOpened | LoreEvent::VaultOpened) {
                this.status = None;
                this.editing = None;
            }
            cx.notify();
        })];
        Details {
            focus_handle: cx.focus_handle(),
            lore,
            backlinks: None,
            mentions: None,
            editing: None,
            status: None,
            _subs: subs,
        }
    }

    /// The text a field is edited as: list items split by "; ", links by name.
    fn edit_text(&self, field: &str, raw: &str, cx: &App) -> String {
        let lore = self.lore.read(cx);
        let is_link = lore
            .current
            .zip(lore.vault.as_ref())
            .and_then(|(i, v)| lore.schema.as_ref()?.field(&v.notes[i].components, field))
            .is_some_and(|f| f.kind.contains("link"));
        list_items(raw)
            .into_iter()
            .map(|v| {
                if is_link {
                    let l = lorewright_core::note::links(&v);
                    if l.len() == 1 && v.trim().starts_with("[[") && v.trim().ends_with("]]") {
                        let inner = v.trim().trim_start_matches("[[").trim_end_matches("]]");
                        return inner.to_string();
                    }
                }
                v
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn start_edit(&mut self, field: String, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.commit_edit(window, cx),
                InputEvent::Blur => {
                    this.editing = None;
                    cx.notify();
                }
                _ => {}
            },
        );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.editing = Some((field, input, sub));
        cx.notify();
    }

    fn commit_edit(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some((field, input, _)) = self.editing.take() else {
            return;
        };
        let text = input.read(cx).value().to_string();
        let lore = self.lore.read(cx);
        let Some(name) = lore
            .current
            .zip(lore.vault.as_ref())
            .map(|(i, v)| v.notes[i].rel.clone())
        else {
            return;
        };
        let values: Vec<String> = text
            .split(';')
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .collect();
        let result = self.lore.update(cx, |l, cx| {
            if field == "+new" {
                let (t, n) = text
                    .split_once(':')
                    .ok_or("Write it as  trait: Name  (e.g. character: Tessa Orien)")?;
                let traits: Vec<String> = t
                    .split(',')
                    .map(|x| x.trim().to_lowercase())
                    .filter(|x| !x.is_empty())
                    .collect();
                let new_name = n.trim().to_string();
                l.run(
                    &format!("new {new_name}"),
                    |ops| {
                        ops.create_from(&traits, &new_name, "", vec![], Some(&name))
                            .map(|_| ())
                    },
                    cx,
                )
            } else if field == "+trait" {
                let add: Vec<String> = values.iter().map(|v| v.to_lowercase()).collect();
                l.run(
                    &format!("add trait {}", add.join(", ")),
                    |ops| ops.retype(&name, &add, &[]),
                    cx,
                )
            } else {
                l.run(&format!("set {field}"), |ops| ops.set(&name, &field, &values), cx)
            }
        });
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// Turn a plain mention into a link to the current note.
    fn link_mention(&mut self, m: &Mention, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let Some(v) = lore.vault.as_ref() else { return };
        let Some(i) = lore.current else { return };
        let target = v.notes[i].stem.clone();
        let in_note = v.notes[m.hit.note].rel.clone();
        let (line, said) = (m.hit.line, m.said.clone());
        let result = self.lore.update(cx, |l, cx| {
            l.run(
                &format!("link {said}"),
                |ops| ops.link_mention(&in_note, line, &said, &target),
                cx,
            )
        });
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    fn drop_trait(&mut self, t: String, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let Some(name) = lore
            .current
            .zip(lore.vault.as_ref())
            .map(|(i, v)| v.notes[i].rel.clone())
        else {
            return;
        };
        let result = self.lore.update(cx, |l, cx| {
            l.run(
                &format!("drop trait {t}"),
                |ops| ops.retype(&name, &[], std::slice::from_ref(&t)),
                cx,
            )
        });
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            Err(e) => (false, e),
        });
        cx.notify();
    }
}

/// One clickable link to another note.
/// A link in the panel. One to a note not written yet is shown in italics; clicking it offers to
/// make the note, as a `kind` note when the field says what it links to.
fn link_chip(
    id: impl Into<ElementId>,
    target: String,
    shown: String,
    kind: Option<String>,
    lore: &Entity<Lore>,
    cx: &App,
) -> AnyElement {
    let name = target.split('#').next().unwrap_or(&target).trim().to_string();
    let exists = lore
        .read(cx)
        .vault
        .as_ref()
        .is_none_or(|v| v.resolve(&name).is_some());
    let lore = lore.clone();
    div()
        .id(id.into())
        .text_color(cx.theme().link)
        .when(!exists, |d| d.italic().opacity(0.75))
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(shown)
        .on_click(move |_, window, cx| {
            if !lore.update(cx, |l, cx| l.follow(&target, cx)) {
                let stem = name.rsplit('/').next().unwrap_or(&name).to_string();
                let query = match &kind {
                    Some(k) => format!("{k}: {stem}"),
                    None => stem,
                };
                crate::switcher::open_new_named(lore.clone(), &query, window, cx);
            }
        })
        .into_any_element()
}

/// A field value: its links become chips, anything else is plain text.
fn value_view(key: &str, raw: &str, lore: &Entity<Lore>, cx: &App) -> AnyElement {
    let link_re = regex_link();
    // What kind of note this field links to, when it names just one (for making a missing one).
    let kind = {
        let l = lore.read(cx);
        l.current
            .zip(l.vault.as_ref())
            .and_then(|(i, v)| l.schema.as_ref()?.field(&v.notes[i].components, key))
            .filter(|f| f.to.len() == 1)
            .map(|f| f.to[0].clone())
    };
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
                kind.clone(),
                lore,
                cx,
            ));
        }
        if !found {
            // An inline list (`[language, solaran]`) shows one item per line, without brackets.
            let items = if line.starts_with('[') && !line.starts_with("[[") {
                list_items(line)
            } else {
                vec![line.to_string()]
            };
            for item in items {
                let text = item.trim_matches(|c| c == '\'' || c == '"').to_string();
                if !text.is_empty() && text != "[]" {
                    parts.push(div().child(text).into_any_element());
                }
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
        if let Some(i) = self.lore.read(cx).current
            && self.mentions.as_ref().is_none_or(|(n, _)| *n != i)
            && let Some(v) = self.lore.read(cx).vault.as_ref()
        {
            self.mentions = Some((i, unlinked_mentions(v, i, 50)));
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
            let t = c.clone();
            traits = traits.child(
                h_flex()
                    .id(SharedString::from(format!("trait-{c}")))
                    .gap_0p5()
                    .child(Tag::primary().small().outline().child(c.clone()))
                    .child(
                        div()
                            .id(SharedString::from(format!("drop-{c}")))
                            .text_xs()
                            .cursor_pointer()
                            .text_color(cx.theme().muted_foreground)
                            .hover(|d| d.text_color(cx.theme().danger))
                            .child("×")
                            .on_click(cx.listener(move |this, _, _, cx| this.drop_trait(t.clone(), cx))),
                    ),
            );
        }
        let adding = self
            .editing
            .as_ref()
            .filter(|(f, _, _)| f == "+trait")
            .map(|(_, i, _)| i.clone());
        traits = match adding {
            Some(input) => traits.child(div().w(px(120.)).child(Input::new(&input).xsmall())),
            None => traits.child(
                div()
                    .id("add-trait")
                    .text_xs()
                    .px_1()
                    .cursor_pointer()
                    .text_color(cx.theme().muted_foreground)
                    .hover(|d| d.text_color(cx.theme().foreground))
                    .child("+ trait")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.start_edit("+trait".into(), String::new(), window, cx)
                    })),
            ),
        };
        body = body.child(traits);
        let new_input = self
            .editing
            .as_ref()
            .filter(|(f, _, _)| f == "+new")
            .map(|(_, i, _)| i.clone());
        body = body.child(match new_input {
            Some(input) => div().mt_1().child(Input::new(&input).small()).into_any_element(),
            None => div()
                .id("new-here")
                .mt_1()
                .text_xs()
                .cursor_pointer()
                .text_color(cx.theme().link)
                .hover(|d| d.underline())
                .child("+ New note from here…")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.start_edit("+new".into(), String::new(), window, cx);
                    if let Some((_, input, _)) = &this.editing {
                        input.update(cx, |s, cx| {
                            s.set_placeholder("trait: Name   e.g. character: Tessa Orien", window, cx)
                        });
                    }
                }))
                .into_any_element(),
        });
        if let Some((ok, msg)) = &self.status {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(if *ok {
                        cx.theme().muted_foreground
                    } else {
                        cx.theme().danger
                    })
                    .child(msg.clone()),
            );
        }

        // Fields.
        body = body.child(section("Fields", cx));
        let meta = note.meta.clone();
        let editing = self.editing.as_ref().map(|(f, i, _)| (f.clone(), i.clone()));
        for (k, v) in &meta {
            if k == "components" {
                continue;
            }
            let value = match &editing {
                Some((f, input)) if f == k => Input::new(input).small().into_any_element(),
                _ => value_view(k, v, &lore_e, cx),
            };
            let (key, text) = (k.clone(), self.edit_text(k, v, cx));
            body = body.child(
                h_flex()
                    .id(SharedString::from(format!("field-{k}")))
                    .items_start()
                    .gap_2()
                    .py_0p5()
                    .child(
                        div()
                            .id(SharedString::from(format!("key-{k}")))
                            .w(px(110.))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .text_color(cx.theme().muted_foreground)
                            .hover(|d| d.text_color(cx.theme().foreground))
                            .child(k.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_edit(key.clone(), text.clone(), window, cx)
                            })),
                    )
                    .child(div().flex_1().min_w_0().child(value)),
            );
        }
        body = body.when(editing.is_none(), |b| {
            b.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Click a field name to edit. Lists: separate with ;"),
            )
        });

        // Problems.
        if let Some(list) = lore.problems.get(&note.rel) {
            body = body.child(section("Problems", cx));
            for (kind, msg, warning) in list {
                let color = if *warning {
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
                None,
                &lore_e,
                cx,
            ));
        }

        // Unlinked mentions: notes that name this one without linking it.
        let mentions = self.mentions.as_ref().map(|(_, m)| m.clone()).unwrap_or_default();
        if !mentions.is_empty() {
            body = body.child(section(&format!("Unlinked mentions ({})", mentions.len()), cx));
            for (k, m) in mentions.into_iter().enumerate() {
                let n = &vault.notes[m.hit.note];
                let link = link_chip(
                    SharedString::from(format!("um-{k}")),
                    n.rel.trim_end_matches(".md").to_string(),
                    n.stem.clone(),
                    None,
                    &lore_e,
                    cx,
                );
                let snippet = m.hit.text.clone();
                body = body.child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            h_flex().justify_between().gap_2().child(link).child(
                                Button::new(SharedString::from(format!("um-link-{k}")))
                                    .ghost()
                                    .xsmall()
                                    .label("Link it")
                                    .tooltip(format!("Make “{}” a link to this note", m.said))
                                    .on_click(cx.listener(move |this, _, _, cx| this.link_mention(&m, cx))),
                            ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(snippet),
                        ),
                );
            }
        }

        div()
            .id("details")
            .size_full()
            .overflow_y_scroll()
            .child(body.pb_16())
    }
}
