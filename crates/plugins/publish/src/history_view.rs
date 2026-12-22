//! The History panel. "This note": every saved version of the open note, newest first; pick one
//! to see what differs from the note now (fields one by one, then the text), and put it back.
//! "Deleted": notes that were deleted and aren't back, each with a button to bring it back.
//! "Since": every note changed in the last day, week or month. Git runs off the UI thread; a
//! restore is an ordinary change, so Undo takes it back and nothing is committed.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::{HostEvent, HostRef, MadeView};

use lorewright_sync::history as git;
use lorewright_sync_api::{Changed, Deleted, Version, file_of, note_of};

use crate::history::{self, Comparison};

/// Makes the panel for the app.
pub fn make(host: HostRef, _window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| HistoryView::new(host, cx)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Note,
    Deleted,
    Since,
}

/// The "Since" choices: what the button says, and what git is asked.
const SINCE: [(&str, &str); 3] = [
    ("Today", "midnight"),
    ("This week", "1 week ago"),
    ("This month", "1 month ago"),
];

/// One version picked: what differs from now, and its text, ready to put back.
struct Picked {
    n: usize,
    cmp: Comparison,
    text: String,
}

pub struct HistoryView {
    focus_handle: FocusHandle,
    host: HostRef,
    tab: Tab,
    /// The note the versions are for: (index, path from the vault's root).
    note: Option<(usize, String)>,
    versions: Option<Result<Vec<Version>, String>>,
    picked: Option<Picked>,
    deleted: Option<Result<Vec<Deleted>, String>>,
    since_pick: usize,
    since: Option<Result<Vec<Changed>, String>>,
    /// How the last restore went.
    said: String,
    _subs: Vec<Subscription>,
}

impl HistoryView {
    fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| this.changed(ev, cx));
            }),
        )];
        let mut v = HistoryView {
            focus_handle: cx.focus_handle(),
            host,
            tab: Tab::Note,
            note: None,
            versions: None,
            picked: None,
            deleted: None,
            since_pick: 1,
            since: None,
            said: String::new(),
            _subs: subs,
        };
        v.load_note(cx);
        v
    }

    fn changed(&mut self, ev: HostEvent, cx: &mut Context<Self>) {
        match ev {
            HostEvent::NoteOpened => {
                self.said.clear();
                self.load_note(cx);
            }
            e if e.vault_changed() => {
                // Saves and pulls change what "now" is, and may add versions.
                self.note = None;
                self.load_note(cx);
                self.deleted = None;
                self.since = None;
                self.load_tab(cx);
            }
            _ => {}
        }
    }

    /// Read the open note's versions again, if it isn't the one shown.
    fn load_note(&mut self, cx: &mut Context<Self>) {
        let (Some(v), Some(root)) = (self.host.vault(cx), self.host.root(cx)) else {
            return;
        };
        let Some(i) = self.host.current(cx) else {
            self.note = None;
            self.versions = None;
            self.picked = None;
            cx.notify();
            return;
        };
        let path = file_of(v, &v.notes[i].rel);
        // The same note again: keep what was read, unless reading failed (the vault may have
        // become a git repository since).
        let failed = matches!(self.versions, Some(Err(_)));
        if !failed && self.note.as_ref().is_some_and(|(n, p)| *n == i && *p == path) {
            return;
        }
        self.note = Some((i, path.clone()));
        self.versions = None;
        self.picked = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let p2 = path.clone();
            let list = cx
                .background_spawn(async move { git::versions(&root, &p2) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.note.as_ref().is_some_and(|(_, p)| *p == path) {
                    this.versions = Some(list);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Fill the open tab's list, if it isn't yet.
    fn load_tab(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.host.root(cx) else { return };
        let Some(vault) = self.host.vault(cx).cloned() else {
            return;
        };
        match self.tab {
            Tab::Deleted if !matches!(self.deleted, Some(Ok(_))) => {
                cx.spawn(async move |this, cx| {
                    let d = cx
                        .background_spawn(async move { git::deleted(&root, &vault) })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        this.deleted = Some(d);
                        cx.notify()
                    });
                })
                .detach();
            }
            Tab::Since if !matches!(self.since, Some(Ok(_))) => {
                let when = SINCE[self.since_pick].1;
                let pick = self.since_pick;
                cx.spawn(async move |this, cx| {
                    let s = cx
                        .background_spawn(async move { git::since(&root, &vault, when) })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.since_pick == pick {
                            this.since = Some(s);
                            cx.notify()
                        }
                    });
                })
                .detach();
            }
            _ => {}
        }
    }

    /// Show what version `n` differs by from the note now.
    fn pick(&mut self, n: usize, cx: &mut Context<Self>) {
        let (Some(root), Some((_, path))) = (self.host.root(cx), self.note.clone()) else {
            return;
        };
        let Some(Ok(list)) = &self.versions else { return };
        let Some(v) = list.iter().find(|v| v.n == n).cloned() else {
            return;
        };
        self.said.clear();
        cx.spawn(async move |this, cx| {
            let got = cx
                .background_spawn(async move {
                    let old = git::text_at(&root, &v.sha, &v.path)?;
                    let now = std::fs::read_to_string(root.join(&path))
                        .map_err(|e| e.to_string())?
                        .replace("\r\n", "\n");
                    Ok::<_, String>((history::compare(&old, &now), old))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match got {
                    Ok((cmp, text)) => this.picked = Some(Picked { n, cmp, text }),
                    Err(e) => this.said = e,
                }
                cx.notify()
            });
        })
        .detach();
    }

    /// Put the picked version back, as one undoable change.
    fn restore(&mut self, cx: &mut Context<Self>) {
        let (Some(p), Some((i, path))) = (self.picked.as_ref(), self.note.clone()) else {
            return;
        };
        let date = match &self.versions {
            Some(Ok(l)) => l.iter().find(|v| v.n == p.n).map(|v| v.date.clone()),
            _ => None,
        }
        .unwrap_or_default();
        let what = format!("in version {} ({date})", p.n);
        let text = p.text.clone();
        let name = self
            .host
            .vault(cx)
            .map(|v| v.notes[i].stem.clone())
            .unwrap_or_default();
        let done = self.host.run(
            &format!("history: restore {name} to version {}", p.n),
            Box::new(move |ops| history::restore(ops, &path, &text, &what).map(|_| ())),
            cx,
        );
        self.said = match done {
            Ok(_) => format!(
                "{name} is back as it was {}. Undo takes it back.",
                self_what(p.n, &date)
            ),
            Err(e) => format!("Not restored: {e}"),
        };
        self.picked = None;
        cx.notify();
    }

    /// Bring a deleted note back, as one undoable change.
    fn bring_back(&mut self, d: Deleted, cx: &mut Context<Self>) {
        let Some(root) = self.host.root(cx) else { return };
        cx.spawn(async move |this, cx| {
            let sha = format!("{}^", d.sha);
            let path = d.path.clone();
            let text = cx
                .background_spawn(async move { git::text_at(&root, &sha, &path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let done = text.and_then(|text| {
                    let what = format!("before {}", d.date);
                    let path = d.path.clone();
                    this.host.run(
                        &format!("history: bring back {}", d.name),
                        Box::new(move |ops| history::restore(ops, &path, &text, &what).map(|_| ())),
                        cx,
                    )
                });
                this.said = match done {
                    Ok(_) => format!("{} is back. Undo takes it back.", d.name),
                    Err(e) => format!("Not brought back: {e}"),
                };
                this.deleted = None;
                this.load_tab(cx);
                cx.notify()
            });
        })
        .detach();
    }
}

fn self_what(n: usize, date: &str) -> String {
    if date.is_empty() {
        format!("in version {n}")
    } else {
        format!("in version {n} ({date})")
    }
}

impl EventEmitter<PanelEvent> for HistoryView {}

impl Focusable for HistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for HistoryView {
    fn panel_name(&self) -> &'static str {
        "HistoryView"
    }
}

impl Panel for HistoryView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "History"
    }
}

fn green() -> Hsla {
    rgb(0x74B86A).into()
}

fn red() -> Hsla {
    rgb(0xE0584C).into()
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tab = |id: &'static str, label: &'static str, which: Tab, on: bool| {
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
                    this.tab = which;
                    if which == Tab::Note {
                        this.load_note(cx);
                    }
                    this.load_tab(cx);
                    cx.notify()
                }))
        };
        let tabs = h_flex()
            .gap_1()
            .px_2()
            .pt_2()
            .child(tab("history-note", "This note", Tab::Note, self.tab == Tab::Note))
            .child(tab(
                "history-deleted",
                "Deleted",
                Tab::Deleted,
                self.tab == Tab::Deleted,
            ))
            .child(tab("history-since", "Since", Tab::Since, self.tab == Tab::Since));
        let said = (!self.said.is_empty()).then(|| {
            div()
                .px_2()
                .pt_2()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(self.said.clone())
        });
        let body = match self.tab {
            Tab::Note => self.note_body(cx),
            Tab::Deleted => self.deleted_body(cx),
            Tab::Since => self.since_body(cx),
        };
        v_flex().size_full().child(tabs).children(said).child(
            div()
                .id("history-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
    }
}

impl HistoryView {
    fn muted(&self, text: impl Into<SharedString>, cx: &App) -> AnyElement {
        div()
            .p_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(text.into())
            .into_any_element()
    }

    fn note_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        if self.note.is_none() {
            return self.muted("Open a note to see its saved versions.", cx);
        }
        let list = match &self.versions {
            None => return self.muted("Reading the history…", cx),
            Some(Err(e)) => return self.muted(format!("No history: {e}"), cx),
            Some(Ok(l)) if l.is_empty() => {
                return self.muted("No saved versions yet: this note hasn't been committed.", cx);
            }
            Some(Ok(l)) => l.clone(),
        };
        let picked = self.picked.as_ref().map(|p| p.n);
        let mut col = v_flex().gap_1().p_2();
        for v in &list {
            let n = v.n;
            let on = picked == Some(n);
            col = col.child(
                v_flex()
                    .id(("history-version", n))
                    .p_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(on, |d| d.border_1().border_color(theme.primary))
                    .bg(theme.secondary)
                    .hover(|d| d.bg(theme.secondary_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(n, cx)))
                    .child(
                        h_flex()
                            .gap_2()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!("{n}"))
                            .child(v.date.clone())
                            .child(v.author.clone())
                            .child(div().flex_1())
                            .child(v.short.clone()),
                    )
                    .child(div().text_sm().child(v.subject.clone())),
            );
            if on && let Some(p) = &self.picked {
                col = col.child(self.comparison(p, cx));
            }
        }
        col.into_any_element()
    }

    /// What the picked version differs by from now, with the button that puts it back.
    fn comparison(&self, p: &Picked, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut col = v_flex()
            .gap_0p5()
            .p_2()
            .ml_2()
            .border_l_2()
            .border_color(theme.border);
        if p.cmp.is_empty() {
            return col
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("The same as the note now."),
                )
                .into_any_element();
        }
        col = col.child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("VERSION {} -> NOW", p.n)),
        );
        let none = || "(none)".to_string();
        for f in &p.cmp.fields {
            col = col.child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{}:", f.field)),
                    )
                    .child(
                        div()
                            .text_color(red())
                            .child(f.before.clone().unwrap_or_else(none)),
                    )
                    .child("->")
                    .child(
                        div()
                            .text_color(green())
                            .child(f.after.clone().unwrap_or_else(none)),
                    ),
            );
        }
        for line in p.cmp.body.lines() {
            let colour = if line.starts_with('+') {
                Some(green())
            } else if line.starts_with('-') {
                Some(red())
            } else if line.starts_with("@@") {
                Some(theme.muted_foreground)
            } else {
                None
            };
            // A hunk's line numbers mean nothing here: show a gap instead.
            let line = if line.starts_with("@@") { "…" } else { line };
            col = col.child(
                div()
                    .text_xs()
                    .font_family("monospace")
                    .when_some(colour, |d, c| d.text_color(c))
                    .child(line.to_string()),
            );
        }
        col.child(
            h_flex().pt_1().child(
                Button::new("history-restore")
                    .xsmall()
                    .label(format!("Put back version {}", p.n))
                    .tooltip("Make the note as it was then. Undo takes it back; nothing is committed.")
                    .on_click(cx.listener(|this, _, _, cx| this.restore(cx))),
            ),
        )
        .into_any_element()
    }

    fn deleted_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let list = match &self.deleted {
            None => return self.muted("Reading the history…", cx),
            Some(Err(e)) => return self.muted(format!("No history: {e}"), cx),
            Some(Ok(l)) if l.is_empty() => return self.muted("No deleted notes.", cx),
            Some(Ok(l)) => l.clone(),
        };
        let mut col = v_flex().gap_1().p_2();
        for (k, d) in list.into_iter().enumerate() {
            let back = d.clone();
            col = col.child(
                h_flex()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .bg(theme.secondary)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().truncate().child(d.name.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .truncate()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{}  {}", d.date, d.subject)),
                            ),
                    )
                    .child(
                        Button::new(("history-back", k))
                            .xsmall()
                            .ghost()
                            .label("Bring back")
                            .tooltip(
                                "Write the note again as it was before it was deleted. Undo takes it back.",
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.bring_back(back.clone(), cx))),
                    ),
            );
        }
        col.into_any_element()
    }

    fn since_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let mut picks = h_flex().gap_1().p_2();
        for (k, (label, _)) in SINCE.iter().enumerate() {
            let on = self.since_pick == k;
            picks = picks.child(
                Button::new(("history-since-pick", k))
                    .xsmall()
                    .when(!on, |b| b.ghost())
                    .label(*label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.since_pick = k;
                        this.since = None;
                        this.load_tab(cx);
                        cx.notify()
                    })),
            );
        }
        let list = match &self.since {
            None => {
                return v_flex()
                    .child(picks)
                    .child(self.muted("Reading the history…", cx))
                    .into_any_element();
            }
            Some(Err(e)) => {
                return v_flex()
                    .child(picks)
                    .child(self.muted(format!("No history: {e}"), cx))
                    .into_any_element();
            }
            Some(Ok(l)) if l.is_empty() => {
                return v_flex()
                    .child(picks)
                    .child(self.muted("No notes changed.", cx))
                    .into_any_element();
            }
            Some(Ok(l)) => l.clone(),
        };
        let vault = self.host.vault(cx);
        let mut col = v_flex().gap_0p5().px_2().pb_2();
        for (k, c) in list.iter().enumerate() {
            let name = c
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&c.path)
                .trim_end_matches(".md")
                .to_string();
            let open = vault.and_then(|v| note_of(v, &c.path).and_then(|r| v.index_of(&r)));
            let colour = match c.change.as_str() {
                "new" => green(),
                "deleted" => red(),
                _ => theme.muted_foreground,
            };
            col = col.child(
                h_flex()
                    .id(("history-since-row", k))
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .text_sm()
                    .when(open.is_some(), |d| {
                        d.cursor_pointer().hover(|d| d.bg(theme.secondary_hover))
                    })
                    .when_some(open, |d, i| {
                        d.on_click(cx.listener(move |this, _, _, cx| this.host.open_note(i, cx)))
                    })
                    .child(
                        div()
                            .w(px(56.))
                            .text_xs()
                            .text_color(colour)
                            .child(c.change.clone()),
                    )
                    .child(div().flex_1().child(name)),
            );
        }
        v_flex().child(picks).child(col).into_any_element()
    }
}
