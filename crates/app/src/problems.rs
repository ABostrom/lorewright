//! The Problems panel: everything the checker found, by rule, with a button on what can be mended.
//!
//! A fix opens in place. It shows what there is to pick from and the lines the picked one changes, worked
//! out on the vault as it is; only then can it be made, and exactly what was shown is what is written
//! ([`Ops::stage`] refuses it if a note has changed since). Nothing is picked beforehand where the checker
//! would be guessing.

use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::action::{self, Pick};
use lorewright_core::check::Finding;
use lorewright_core::note::stem_of;
use lorewright_core::ops::{Change, Ops, Shown};

use crate::background::away;
use crate::state::{self, Lore, LoreEvent};

/// What the button on a finding says; None when nothing here can mend it.
pub fn button(f: &Finding) -> Option<String> {
    match action::for_finding(f).len() {
        0 => None,
        1 => Some("Fix…".into()),
        _ => Some("Choose a fix…".into()),
    }
}

/// The most files, and lines of one, that a change is shown by.
const FILES: usize = 12;
const LINES: usize = 40;

#[derive(Clone, Copy, PartialEq)]
enum Row {
    /// A rule, and how many problems it found.
    Kind(&'static str, usize),
    /// The rule's nth.
    Problem(&'static str, usize),
}

/// What is being mended.
#[derive(Clone, PartialEq)]
enum What {
    /// One problem, by its id.
    One(String),
    /// All that have a sure answer.
    Sure,
}

enum Preview {
    /// Nothing is picked yet.
    Unpicked,
    /// The picked one asks what kind of note to write: this one.
    Asks(String),
    Working,
    Ready {
        change: Change,
        files: Vec<Shown>,
        /// What couldn't be mended with the rest, and why.
        left: Vec<String>,
    },
    Failed(String),
}

struct Open {
    what: What,
    /// The problem, when it is one.
    finding: Option<Finding>,
    /// The ways to mend it: id and words.
    ways: Vec<(&'static str, String)>,
    picked: Option<usize>,
    preview: Preview,
    /// The change is being written.
    writing: bool,
    /// Works the preview out; another one takes its place.
    _job: Option<Task<()>>,
}

pub struct Problems {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    rows: Vec<Row>,
    list: ListState,
    /// Rules whose problems are folded away.
    folded: HashSet<&'static str>,
    /// How many have a sure answer.
    sure: usize,
    open: Option<Open>,
    /// Mended, and still in the list until the check that follows ends.
    mended: HashSet<String>,
    /// What was last done, or why it wasn't.
    said: Option<Result<String, String>>,
    _subs: Vec<Subscription>,
}

impl Problems {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| match ev {
                LoreEvent::Checked { .. } => this.checked(cx),
                LoreEvent::VaultOpened => {
                    this.open = None;
                    this.said = None;
                    this.checked(cx);
                }
                // Undo takes back the last change, which is another one now.
                LoreEvent::NoteSaved { .. } => {
                    this.said = None;
                    cx.notify();
                }
                LoreEvent::Mend(id) => this.show(What::One(id.clone()), cx),
                _ => {}
            }),
        ];
        let mut me = Problems {
            focus_handle: cx.focus_handle(),
            lore,
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            folded: HashSet::new(),
            sure: 0,
            open: None,
            mended: HashSet::new(),
            said: None,
            _subs: subs,
        };
        me.list_again(cx);
        me
    }

    /// A check ended: what was mended is gone from it, and a change on show may be another one now.
    fn checked(&mut self, cx: &mut Context<Self>) {
        self.mended.clear();
        self.list_again(cx);
        if let Some(open) = self.open.as_ref().filter(|o| !o.writing) {
            let (what, picked) = (open.what.clone(), open.picked.map(|k| open.ways[k].0));
            self.show(what, cx);
            if let (Some(id), Some(open)) = (picked, &self.open)
                && let Some(k) = open.ways.iter().position(|w| w.0 == id)
                && open.picked != Some(k)
            {
                self.pick(k, cx);
            }
        }
    }

    fn list_again(&mut self, cx: &mut Context<Self>) {
        let found = self.lore.read(cx).findings.clone();
        // In the order of the rules, as every report has them.
        let order = lorewright_core::check::order();
        let place = |kind: &str| order.iter().position(|k| *k == kind).unwrap_or(usize::MAX);
        let mut kinds: Vec<_> = found.iter().collect();
        kinds.sort_by_key(|(kind, _)| place(kind));
        let mut rows = Vec::new();
        for (kind, list) in kinds {
            rows.push(Row::Kind(kind, list.len()));
            if !self.folded.contains(kind) {
                rows.extend((0..list.len()).map(|i| Row::Problem(kind, i)));
            }
        }
        self.sure = found
            .values()
            .flatten()
            .filter(|f| action::sure(f).is_some())
            .count();
        if rows != self.rows {
            // Stay where the user is: only what is different is measured again.
            let same = rows.iter().zip(&self.rows).take_while(|(a, b)| a == b).count();
            let top = self.list.logical_scroll_top();
            self.list.splice(same..self.rows.len(), rows.len() - same);
            if top.item_ix <= same {
                self.list.scroll_to(top);
            }
            self.rows = rows;
        }
        self.list.remeasure();
        cx.notify();
    }

    /// Open the ways to mend something, with a sure one picked.
    fn show(&mut self, what: What, cx: &mut Context<Self>) {
        let found = self.lore.read(cx).findings.clone();
        let (mut finding, mut ways, mut picked) = (None, Vec::new(), None);
        if let What::One(id) = &what {
            let with_id = |(kind, list): (&&'static str, &Vec<Finding>)| {
                let i = list.iter().position(|f| f.id(kind) == *id)?;
                Some((*kind, i, list[i].clone()))
            };
            let Some((kind, i, f)) = found.iter().find_map(with_id) else {
                self.open = None;
                self.list.remeasure();
                return cx.notify();
            };
            if self.folded.remove(kind) {
                self.list_again(cx);
            }
            ways = action::for_finding(&f)
                .into_iter()
                .map(|a| (a.id, a.label))
                .collect();
            picked = (ways.len() == 1 || action::sure(&f).is_some()).then_some(0);
            finding = Some(f);
            if self.open.as_ref().is_none_or(|o| o.what != what)
                && let Some(row) = self.rows.iter().position(|r| *r == Row::Problem(kind, i))
            {
                self.list.scroll_to_reveal_item(row);
            }
        } else if self.sure == 0 {
            self.open = None;
            return cx.notify();
        }
        self.said = None;
        self.open = Some(Open {
            what,
            finding,
            ways,
            picked,
            preview: Preview::Unpicked,
            writing: false,
            _job: None,
        });
        self.preview(cx);
    }

    fn pick(&mut self, k: usize, cx: &mut Context<Self>) {
        if let Some(open) = self.open.as_mut().filter(|o| !o.writing) {
            open.picked = Some(k);
            self.preview(cx);
        }
    }

    /// Work out what the picked way changes, without holding up the window.
    fn preview(&mut self, cx: &mut Context<Self>) {
        self.list.remeasure();
        cx.notify();
        let lore = self.lore.read(cx);
        let (vault, schema, found) = (lore.vault.clone(), lore.schema.clone(), lore.findings.clone());
        let (Some(open), Some(vault)) = (self.open.as_mut(), vault) else {
            return;
        };
        open._job = None;
        let one = match (&open.finding, open.picked) {
            (None, _) => None,
            (Some(_), None) => return open.preview = Preview::Unpicked,
            (Some(f), Some(k)) => {
                let (id, label) = open.ways[k].clone();
                if let Some(fix) = f.fixes.iter().find(|x| x.name == id && x.asks()) {
                    return open.preview = Preview::Asks(fix.value.clone());
                }
                Some((f.clone(), id, label))
            }
        };
        open.preview = Preview::Working;
        let job = away(move || -> Result<_, String> {
            let (picks, label) = match one {
                Some((f, id, label)) => (vec![Pick::named(&f, id)?], label),
                None => {
                    let all = found.values().flatten();
                    let sure = all.filter_map(|f| Pick::named(f, action::sure(f)?.id).ok());
                    (sure.collect(), "fix problems".to_string())
                }
            };
            let mut ops = Ops::new(&vault, schema.as_deref(), label);
            let (_, left) = action::mend(&picks, &mut ops);
            let change = ops.into_change();
            if change.is_empty() {
                return Err(left.first().cloned().unwrap_or("This changes nothing.".into()));
            }
            Ok((change.shown(), change, left))
        });
        open._job = Some(cx.spawn(async move |this, cx| {
            let done = job.await.unwrap_or_else(|| Err("It crashed.".into()));
            let _ = this.update(cx, |this, cx| {
                if let Some(open) = &mut this.open {
                    open.preview = match done {
                        Ok((files, change, left)) => Preview::Ready { change, files, left },
                        Err(why) => Preview::Failed(why),
                    };
                }
                this.list.remeasure();
                cx.notify();
            });
        }));
    }

    /// Write what is on show.
    fn make(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.open.as_mut().filter(|o| !o.writing) else {
            return;
        };
        let Preview::Ready { change, .. } = &open.preview else {
            return;
        };
        open.writing = true;
        let (change, what) = (change.clone(), open.what.clone());
        let label = change.label.clone();
        let mut asked = state::Change::new(label.clone());
        // The user is working through the list: stay on the note they are on.
        asked.go_to_new = false;
        let job = self
            .lore
            .update(cx, |l, cx| l.run_later(asked, move |ops| ops.stage(change), cx));
        cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(_) => {
                        this.said = Some(Ok(match &what {
                            What::One(_) => format!("Done: {label}"),
                            What::Sure => "Done: every problem with a sure answer".into(),
                        }));
                        if let What::One(id) = what {
                            this.mended.insert(id);
                        }
                        this.open = None;
                    }
                    Err(why) => {
                        if let Some(open) = &mut this.open {
                            open.writing = false;
                        }
                        // The note may have moved on: show the change as it would be now.
                        this.preview(cx);
                        this.said = Some(Err(why.to_string()));
                    }
                }
                this.list.remeasure();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.list.remeasure();
        cx.notify();
    }

    fn row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).copied() {
            Some(Row::Kind(kind, n)) => self.kind(kind, n, cx),
            Some(Row::Problem(kind, i)) => {
                let found = self.lore.read(cx).findings.clone();
                match found.get(kind).and_then(|l| l.get(i)) {
                    Some(f) => self.problem(kind, f, cx),
                    None => Empty.into_any_element(),
                }
            }
            None => Empty.into_any_element(),
        }
    }

    fn kind(&self, kind: &'static str, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let mark = if self.folded.contains(kind) { "▸" } else { "▾" };
        h_flex()
            .id(SharedString::from(format!("kind-{kind}")))
            .px_3()
            .pt_3()
            .pb_1()
            .gap_2()
            .text_xs()
            .font_semibold()
            .text_color(cx.theme().muted_foreground)
            .cursor_pointer()
            .child(mark)
            .child(format!("{} ({n})", capital(kind)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.folded.remove(kind) {
                    this.folded.insert(kind);
                }
                this.list_again(cx);
            }))
            .into_any_element()
    }

    fn problem(&self, kind: &'static str, f: &Finding, cx: &mut Context<Self>) -> AnyElement {
        let id = f.id(kind);
        let theme = cx.theme();
        let (muted, colour) = (
            theme.muted_foreground,
            if f.warning { theme.warning } else { theme.danger },
        );
        let rel = f.rel.clone();
        let told = v_flex()
            .id(SharedString::from(format!("told-{id}")))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().size(px(6.)).flex_none().rounded_full().bg(colour))
                    .child(div().truncate().font_semibold().child(match rel.is_empty() {
                        true => "The whole vault".to_string(),
                        false => stem_of(&rel).to_string(),
                    })),
            )
            .child(div().pl(px(14.)).text_color(muted).child(f.message.clone()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.lore.update(cx, |l, cx| {
                    if let Some(i) = l.vault.as_ref().and_then(|v| v.index_of(&rel)) {
                        l.show_note(i, cx);
                    }
                })
            }));
        let open = self.open.as_ref().filter(|o| o.what == What::One(id.clone()));
        let side = match (open, button(f)) {
            (Some(_), _) => None,
            _ if self.mended.contains(&id) => Some(hint("Fixed", muted)),
            (None, None) => Some(hint("Fix by hand", muted)),
            (None, Some(label)) => {
                let what = What::One(id.clone());
                let name = format!("mend-{id}");
                Some(
                    Button::new(SharedString::from(name.clone()))
                        .debug_selector(move || name)
                        .xsmall()
                        .outline()
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| this.show(what.clone(), cx)))
                        .into_any_element(),
                )
            }
        };
        let head = h_flex().w_full().gap_2().items_start().child(told).children(side);
        let row = v_flex()
            .w_full()
            .p_2()
            .gap_2()
            .text_sm()
            .rounded(theme.radius)
            .child(head);
        let row = match open {
            Some(open) => row
                .border_1()
                .border_color(theme.primary)
                .bg(theme.secondary)
                .child(self.card(open, cx)),
            None => row.border_1().border_color(transparent_black()),
        };
        // The list gives a row its width, and a margin would push it past the edge.
        div().w_full().px_2().py_1().child(row).into_any_element()
    }

    /// The ways to pick from, what the picked one changes, and the button that makes the change.
    fn card(&self, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let quiet = |line: String| div().text_xs().text_color(muted).child(line).into_any_element();
        let mut body: Vec<AnyElement> = Vec::new();
        match &open.preview {
            Preview::Unpicked => body.push(quiet("Pick one to see what it changes.".into())),
            Preview::Asks(name) => body.push(quiet(format!("You choose what kind of note {name} is."))),
            Preview::Working => body.push(quiet("Working out the change…".into())),
            Preview::Failed(why) => body.push(
                div()
                    .text_xs()
                    .text_color(theme.danger)
                    .child(why.clone())
                    .into_any_element(),
            ),
            Preview::Ready { files, left, .. } => {
                body.extend(files.iter().take(FILES).map(|f| file(f, cx)));
                if files.len() > FILES {
                    body.push(quiet(format!("and {} more files", files.len() - FILES)));
                }
                if !left.is_empty() {
                    body.push(quiet(format!("{} left as they are: {}", left.len(), left[0])));
                }
            }
        }
        let go = match &open.preview {
            Preview::Asks(name) => {
                let name = name.clone();
                Button::new("mend-ask")
                    .label("Choose its kind…")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let lore = this.lore.clone();
                        this.close(cx);
                        crate::switcher::open_new_named(lore, &name, window, cx);
                    }))
            }
            preview => Button::new("mend-make")
                .debug_selector(|| "mend-make".into())
                .label("Make this change")
                .disabled(open.writing || !matches!(preview, Preview::Ready { .. }))
                .on_click(cx.listener(|this, _, _, cx| this.make(cx))),
        };
        v_flex()
            .gap_2()
            .when(open.ways.len() > 1, |d| {
                let me = cx.entity().downgrade();
                d.child(
                    RadioGroup::vertical("ways")
                        .selected_index(open.picked)
                        .disabled(open.writing)
                        .children(open.ways.iter().enumerate().map(|(k, w)| {
                            gpui_kit::component::radio::Radio::new(("way", k)).label(w.1.clone())
                        }))
                        .on_change(move |k, _, cx| {
                            let _ = me.update(cx, |this, cx| this.pick(*k, cx));
                        }),
                )
            })
            .when(open.ways.len() == 1, |d| d.child(open.ways[0].1.clone()))
            .children(body)
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("You can undo it afterwards"),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("mend-cancel")
                                    .xsmall()
                                    .outline()
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                            )
                            .child(go.xsmall().primary()),
                    ),
            )
            .into_any_element()
    }
}

/// One file of a change: its name, and the lines that go and come.
fn file(f: &Shown, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let name = stem_of(&f.rel);
    let title = match (&f.to, f.new, f.gone) {
        (Some(to), ..) if stem_of(to) != name => format!("Renames {name} to {}", stem_of(to)),
        (Some(to), ..) => format!("Moves {name} to {to}"),
        (_, true, _) => format!("Makes {}", f.rel),
        (_, _, true) => format!("Deletes {name}"),
        _ => format!("Changes {name}"),
    };
    let more = f.lines.len().saturating_sub(LINES);
    let line = |(comes, text): &(bool, String)| {
        let (sign, colour) = match comes {
            true => ("+", theme.success),
            false => ("−", theme.danger),
        };
        h_flex()
            .items_start()
            .gap_2()
            .px_2()
            .bg(colour.opacity(0.18))
            .child(div().flex_none().child(sign))
            .child(div().flex_1().min_w_0().child(text.clone()))
    };
    v_flex()
        .gap_1()
        .text_xs()
        .child(div().text_color(theme.muted_foreground).child(title))
        .child(
            v_flex()
                .font_family(theme.mono_font_family.clone())
                .rounded(theme.radius)
                .overflow_hidden()
                .children(f.lines.iter().take(LINES).map(line)),
        )
        .when(more > 0, |d| {
            d.child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(format!("and {more} more lines")),
            )
        })
        .into_any_element()
}

fn hint(words: &'static str, colour: Hsla) -> AnyElement {
    let words = div().flex_none().text_xs().text_color(colour).child(words);
    words.into_any_element()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

impl EventEmitter<PanelEvent> for Problems {}

impl Focusable for Problems {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for Problems {
    fn panel_name(&self) -> &'static str {
        "Problems"
    }
}

impl Panel for Problems {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Problems"
    }
}

impl Render for Problems {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lore = self.lore.read(cx);
        let (count, checking) = (lore.problem_count, lore.is_checking());
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let told = match (count, self.sure) {
            (0, _) if checking => "Checking…".to_string(),
            (0, _) => "No problems. Every rule that is on is happy.".to_string(),
            (_, 0) => String::new(),
            (_, 1) => "1 has a sure answer".to_string(),
            (_, n) => format!("{n} have a sure answer"),
        };
        let all = self.open.as_ref().filter(|o| o.what == What::Sure);
        let head = h_flex()
            .px_3()
            .pt_3()
            .gap_2()
            .text_sm()
            .when(count > 0, |d| {
                d.child(div().flex_none().font_semibold().child(match count {
                    1 => "1 problem".to_string(),
                    n => format!("{n} problems"),
                }))
            })
            .child(div().flex_1().text_color(muted).child(told))
            .when(self.sure > 0 && all.is_none(), |d| {
                d.child(
                    Button::new("mend-sure")
                        .debug_selector(|| "mend-sure".into())
                        .xsmall()
                        .outline()
                        .label(match self.sure {
                            1 => "Fix it…".to_string(),
                            n => format!("Fix those {n}…"),
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.show(What::Sure, cx))),
                )
            });
        let said =
            self.said.as_ref().map(|s| {
                let row = h_flex().px_3().pt_2().gap_2().text_xs();
                match s {
                    Ok(line) => row
                        .child(div().flex_1().text_color(muted).child(line.clone()))
                        .child(Button::new("mend-undo").xsmall().ghost().label("Undo").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.said = None;
                                window.dispatch_action(Box::new(crate::UndoChange), cx);
                                cx.notify();
                            }),
                        )),
                    Err(why) => row.text_color(danger).child(format!("Not changed: {why}")),
                }
            });
        let all = all.map(|open| {
            div()
                .id("all")
                .m_2()
                .p_2()
                .max_h(relative(0.6))
                .overflow_y_scroll()
                .text_sm()
                .border_1()
                .border_color(cx.theme().primary)
                .rounded(cx.theme().radius)
                .bg(cx.theme().secondary)
                .child(self.card(open, cx))
        });
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .bg(cx.theme().background)
            .child(head)
            .children(said)
            .children(all)
            .child(
                list(
                    self.list.clone(),
                    cx.processor(|this: &mut Self, ix, _, cx| this.row(ix, cx)),
                )
                .flex_1()
                .min_h_0(),
            )
    }
}

#[cfg(test)]
#[path = "problems_tests.rs"]
mod tests;
