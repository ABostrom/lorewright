//! Publish: what has changed in the vault, pick what to send, commit and push it to GitHub; and
//! pull in what changed elsewhere. Uses the user's own git and its sign-in.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::{HostEvent, HostRef, IconName, MadeView, StatusButton};

use crate::git::{self, Status};

/// Makes the panel for the app, with its Publish button for the title bar.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    let view = cx.new(|cx| SyncView::new(host, window, cx));
    MadeView::new(view.clone()).with_status(&view, |v, _| {
        let (files, ahead, behind) = v.summary()?;
        let mut label = String::from("Publish");
        if files + ahead > 0 {
            label = format!("Publish ({})", files.max(ahead));
        }
        if behind > 0 {
            label.push_str(&format!(" · {behind} to pull"));
        }
        Some(StatusButton {
            label: label.into(),
            icon: Some(IconName::Github),
            tooltip: "Publish your changes to GitHub, or pull in changes made elsewhere",
            loud: behind > 0,
        })
    })
}

pub struct SyncView {
    focus_handle: FocusHandle,
    host: HostRef,
    status: Option<Result<Status, String>>,
    /// Files ticked to publish.
    picked: BTreeSet<String>,
    /// Files already shown once, so a refresh doesn't undo the user's ticks.
    seen: BTreeSet<String>,
    /// When the vault was opened: files changed since then start ticked, older changes don't.
    opened: SystemTime,
    message: Entity<InputState>,
    url: Entity<InputState>,
    busy: Option<&'static str>,
    note: String,
    _poll: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl SyncView {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let message = cx.new(|cx| InputState::new(window, cx).placeholder("What changed (optional)"));
        let url =
            cx.new(|cx| InputState::new(window, cx).placeholder("https://github.com/you/your-vault.git"));
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| match ev {
                    HostEvent::VaultOpened => {
                        this.opened = SystemTime::now();
                        this.picked.clear();
                        this.seen.clear();
                        this.refresh(false, cx);
                    }
                    HostEvent::NoteSaved | HostEvent::Reloaded => this.refresh(false, cx),
                    _ => {}
                });
            }),
        )];
        // Look again now and then, and fetch so "behind" stays true.
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(120)).await;
                if this.update(cx, |this, cx| this.refresh(true, cx)).is_err() {
                    break;
                }
            }
        });
        let mut v = SyncView {
            focus_handle: cx.focus_handle(),
            host,
            status: None,
            picked: BTreeSet::new(),
            seen: BTreeSet::new(),
            opened: SystemTime::now(),
            message,
            url,
            busy: None,
            note: String::new(),
            _poll: Some(poll),
            _subs: subs,
        };
        v.refresh(true, cx);
        v
    }

    /// For the title bar: files changed and commits not yet published, and commits waiting to come in.
    pub fn summary(&self) -> Option<(usize, usize, usize)> {
        match &self.status {
            Some(Ok(s)) => Some((s.changes.len(), s.ahead, s.behind)),
            _ => None,
        }
    }

    fn root(&self, cx: &App) -> Option<PathBuf> {
        self.host.root(cx)
    }

    /// Read git's status again, off the UI thread; with `fetch`, ask the remote first.
    pub fn refresh(&mut self, fetch: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root(cx) else { return };
        if self.busy.is_some() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_spawn(async move {
                    if !git::is_repo(&root) {
                        return (Err("This vault isn't a git repository.".to_string()), root);
                    }
                    if fetch {
                        let _ = git::fetch(&root);
                    }
                    (git::status(&root), root)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.take_status(r.0, &r.1, cx));
        })
        .detach();
    }

    fn take_status(&mut self, s: Result<Status, String>, root: &std::path::Path, cx: &mut Context<Self>) {
        if let Ok(s) = &s {
            let now: BTreeSet<String> = s.changes.iter().map(|c| c.path.clone()).collect();
            for c in &s.changes {
                if self.seen.insert(c.path.clone()) {
                    let recent = std::fs::metadata(root.join(&c.path))
                        .and_then(|m| m.modified())
                        .is_ok_and(|t| t >= self.opened);
                    if recent {
                        self.picked.insert(c.path.clone());
                    }
                }
            }
            self.picked.retain(|p| now.contains(p));
            self.seen.retain(|p| now.contains(p));
        }
        self.status = Some(s);
        cx.notify();
    }

    fn run(
        &mut self,
        what: &'static str,
        job: impl FnOnce(PathBuf) -> Result<String, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root(cx) else { return };
        self.busy = Some(what);
        self.note.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let r2 = root.clone();
            let out = cx.background_spawn(async move { job(r2) }).await;
            let st = cx
                .background_spawn(async move { (git::status(&root), root) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                this.note = match out {
                    Ok(s) => s,
                    Err(e) => e,
                };
                let pulled = this.note.contains("Brought in") || this.note.contains("Merged");
                this.take_status(st.0, &st.1, cx);
                // Pulled files changed on disk: show them.
                if pulled {
                    this.host.reload_from_disk(cx);
                }
            });
        })
        .detach();
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.picked.iter().cloned().collect();
        let typed = self.message.read(cx).value().trim().to_string();
        let message = if !typed.is_empty() {
            typed
        } else {
            default_message(&paths)
        };
        self.message.update(cx, |s, cx| s.set_value("", window, cx));
        self.run(
            "Publishing…",
            move |root| git::publish(&root, &paths, &message),
            cx,
        );
    }

    fn set_url(&mut self, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().trim().to_string();
        if url.is_empty() {
            return;
        }
        self.run(
            "Connecting…",
            move |root| git::set_github_remote(&root, &url).map(|_| "Will publish there.".into()),
            cx,
        );
    }
}

/// "Edit Kaldar Range, Earthspur Beck and 3 more" from the picked files.
fn default_message(paths: &[String]) -> String {
    let names: Vec<&str> = paths
        .iter()
        .filter(|p| p.ends_with(".md"))
        .filter_map(|p| p.rsplit('/').next())
        .map(|f| f.trim_end_matches(".md"))
        .collect();
    let map = paths
        .iter()
        .any(|p| p.ends_with("renascita.json") || p.starts_with("maps/"));
    match names.len() {
        0 if map => "Map edits".into(),
        0 => "Edits in Lorewright".into(),
        1..=3 => format!("Edit {}", names.join(", ")),
        n => format!("Edit {} and {} more", names[..2].join(", "), n - 2),
    }
}

impl EventEmitter<PanelEvent> for SyncView {}

impl Focusable for SyncView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for SyncView {
    fn panel_name(&self) -> &'static str {
        "SyncView"
    }
}

impl Panel for SyncView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Publish"
    }
}

impl Render for SyncView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let heading = self.host.heading_font(cx);
        let busy = self.busy;
        let mut page = v_flex()
            .id("sync")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus_handle)
            .p_4()
            .gap_3()
            .child(div().font_family(heading).text_2xl().child("Publish"));

        let s = match &self.status {
            None => {
                return page.child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Looking…"),
                );
            }
            Some(Err(e)) => return page.child(div().text_sm().text_color(theme.danger).child(e.clone())),
            Some(Ok(s)) => s.clone(),
        };

        let on_github = s.remote.as_ref().is_some_and(|(_, u)| u.contains("github.com"));
        let where_to = match &s.remote {
            Some((n, u)) => format!("Branch {} → {n} ({u})", s.branch),
            None => format!("Branch {}: no remote yet", s.branch),
        };
        let state = match (s.ahead, s.behind) {
            (0, 0) => "In step with it.".to_string(),
            (a, 0) => format!("{a} commit(s) here not published yet."),
            (0, b) => format!("{b} change(s) there to bring in."),
            (a, b) => format!("{a} commit(s) to publish, {b} to bring in."),
        };
        page = page
            .child(div().text_sm().text_color(theme.muted_foreground).child(where_to))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().child(state))
                    .child(
                        Button::new("pull")
                            .small()
                            .outline()
                            .label(if s.behind > 0 {
                                format!("Pull ({})", s.behind)
                            } else {
                                "Pull".into()
                            })
                            .disabled(busy.is_some() || s.remote.is_none())
                            .on_click(
                                cx.listener(|this, _, _, cx| this.run("Pulling…", |r| git::pull(&r), cx)),
                            ),
                    )
                    .child(
                        Button::new("refresh")
                            .small()
                            .ghost()
                            .label("Check again")
                            .disabled(busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.refresh(true, cx))),
                    ),
            );

        if !on_github {
            page = page.child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Publish to GitHub: paste the repository's address (it becomes this vault's \"github\" remote)."),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().w(px(420.)).child(Input::new(&self.url).small()))
                            .child(
                                Button::new("set-url")
                                    .small()
                                    .outline()
                                    .label("Use it")
                                    .disabled(busy.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| this.set_url(cx))),
                            ),
                    ),
            );
        }

        let n = self.picked.len();
        let all = s.changes.len();
        page = page
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .child(format!("{all} file(s) changed, {n} ticked to publish")),
                    )
                    .child(
                        Button::new("tick-all")
                            .xsmall()
                            .ghost()
                            .label("Tick all")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Ok(s)) = &this.status {
                                    this.picked = s.changes.iter().map(|c| c.path.clone()).collect();
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("tick-none")
                            .xsmall()
                            .ghost()
                            .label("Untick all")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.picked.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(420.)).child(Input::new(&self.message).small()))
                    .child(
                        Button::new("publish")
                            .small()
                            .primary()
                            .label(match (n, s.ahead) {
                                (0, 0) => "Publish".to_string(),
                                (0, a) => format!("Publish {a} commit(s)"),
                                (n, _) => format!("Publish {n} file(s)"),
                            })
                            .disabled(busy.is_some() || s.remote.is_none() || (n == 0 && s.ahead == 0))
                            .on_click(cx.listener(|this, _, window, cx| this.publish(window, cx))),
                    ),
            );
        if let Some(b) = busy {
            page = page.child(div().text_sm().text_color(theme.primary).child(b));
        } else if !self.note.is_empty() {
            page = page.child(div().text_sm().text_color(theme.primary).child(self.note.clone()));
        }

        let rows = s.changes.iter().enumerate().map(|(k, c)| {
            let on = self.picked.contains(&c.path);
            let p = c.path.clone();
            h_flex()
                .id(("change", k))
                .gap_2()
                .px_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|d| d.bg(theme.list_hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.picked.remove(&p) {
                        this.picked.insert(p.clone());
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(14.))
                        .flex_shrink_0()
                        .rounded_sm()
                        .border_1()
                        .border_color(theme.border)
                        .when(on, |d| d.bg(theme.primary)),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(if c.deleted() {
                            theme.danger
                        } else {
                            theme.muted_foreground
                        })
                        .child(c.word()),
                )
                .child(div().text_sm().child(c.path.clone()))
        });
        page.child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Files you changed since opening the vault start ticked. Unticked files stay as they are, uncommitted."),
        )
        .child(v_flex().gap_px().children(rows))
    }
}
