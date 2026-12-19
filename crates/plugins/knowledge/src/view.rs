//! The Claims panel: for the open note, every claim written in it (its truth, and who tells,
//! believes or doubts it, marked lie / false belief / truth), then the claims elsewhere that the
//! note's person or group holds. Click a name to go there. "See as" shows the note as one of its
//! holders would tell it. "Every claim" lists the whole vault's claims. "Add" writes a new claim,
//! secret or open question into the open note as a callout, ready to fill in.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::Vault;
use lorewright_plugin_ui::{HostRef, MadeView};

use crate::model::{Case, Holder, Knowledge, Truth};

/// Makes the panel for the app.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| ClaimsView::new(host, window, cx)))
}

pub struct ClaimsView {
    focus_handle: FocusHandle,
    host: HostRef,
    knowledge: Option<Knowledge>,
    /// Showing a note as this holder reads it: (note, holder).
    see_as: Option<(usize, Holder)>,
    /// Showing every claim in the vault, not just the open note's.
    all: bool,
    /// What a new claim says, typed before picking what kind it is.
    draft: Entity<InputState>,
    /// How the last "Add" went.
    said: String,
    _subs: Vec<Subscription>,
}

/// What "Add" writes: a claim that's false, a secret truth, or a question left open.
#[derive(Clone, Copy)]
enum NewClaim {
    False,
    Secret,
    Open,
}

impl NewClaim {
    /// The callout's head and its lines after the title.
    fn callout(self) -> (&'static str, &'static str) {
        match self {
            NewClaim::False => ("claim", "> truth:: false\n"),
            NewClaim::Secret => ("truth", ""),
            NewClaim::Open => ("claim", "> truth:: open\n"),
        }
    }
}

/// A block id from a claim's first words: `The well is poisoned` -> `well-is-poisoned`,
/// made unique within `body`.
fn block_id(title: &str, body: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| !matches!(w.as_str(), "the" | "a" | "an"))
        .take(4)
        .collect();
    let base = if words.is_empty() {
        "claim".to_string()
    } else {
        words.join("-")
    };
    let taken = |id: &str| body.contains(&format!("^{id}"));
    let mut id = base.clone();
    let mut n = 2;
    while taken(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// `body` with the new callout at its end.
fn with_claim(body: &str, kind: NewClaim, title: &str) -> String {
    let (head, rest) = kind.callout();
    let id = block_id(title, body);
    let mut out = body.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&format!("> [!{head}] {title} ^{id}\n{rest}"));
    out
}

impl ClaimsView {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| {
                    if ev.vault_changed() {
                        this.knowledge = None;
                    }
                    cx.notify()
                });
            }),
        )];
        ClaimsView {
            focus_handle: cx.focus_handle(),
            host,
            knowledge: None,
            see_as: None,
            all: false,
            draft: cx.new(|cx| InputState::new(window, cx).placeholder("What is claimed or kept secret")),
            said: String::new(),
            _subs: subs,
        }
    }
}

impl EventEmitter<PanelEvent> for ClaimsView {}

impl Focusable for ClaimsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for ClaimsView {
    fn panel_name(&self) -> &'static str {
        "ClaimsView"
    }
}

impl Panel for ClaimsView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Claims"
    }
}

/// The mark each case gets: red for a lie, amber for a false belief, green for the truth.
fn case_colour(c: Case) -> Hsla {
    match c {
        Case::Lie => rgb(0xE0584C).into(),
        Case::FalseBelief => rgb(0xE3A33A).into(),
        Case::Truth | Case::SeesThrough => rgb(0x74B86A).into(),
        Case::AccidentalTruth | Case::DeceptiveTruth => rgb(0x9DBF5A).into(),
        Case::Doubted => rgb(0xA393C8).into(),
        Case::Partly => rgb(0xC9B45A).into(),
        Case::Account | Case::Unaware => rgb(0x9A8F84).into(),
    }
}

fn truth_colour(t: Truth) -> Hsla {
    match t {
        Truth::True => rgb(0x74B86A).into(),
        Truth::False => rgb(0xE0584C).into(),
        Truth::Partly => rgb(0xC9B45A).into(),
        Truth::Open => rgb(0x9A8F84).into(),
    }
}

/// A small coloured word.
fn chip(text: impl Into<SharedString>, colour: Hsla) -> Div {
    div()
        .flex_none()
        .px_1p5()
        .rounded_sm()
        .text_xs()
        .text_color(colour)
        .border_1()
        .border_color(colour.opacity(0.6))
        .bg(colour.opacity(0.12))
        .child(text.into())
}

impl Render for ClaimsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tab = |id: &'static str, label: &'static str, on: bool, all: bool| {
            div()
                .id(id)
                .px_2()
                .rounded_md()
                .text_xs()
                .cursor_pointer()
                .when(on, |d| d.bg(theme.primary).text_color(theme.primary_foreground))
                .when(!on, |d| d.hover(|d| d.bg(theme.secondary_hover)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.all = all;
                    cx.notify()
                }))
        };
        let tabs = h_flex()
            .gap_1()
            .px_2()
            .pt_2()
            .child(tab("claims-note", "This note", !self.all, false))
            .child(tab("claims-all", "Every claim", self.all, true));
        let body = if self.all {
            self.every_claim(cx)
        } else {
            self.note_body(cx)
        };
        let adding = !self.all && self.see_as.is_none() && self.host.current(cx).is_some();
        let add = |id: &'static str, label: &'static str, tip: &'static str, kind: NewClaim| {
            Button::new(id)
                .xsmall()
                .ghost()
                .label(label)
                .tooltip(tip)
                .on_click(cx.listener(move |this, _, window, cx| this.add(kind, window, cx)))
        };
        let form = v_flex()
            .gap_1()
            .px_2()
            .pt_2()
            .child(Input::new(&self.draft).small())
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(div().text_xs().text_color(theme.muted_foreground).child("Add as"))
                    .child(add(
                        "add-false",
                        "Lie or rumour",
                        "A claim that isn't true (truth:: false)",
                        NewClaim::False,
                    ))
                    .child(add(
                        "add-secret",
                        "Secret",
                        "A true thing only the GM knows ([!truth])",
                        NewClaim::Secret,
                    ))
                    .child(add(
                        "add-open",
                        "Open question",
                        "Not settled either way (truth:: open)",
                        NewClaim::Open,
                    )),
            )
            .when(!self.said.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(self.said.clone()),
                )
            });
        v_flex()
            .size_full()
            .child(tabs)
            .when(adding, |d| d.child(form))
            .child(div().flex_1().min_h_0().child(body))
    }
}

impl ClaimsView {
    /// Write the typed claim into the open note as a callout, through the journal (Undo takes it
    /// back). Who tells or believes it is filled in on the note afterwards.
    fn add(&mut self, kind: NewClaim, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.draft.read(cx).value().trim().to_string();
        if title.is_empty() {
            self.said = "Type what is claimed first, then pick what it is.".into();
            cx.notify();
            return;
        }
        let (Some(v), Some(n)) = (self.host.vault(cx), self.host.current(cx)) else {
            return;
        };
        let name = v.notes[n].stem.clone();
        let body = with_claim(&v.notes[n].body, kind, &title);
        let done = self.host.run(
            &format!("claims: add \"{title}\" to {name}"),
            Box::new(move |ops: &mut lorewright_core::ops::Ops| ops.set_body(&name, &body)),
            cx,
        );
        self.said = match done {
            Ok(_) => "Added at the end of the note. Add who tells it there, e.g. \
                      told_by:: [[Name]] (lie). Undo takes it back."
                .into(),
            Err(e) => format!("Not added: {e}"),
        };
        if self.said.starts_with("Added") {
            self.draft.update(cx, |d, cx| d.set_value("", window, cx));
        }
        cx.notify();
    }

    /// Every claim in the vault, note by note: its truth, whether it's secret, and how many hold
    /// it as a lie, a false belief or the truth. Click one to open its note.
    fn every_claim(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let Some(v) = host.vault(cx) else {
            return div().into_any_element();
        };
        let k = self.knowledge.get_or_insert_with(|| Knowledge::of(v));
        if k.claims.is_empty() {
            return div()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(
                    "No claims in this vault yet. Plain text is true: mark lies, false beliefs \
                     and secrets with [!claim] and [!truth] callouts.",
                )
                .into_any_element();
        }
        let mut order: Vec<usize> = (0..k.claims.len()).collect();
        order.sort_by(|&a, &b| {
            (&v.notes[k.claims[a].note].stem, k.claims[a].line)
                .cmp(&(&v.notes[k.claims[b].note].stem, k.claims[b].line))
        });
        let mut list = v_flex().gap_1().p_2();
        let mut last = None;
        for ci in order {
            let c = &k.claims[ci];
            if last != Some(c.note) {
                last = Some(c.note);
                list = list.child(
                    div()
                        .pt_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(v.notes[c.note].stem.to_uppercase()),
                );
            }
            let mut counts: std::collections::BTreeMap<&'static str, usize> = Default::default();
            for s in k.stances(ci).0.into_values() {
                *counts.entry(Case::of(c.truth, s).word()).or_default() += 1;
            }
            let summary = counts
                .iter()
                .map(|(w, n)| format!("{n} {w}"))
                .collect::<Vec<_>>()
                .join(" · ");
            let note = c.note;
            list = list.child(
                v_flex()
                    .id(("every-claim", ci))
                    .gap_0p5()
                    .p_2()
                    .rounded_md()
                    .bg(theme.secondary)
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.all = false;
                        this.host.open_note(note, cx)
                    }))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().text_sm().child(if c.title.is_empty() {
                                c.key(v)
                            } else {
                                c.title.clone()
                            }))
                            .when(c.secret(), |d| d.child(chip("secret", theme.muted_foreground)))
                            .child(chip(c.truth.word(), truth_colour(c.truth))),
                    )
                    .when(!summary.is_empty(), |d| {
                        d.child(div().text_xs().text_color(theme.muted_foreground).child(summary))
                    }),
            );
        }
        div()
            .id("every-claim-scroll")
            .size_full()
            .overflow_y_scroll()
            .child(list)
            .into_any_element()
    }

    fn note_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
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
        let (Some(v), Some(n)) = (host.vault(cx), host.current(cx)) else {
            return muted("Open a note to see its claims.".into());
        };
        let k = self.knowledge.get_or_insert_with(|| Knowledge::of(v));
        if let Some((sn, h)) = &self.see_as
            && *sn == n
        {
            let text = crate::render::view_as(v, k, h, n);
            let mut page =
                v_flex().gap_0p5().p_2().child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .pb_2()
                        .child(
                            div().flex_1().text_xs().text_color(theme.muted_foreground).child(
                                format!("{} AS {} TELLS IT", v.notes[n].stem, h.name(v)).to_uppercase(),
                            ),
                        )
                        .child(
                            div()
                                .id("see-as-close")
                                .px_2()
                                .rounded_md()
                                .text_xs()
                                .cursor_pointer()
                                .bg(theme.secondary)
                                .hover(|d| d.bg(theme.secondary_hover))
                                .child("Back")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.see_as = None;
                                    cx.notify()
                                })),
                        ),
                );
            // The frontmatter as plain `field: value` lines, without its fences or components.
            let mut fm = false;
            for (i, l) in text.lines().enumerate() {
                if l == "---" && (i == 0 || fm) {
                    fm = i == 0;
                    continue;
                }
                if fm && l.starts_with("components:") {
                    continue;
                }
                page = page.child(
                    div()
                        .text_sm()
                        .min_h(px(14.))
                        .when(l.starts_with('#'), |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(l.to_string()),
                );
            }
            return div()
                .id("see-as-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(page)
                .into_any_element();
        }
        let on = k.on(n);
        let me = Holder::Note(n);
        let held: Vec<usize> = (0..k.claims.len())
            .filter(|&c| k.claims[c].note != n && k.stance_of(v, &me, c).0 != crate::model::Stance::UNAWARE)
            .collect();
        if on.is_empty() && held.is_empty() {
            return muted(format!(
                "{} has no claims. Plain text is true: mark lies, false beliefs and secrets with \
                 [!claim] and [!truth] callouts.",
                v.notes[n].stem
            ));
        }

        let name_link = |v: &Vault, h: &Holder, id: (&'static str, usize)| {
            let label = h.name(v);
            match h {
                Holder::Note(i) => {
                    let i = *i;
                    div()
                        .id(id)
                        .text_sm()
                        .text_color(theme.link)
                        .cursor_pointer()
                        .hover(|d| d.underline())
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| this.host.open_note(i, cx)))
                        .into_any_element()
                }
                Holder::Name(_) => div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(label)
                    .into_any_element(),
            }
        };

        let mut list = v_flex().gap_3().p_2();
        // Everyone with a stance on a claim here: each can be "seen as".
        let mut holders: Vec<Holder> = Vec::new();
        for &ci in &on {
            for h in k.stances(ci).0.into_keys() {
                if !holders.contains(&h) {
                    holders.push(h);
                }
            }
        }
        if !holders.is_empty() {
            let mut row = h_flex().flex_wrap().gap_1().items_center().child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .mr_1()
                    .child("SEE AS"),
            );
            for (i, h) in holders.into_iter().enumerate() {
                let label = h.name(v);
                row = row.child(
                    div()
                        .id(("see-as", i))
                        .px_2()
                        .rounded_md()
                        .text_xs()
                        .cursor_pointer()
                        .bg(theme.secondary)
                        .hover(|d| d.bg(theme.secondary_hover))
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.see_as = Some((n, h.clone()));
                            cx.notify()
                        })),
                );
            }
            list = list.child(row);
        }
        if !on.is_empty() {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("CLAIMS HERE"),
            );
        }
        let mut row_id = 0usize;
        for ci in on {
            let c = &k.claims[ci];
            let (stances, mixed) = k.stances(ci);
            let mut card = v_flex()
                .gap_1()
                .p_2()
                .rounded_md()
                .bg(theme.secondary)
                .border_1()
                .border_color(theme.border)
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if c.title.is_empty() {
                                    c.key(v)
                                } else {
                                    c.title.clone()
                                }),
                        )
                        .when(c.secret(), |d| d.child(chip("secret", theme.muted_foreground)))
                        .child(chip(c.truth.word(), truth_colour(c.truth))),
                )
                .when(!c.text.is_empty(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(c.text.clone()),
                    )
                });
            for (h, s) in stances {
                row_id += 1;
                let (word, colour) = if mixed.contains(&h) {
                    ("mixed".to_string(), theme.danger)
                } else {
                    let case = Case::of(c.truth, s);
                    (case.word().to_string(), case_colour(case))
                };
                card = card.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(name_link(v, &h, ("holder", row_id)))
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(s.words()),
                        )
                        .child(chip(word, colour)),
                );
            }
            list = list.child(card);
        }
        if !held.is_empty() {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} HOLDS", v.notes[n].stem.to_uppercase())),
            );
            for ci in held {
                let c = &k.claims[ci];
                let (s, via) = k.stance_of(v, &me, ci);
                let case = Case::of(c.truth, s);
                let note = c.note;
                row_id += 1;
                let via = via
                    .map(|g| format!(" · as {} teaches", v.notes[g].stem))
                    .unwrap_or_default();
                list = list.child(
                    v_flex()
                        .id(("held", row_id))
                        .gap_0p5()
                        .p_2()
                        .rounded_md()
                        .bg(theme.secondary)
                        .cursor_pointer()
                        .hover(|d| d.bg(theme.secondary_hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.host.open_note(note, cx)))
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().flex_1().text_sm().child(if c.title.is_empty() {
                                    c.key(v)
                                } else {
                                    c.title.clone()
                                }))
                                .child(chip(case.word(), case_colour(case))),
                        )
                        .child(div().text_xs().text_color(theme.muted_foreground).child(format!(
                            "{} · {}{via}",
                            v.notes[note].stem,
                            s.words()
                        ))),
                );
            }
        }
        div()
            .id("claims-scroll")
            .size_full()
            .overflow_y_scroll()
            .child(list)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{NewClaim, block_id, with_claim};

    #[test]
    fn new_claims_get_their_own_ids() {
        assert_eq!(block_id("The well is poisoned!", ""), "well-is-poisoned");
        assert_eq!(
            block_id("The well is poisoned", "x ^well-is-poisoned"),
            "well-is-poisoned-2"
        );
        assert_eq!(block_id("??", ""), "claim");
        assert_eq!(
            with_claim("Text.\n", NewClaim::False, "She drowned"),
            "Text.\n\n> [!claim] She drowned ^she-drowned\n> truth:: false\n"
        );
        assert_eq!(
            with_claim("", NewClaim::Secret, "He lives"),
            "> [!truth] He lives ^he-lives\n"
        );
    }
}
