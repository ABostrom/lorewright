//! The New note dialog: a name, its traits (the ones that fit where it was made from first), the
//! folder, and the fields it starts with when made from another note (a character made from a
//! house starts in that house). Made through the transaction layer, so Undo takes it back.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::ops::Ops;

use crate::state::Lore;

/// How many traits show as buttons; the rest are behind "More…".
const SHOWN: usize = 12;

pub struct NewNote {
    lore: Entity<Lore>,
    name: Entity<InputState>,
    folder: Entity<InputState>,
    /// The note it is made from (path), and whether to fill in from it.
    from: Option<String>,
    use_from: bool,
    /// Traits offered as buttons, best first, and the ones chosen (in order: the first files it).
    offered: Vec<String>,
    chosen: Vec<String>,
    /// The folder last suggested, so a folder the user typed isn't overwritten.
    suggested: String,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

/// Traits whose link fields point at a note with `traits`: what you'd make from it. A house
/// offers character; a region offers settlement.
pub fn fitting(lore: &Lore, traits: &[String]) -> Vec<String> {
    let Some(schema) = lore.schema.as_ref() else {
        return Vec::new();
    };
    let used = usage(lore);
    let mut fit: Vec<&String> = schema
        .traits
        .values()
        .filter(|t| {
            t.fields
                .values()
                .any(|f| f.kind.contains("link") && f.to.iter().any(|k| traits.contains(k)))
        })
        .map(|t| &t.name)
        .collect();
    fit.sort_by_key(|t| std::cmp::Reverse(used.get(*t).copied().unwrap_or(0)));
    fit.into_iter().cloned().collect()
}

/// How many notes have each trait first.
fn usage(lore: &Lore) -> std::collections::HashMap<String, usize> {
    let mut used = std::collections::HashMap::new();
    if let Some(v) = lore.vault.as_ref() {
        for n in &v.notes {
            if let Some(c) = n.components.first() {
                *used.entry(c.clone()).or_default() += 1;
            }
        }
    }
    used
}

impl NewNote {
    fn new(
        lore: Entity<Lore>,
        from: Option<String>,
        use_from: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Its name"));
        let folder = cx.new(|cx| InputState::new(window, cx).placeholder("The top of the vault"));
        let (offered, chosen) = {
            let l = lore.read(cx);
            let from_traits = from
                .as_ref()
                .and_then(|r| l.vault.as_ref()?.notes.iter().find(|n| &n.rel == r))
                .map(|n| n.components.clone())
                .unwrap_or_default();
            let fit = fitting(l, &from_traits);
            let used = usage(l);
            let mut rest: Vec<String> = l
                .schema
                .as_ref()
                .map(|s| s.traits.keys().filter(|k| !fit.contains(k)).cloned().collect())
                .unwrap_or_default();
            rest.sort_by_key(|t| std::cmp::Reverse(used.get(t).copied().unwrap_or(0)));
            let chosen = fit.first().cloned().into_iter().collect::<Vec<_>>();
            (
                fit.into_iter().chain(rest).take(SHOWN).collect::<Vec<_>>(),
                chosen,
            )
        };
        let subs = vec![cx.subscribe_in(
            &name,
            window,
            |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.make(window, cx),
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                _ => {}
            },
        )];
        let mut this = NewNote {
            lore,
            name,
            folder,
            from,
            use_from,
            offered,
            chosen,
            suggested: String::new(),
            error: None,
            _subs: subs,
        };
        this.suggest_folder(window, cx);
        this
    }

    /// The folder and starting fields, as the note would be made now.
    fn plan(&self, cx: &App) -> (String, Vec<(String, Vec<String>)>) {
        let l = self.lore.read(cx);
        let (Some(vault), Some(first)) = (l.vault.as_ref(), self.chosen.first()) else {
            return (String::new(), Vec::new());
        };
        let ops = Ops::new(vault, l.schema.as_ref(), "new note");
        if self.use_from
            && let Some(from) = &self.from
            && let Ok((dir, fields)) = ops.context(first, from)
        {
            return (dir, fields);
        }
        // Where notes of this kind mostly live.
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for n in vault.notes.iter().filter(|n| n.components.first() == Some(first)) {
            *counts.entry(ops.kind_folder(&n.rel)).or_default() += 1;
        }
        let dir = counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(d, _)| d)
            .unwrap_or_default();
        (dir, Vec::new())
    }

    /// Put the suggested folder in the box, unless the user has typed their own.
    fn suggest_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (dir, _) = self.plan(cx);
        let now = self.folder.read(cx).value().to_string();
        if now.is_empty() || now == self.suggested {
            self.folder
                .update(cx, |s, cx| s.set_value(dir.clone(), window, cx));
        }
        self.suggested = dir;
        cx.notify();
    }

    fn toggle(&mut self, t: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.chosen.iter().position(|c| *c == t) {
            self.chosen.remove(i);
        } else {
            self.chosen.push(t.clone());
            if !self.offered.contains(&t) {
                self.offered.push(t);
            }
        }
        self.suggest_folder(window, cx);
    }

    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.error = Some("Give it a name".into());
            cx.notify();
            return;
        }
        let folder = self.folder.read(cx).value().trim().trim_matches('/').to_string();
        let traits = self.chosen.clone();
        let from = self.from.clone().filter(|_| self.use_from && !traits.is_empty());
        let result = self.lore.update(cx, |l, cx| {
            l.run(
                &format!("new {name}"),
                |ops| {
                    ops.create_from(&traits, &name, &folder, vec![], from.as_deref())
                        .map(|_| ())
                },
                cx,
            )
        });
        match result {
            Ok(msg) => {
                window.close_dialog(cx);
                self.lore.update(cx, |l, cx| {
                    if let Some(i) = l.current {
                        l.edit_note(i, cx);
                    }
                });
                window.push_notification(msg, cx);
            }
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }

    fn more_traits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items: Vec<(String, String)> = self
            .lore
            .read(cx)
            .schema
            .as_ref()
            .map(|s| {
                s.traits
                    .values()
                    .filter(|t| !self.chosen.contains(&t.name))
                    .map(|t| {
                        (
                            t.name.clone(),
                            t.fields.keys().take(4).cloned().collect::<Vec<_>>().join(", "),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The list opens over this dialog, so close it first and come back.
        let (lore, from, use_from, name) = (
            self.lore.clone(),
            self.from.clone(),
            self.use_from,
            self.name.read(cx).value().to_string(),
        );
        let chosen = self.chosen.clone();
        let back: crate::note_picker::OnPick = Rc::new(move |t, window, cx| {
            let (lore, from, name) = (lore.clone(), from.clone(), name.clone());
            let mut chosen = chosen.clone();
            if !chosen.contains(&t) {
                chosen.push(t);
            }
            open_with(lore, from, use_from, chosen, name, window, cx);
        });
        window.close_dialog(cx);
        crate::note_picker::open_list("Add a trait", items, back, window, cx);
    }
}

impl Render for NewNote {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (_, fields) = self.plan(cx);
        let from_stem = self.from.as_ref().map(|r| {
            r.rsplit('/')
                .next()
                .unwrap_or(r)
                .trim_end_matches(".md")
                .to_string()
        });
        let traits = h_flex()
            .flex_wrap()
            .gap_1()
            .children(self.offered.iter().enumerate().map(|(k, t)| {
                let on = self.chosen.contains(t);
                let t2 = t.clone();
                Button::new(("trait", k))
                    .xsmall()
                    .map(|b| if on { b.primary() } else { b.outline() })
                    .label(t.clone())
                    .on_click(cx.listener(move |this, _, window, cx| this.toggle(t2.clone(), window, cx)))
            }))
            .child(
                Button::new("more-traits")
                    .ghost()
                    .xsmall()
                    .label("More…")
                    .on_click(cx.listener(|this, _, window, cx| this.more_traits(window, cx))),
            );
        let label = |s: &str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(s.to_string())
        };
        v_flex()
            .gap_2()
            .child(Input::new(&self.name))
            .child(label("What it is (the first one decides its folder)"))
            .child(traits)
            .when_some(from_stem, |d, stem| {
                d.child(
                    h_flex().gap_2().items_center().child(
                        Button::new("use-from")
                            .xsmall()
                            .map(|b| if self.use_from { b.primary() } else { b.outline() })
                            .label(format!("Fill in from {stem}"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.use_from = !this.use_from;
                                this.suggest_folder(window, cx);
                            })),
                    ),
                )
            })
            .when(!fields.is_empty(), |d| {
                let text = fields
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", v.join(", ")))
                    .collect::<Vec<_>>()
                    .join("   ");
                d.child(label("Starts with")).child(div().text_sm().child(text))
            })
            .child(label("Folder, under docs/"))
            .child(Input::new(&self.folder).small())
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(theme.danger).child(e))
            })
            .child(
                h_flex().justify_end().child(
                    Button::new("make-note")
                        .primary()
                        .label("Make the note")
                        .on_click(cx.listener(|this, _, window, cx| this.make(window, cx))),
                ),
            )
    }
}

/// Open the dialog. `from` (a note's path) is the note it is made from, if any: its fitting
/// traits come first, and the new note can fill in from it.
pub fn open(lore: Entity<Lore>, from: Option<String>, window: &mut Window, cx: &mut App) {
    let use_from = from.is_some();
    open_with(lore, from, use_from, Vec::new(), String::new(), window, cx);
}

fn open_with(
    lore: Entity<Lore>,
    from: Option<String>,
    use_from: bool,
    chosen: Vec<String>,
    name: String,
    window: &mut Window,
    cx: &mut App,
) {
    if lore.read(cx).vault.is_none() {
        return;
    }
    let view = cx.new(|cx| {
        let mut v = NewNote::new(lore, from, use_from, window, cx);
        if !chosen.is_empty() {
            for t in &chosen {
                if !v.offered.contains(t) {
                    v.offered.push(t.clone());
                }
            }
            v.chosen = chosen;
            v.suggest_folder(window, cx);
        }
        if !name.is_empty() {
            v.name.update(cx, |s, cx| s.set_value(name, window, cx));
        }
        v
    });
    let focus = view.read(cx).name.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = view.clone();
        dialog
            .title("New note")
            .w(px(520.))
            .content(move |content, _, _| content.child(view.clone()))
    });
    focus.update(cx, |s, cx| s.focus(window, cx));
}
