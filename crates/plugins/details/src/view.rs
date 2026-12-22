//! Right panel: the current note's traits, fields, problems and backlinks.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::search::{Mention, unlinked_mentions};

use lorewright_plugin_ui::dialog;
use lorewright_plugin_ui::{Ask, HostEvent, HostRef, MadeView};

use crate::form::{self, Control, Row, link_name, link_shown};

/// Make the panel, once, when the app starts.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| Details::new(host, cx)))
}

pub struct Details {
    focus_handle: FocusHandle,
    host: HostRef,
    backlinks: Option<(usize, Vec<usize>)>,
    /// Notes that name the current one in plain text, worked out once per note.
    mentions: Option<(usize, Vec<Mention>)>,
    /// The form's text boxes, by field (`+add:<field>` adds to a list), for the note `boxes_for`, each
    /// with what the note said when it was last filled in.
    boxes: HashMap<String, (Entity<InputState>, String)>,
    boxes_for: Option<String>,
    box_subs: Vec<Subscription>,
    /// What the last edit did, or why it was refused.
    status: Option<(bool, String)>,
    _subs: Vec<Subscription>,
}

impl Details {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this: &mut Self, cx| {
                    this.backlinks = None;
                    this.mentions = None;
                    if matches!(ev, HostEvent::NoteOpened | HostEvent::VaultOpened) {
                        this.status = None;
                    }
                    if matches!(ev, HostEvent::NoteOpened) {
                        this.leave_boxes(cx);
                    }
                    cx.notify();
                });
            }),
        )];
        Details {
            focus_handle: cx.focus_handle(),
            host,
            backlinks: None,
            mentions: None,
            boxes: HashMap::new(),
            boxes_for: None,
            box_subs: Vec::new(),
            status: None,
            _subs: subs,
        }
    }

    /// The current note's path, to name it in commands.
    fn current_rel(&self, cx: &App) -> Option<String> {
        self.host
            .current(cx)
            .zip(self.host.vault(cx))
            .and_then(|(i, v)| v.notes.get(i))
            .map(|n| n.rel.clone())
    }

    /// Make one change to the current note through the transaction layer (checked, journalled,
    /// undoable), and say how it went.
    fn change(
        &mut self,
        label: String,
        f: impl FnOnce(&mut lorewright_core::ops::Ops, &str) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let Some(rel) = self.current_rel(cx) else { return };
        let result = self.host.run(&label, Box::new(|ops| f(ops, &rel)), cx);
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    fn set_field(&mut self, field: &str, values: Vec<String>, cx: &mut Context<Self>) {
        let f = field.to_string();
        self.change(format!("set {f}"), move |ops, rel| ops.set(rel, &f, &values), cx);
    }

    fn add_item(&mut self, field: &str, item: String, cx: &mut Context<Self>) {
        let f = field.to_string();
        self.change(
            format!("add to {f}"),
            move |ops, rel| ops.add(rel, &f, &[item]),
            cx,
        );
    }

    fn remove_item(&mut self, field: &str, item: String, cx: &mut Context<Self>) {
        let f = field.to_string();
        self.change(
            format!("remove from {f}"),
            move |ops, rel| ops.remove(rel, &f, &[item]),
            cx,
        );
    }

    /// The text box for `key`, made the first time it is drawn for this note.
    fn text_box(
        &mut self,
        key: &str,
        initial: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some((b, said)) = self.boxes.get_mut(key) {
            // Show what is saved, when that is new, unless the box is being typed in. Not whenever
            // the two differ: a box just left is drawn once before it hears so and saves its text.
            if said != initial && !b.read(cx).focus_handle(cx).is_focused(window) {
                *said = initial.to_string();
                let v = initial.to_string();
                b.update(cx, |s, cx| s.set_value(v, window, cx));
            }
            return b.clone();
        }
        let (init, ph) = (initial.to_string(), placeholder.to_string());
        let b = cx.new(|cx| InputState::new(window, cx).default_value(init).placeholder(ph));
        let k = key.to_string();
        self.box_subs.push(cx.subscribe_in(
            &b,
            window,
            move |this: &mut Self, s, ev: &InputEvent, window, cx| {
                let enter = matches!(ev, InputEvent::PressEnter { .. });
                if enter || matches!(ev, InputEvent::Blur) {
                    let text = s.read(cx).value().trim().to_string();
                    this.commit_box(&k, text, enter, s.clone(), window, cx);
                }
            },
        ));
        self.boxes
            .insert(key.to_string(), (b.clone(), initial.to_string()));
        b
    }

    /// A box was left or Enter was pressed in it: save what it says, if it changed and fits.
    fn commit_box(
        &mut self,
        key: &str,
        text: String,
        enter: bool,
        input: Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(field) = key.strip_prefix("+add:") {
            // Adding to a list goes on Enter only, so clicking away doesn't add half a word.
            if enter && !text.is_empty() {
                self.add_item(field, text, cx);
                input.update(cx, |s, cx| s.set_value("", window, cx));
            }
            return;
        }
        if let Some(rel) = self.boxes_for.clone() {
            self.save_box(&rel, key, text, cx);
        }
    }

    /// Another note was opened, perhaps with text still in a box: save it to the note it was typed
    /// for, once the opening is done.
    fn leave_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(rel) = self.boxes_for.clone() else { return };
        let typed: Vec<(String, String)> = (self.boxes.iter())
            .filter(|(key, (b, said))| !key.starts_with("+add:") && b.read(cx).value() != said.as_str())
            .map(|(key, (b, _))| (key.clone(), b.read(cx).value().trim().to_string()))
            .collect();
        if typed.is_empty() {
            return;
        }
        let me = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = me.update(cx, |this, cx| {
                for (key, text) in typed {
                    this.save_box(&rel, &key, text, cx);
                }
            });
        });
    }

    /// Save a box's text to the note it belongs to, if it changed and fits.
    fn save_box(&mut self, rel: &str, key: &str, text: String, cx: &mut Context<Self>) {
        let row = {
            let Some(note) = (self.host.vault(cx)).and_then(|v| v.notes.iter().find(|n| n.rel == rel)) else {
                return;
            };
            Row::of(note, self.host.schema(cx), key)
        };
        if text == row.text() {
            return;
        }
        let result = match row.control.refuses(key, &text) {
            Some(why) => Err(why),
            None => {
                let values = if text.is_empty() { vec![] } else { vec![text] };
                self.host.run(
                    &format!("set {key}"),
                    Box::new(|ops| ops.set(rel, key, &values)),
                    cx,
                )
            }
        };
        let elsewhere = self.current_rel(cx).is_none_or(|now| now != rel);
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            // Another note is open by now, so say whose text it was.
            Err(e) if elsewhere => (false, format!("{rel}: {e}")),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// Pick a note for a link field: replaces a single link, adds to a list of links.
    fn pick_link(
        &mut self,
        field: String,
        kinds: Vec<String>,
        many: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let title = form::pick_title(&field, &kinds);
        let on_pick: dialog::OnPick = Rc::new(move |name, _, cx| {
            let f = field.clone();
            // As a link, since a field of plain text can hold one too.
            let name = format!("[[{name}]]");
            let _ = me.update(cx, |this, cx| {
                if many {
                    this.add_item(&f, name, cx)
                } else {
                    this.set_field(&f, vec![name], cx)
                }
            });
        });
        dialog::pick_note(self.host.clone(), &title, kinds, on_pick, window, cx);
    }

    /// "+ trait": choose a trait to add; its fields arrive empty, ready to fill.
    fn pick_trait(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self
            .host
            .current(cx)
            .zip(self.host.vault(cx))
            .and_then(|(i, v)| v.notes.get(i))
        else {
            return;
        };
        let items = form::traits_to_add(note, self.host.schema(cx));
        let me = cx.entity().downgrade();
        let on_pick: dialog::OnPick = Rc::new(move |t, _, cx| {
            let _ = me.update(cx, |this, cx| {
                this.change(
                    format!("add trait {t}"),
                    move |ops, rel| ops.retype(rel, &[t], &[]),
                    cx,
                )
            });
        });
        dialog::pick_from_list("Add a trait", items, on_pick, window, cx);
    }

    /// Turn a plain mention into a link to the current note.
    fn link_mention(&mut self, m: &Mention, cx: &mut Context<Self>) {
        let Some(v) = self.host.vault(cx) else { return };
        let Some(i) = self.host.current(cx) else { return };
        let target = v.notes[i].stem.clone();
        let in_note = v.notes[m.hit.note].rel.clone();
        let (line, said) = (m.hit.line, m.said.clone());
        let result = self.host.run(
            &format!("link {said}"),
            Box::new(|ops| ops.link_mention(&in_note, line, &said, &target)),
            cx,
        );
        self.status = Some(match result {
            Ok(msg) => (true, msg),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    fn drop_trait(&mut self, t: String, cx: &mut Context<Self>) {
        self.change(
            format!("drop trait {t}"),
            move |ops, rel| ops.retype(rel, &[], std::slice::from_ref(&t)),
            cx,
        );
    }

    /// One field of the form: its name, then the control its type calls for.
    fn field_row(&mut self, line: Row, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let host_e = self.host.clone();
        let key = line.field.as_str();
        let id = |what: &str| SharedString::from(format!("{what}-{key}"));
        let (items, now) = (line.items(), line.text());
        let value: AnyElement = match &line.control {
            Control::Choice(values) => {
                let (values, k, me) = (values.clone(), key.to_string(), cx.entity().downgrade());
                let button = Button::new(id("choice"))
                    .outline()
                    .xsmall()
                    .dropdown_caret(true)
                    .label(if now.is_empty() {
                        "Choose…".to_string()
                    } else {
                        now.clone()
                    })
                    .dropdown_menu(move |mut menu, _, _| {
                        for v in &values {
                            let (v2, k2, me2) = (v.clone(), k.clone(), me.clone());
                            menu = menu.item(PopupMenuItem::new(v.clone()).checked(*v == now).on_click(
                                move |_, _, cx| {
                                    let _ =
                                        me2.update(cx, |this, cx| this.set_field(&k2, vec![v2.clone()], cx));
                                },
                            ));
                        }
                        let (k2, me2) = (k.clone(), me.clone());
                        menu.separator()
                            .item(PopupMenuItem::new("None").on_click(move |_, _, cx| {
                                let _ = me2.update(cx, |this, cx| this.set_field(&k2, vec![], cx));
                            }))
                    });
                // As wide as its words, like the other values, not stretched across the column.
                h_flex().child(button).into_any_element()
            }
            Control::Link(kinds) | Control::Links(kinds) => {
                let many = matches!(line.control, Control::Links(_));
                let mut col = v_flex().gap_0p5();
                for (n, item) in items.iter().enumerate() {
                    let name = link_name(item);
                    let shown = link_shown(item);
                    let kind = (kinds.len() == 1).then(|| kinds[0].clone());
                    let (k, it) = (key.to_string(), item.clone());
                    col = col.child(
                        h_flex()
                            .gap_1()
                            .child(link_chip(
                                SharedString::from(format!("f-{key}-{n}")),
                                name,
                                shown,
                                kind,
                                &host_e,
                                cx,
                            ))
                            .child(
                                div()
                                    .id(SharedString::from(format!("x-{key}-{n}")))
                                    .text_xs()
                                    .cursor_pointer()
                                    .text_color(theme.muted_foreground)
                                    .hover(|d| d.text_color(theme.danger))
                                    .child("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if many {
                                            this.remove_item(&k, it.clone(), cx)
                                        } else {
                                            this.set_field(&k, vec![], cx)
                                        }
                                    })),
                            ),
                    );
                }
                let label = match (many, items.is_empty()) {
                    (true, _) => "+ add",
                    (false, true) => "+ choose",
                    (false, false) => "change",
                };
                let (k, kinds) = (key.to_string(), kinds.clone());
                col.child(
                    div()
                        .id(id("pick"))
                        .text_xs()
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .hover(|d| d.text_color(theme.foreground))
                        .child(label)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.pick_link(k.clone(), kinds.clone(), many, window, cx)
                        })),
                )
                .into_any_element()
            }
            Control::List => {
                let mut col = v_flex().gap_0p5();
                for (n, item) in items.iter().enumerate() {
                    let (k, it) = (key.to_string(), item.clone());
                    col = col.child(
                        h_flex().gap_1().child(div().child(item.clone())).child(
                            div()
                                .id(SharedString::from(format!("x-{key}-{n}")))
                                .text_xs()
                                .cursor_pointer()
                                .text_color(theme.muted_foreground)
                                .hover(|d| d.text_color(theme.danger))
                                .child("×")
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.remove_item(&k, it.clone(), cx)),
                                ),
                        ),
                    );
                }
                let add = self.text_box(&format!("+add:{key}"), "", "Add, then Enter", window, cx);
                col.child(Input::new(&add).xsmall()).into_any_element()
            }
            Control::Number | Control::Date | Control::Text => {
                let ph = match line.control {
                    Control::Number => "A number",
                    Control::Date => "YYYY-MM-DD",
                    _ => "",
                };
                let b = self.text_box(key, &now, ph, window, cx);
                Input::new(&b).xsmall().into_any_element()
            }
        };
        h_flex()
            .id(id("field"))
            .items_start()
            .gap_2()
            .py_0p5()
            .child(
                div()
                    .w(px(110.))
                    .flex_shrink_0()
                    .pt_0p5()
                    .truncate()
                    .text_color(if line.raw.is_some() {
                        theme.muted_foreground
                    } else {
                        theme.muted_foreground.opacity(0.7)
                    })
                    .child(key.to_string()),
            )
            .child(div().flex_1().min_w_0().child(value))
            .into_any_element()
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
    host: &HostRef,
    cx: &App,
) -> AnyElement {
    let name = target.split('#').next().unwrap_or(&target).trim().to_string();
    let exists = host.vault(cx).is_none_or(|v| v.resolve(&name).is_some());
    let host = host.clone();
    div()
        .id(id.into())
        .text_color(cx.theme().link)
        .when(!exists, |d| d.italic().opacity(0.75))
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(shown)
        .on_click(move |_, window, cx| {
            if !follow(&host, &target, cx) {
                let stem = name.rsplit('/').next().unwrap_or(&name).to_string();
                let query = match &kind {
                    Some(k) => format!("{k}: {stem}"),
                    None => stem,
                };
                host.ask(Ask::NewNamed(query), window, cx);
            }
        })
        .into_any_element()
}

/// Open a link target (`Name`, `Folder/Name`, `Name#Heading`). False if it isn't a note.
fn follow(host: &HostRef, target: &str, cx: &mut App) -> bool {
    let target = target.split(['#', '^', '|']).next().unwrap_or(target).trim();
    match host.vault(cx).and_then(|v| v.resolve(target)) {
        Some(lorewright_core::vault::Target::Note(i)) => {
            host.open_note(i, cx);
            true
        }
        _ => false,
    }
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host_e = self.host.clone();
        if let Some(i) = self.host.current(cx)
            && self.backlinks.as_ref().is_none_or(|(n, _)| *n != i)
            && let Some(v) = self.host.vault(cx)
        {
            self.backlinks = Some((i, v.backlinks(i)));
        }
        if let Some(i) = self.host.current(cx)
            && self.mentions.as_ref().is_none_or(|(n, _)| *n != i)
            && let Some(v) = self.host.vault(cx)
        {
            self.mentions = Some((i, unlinked_mentions(v, i, 50)));
        }
        let host = self.host.clone();
        let mut body = v_flex().p_3().gap_1().text_sm();
        let (Some(vault), Some(i)) = (host.vault(cx), host.current(cx)) else {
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
        if note.traits.is_empty() {
            traits = traits.child(Tag::warning().small().child("no traits"));
        }
        for c in &note.traits {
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
        traits = traits.child(
            div()
                .id("add-trait")
                .text_xs()
                .px_1()
                .cursor_pointer()
                .text_color(cx.theme().muted_foreground)
                .hover(|d| d.text_color(cx.theme().foreground))
                .child("+ trait")
                .on_click(cx.listener(|this, _, window, cx| this.pick_trait(window, cx))),
        );
        body = body.child(traits);
        body = body.child(
            div()
                .id("new-here")
                .mt_1()
                .text_xs()
                .cursor_pointer()
                .text_color(cx.theme().link)
                .hover(|d| d.underline())
                .child("+ New note from here…")
                .on_click(cx.listener(|this, _, window, cx| {
                    let from = this.current_rel(cx);
                    this.host.ask(Ask::NewNote { like: from }, window, cx)
                })),
        );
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

        // Fields: a form. What the note has, in its order; then its traits' fields still empty.
        if self.boxes_for.as_deref() != Some(note.rel.as_str()) {
            self.boxes.clear();
            self.box_subs.clear();
            self.boxes_for = Some(note.rel.clone());
        }
        let (rows, empty) = form::rows(note, host.schema(cx));
        body = body.child(section("Fields", cx));
        for line in rows {
            let row = self.field_row(line, window, cx);
            body = body.child(row);
        }
        if !empty.is_empty() {
            body = body.child(section("Still to fill", cx));
            for line in empty {
                let row = self.field_row(line, window, cx);
                body = body.child(row);
            }
        }
        let Some(vault) = host.vault(cx) else {
            return div().id("details").size_full().child(body);
        };
        let note = &vault.notes[i];

        // Problems.
        let list = host.findings(&note.rel, cx);
        if !list.is_empty() {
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
                &host_e,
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
                    &host_e,
                    cx,
                );
                let snippet = lorewright_core::search::readable(&m.hit.text);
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

        div().id("details").size_full().overflow_y_scroll().child(body)
    }
}
