//! Publish: what has changed in the vault, pick what to send, commit and push it to GitHub; and
//! pull in what changed elsewhere. Uses the user's own git and its sign-in.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lorewright_plugin_ui::tasks;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::{HostEvent, HostRef, IconName, MadeView, StatusButton};

use crate::git::{self, Status};
use crate::sync::{self, Report, Round, Settings};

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
        if v.settings.auto && v.last.as_ref().is_some_and(|(_, r)| r.offline) {
            label.push_str(" · offline");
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
    /// Sync settings (`.lorewright/sync.toml`).
    settings: Settings,
    /// Files the app wrote since the last sync round (saves, commands, undo): the only files sync commits.
    saved: BTreeSet<String>,
    /// The last sync round: when (seconds since the epoch) and what it did.
    last: Option<(u64, Report)>,
    _poll: Option<Task<()>>,
    _auto: Option<Task<()>>,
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
                        this.saved.clear();
                        // Writes from before this vault opened aren't this vault's.
                        let _ = this.host.take_written(cx);
                        this.last = None;
                        this.settings = this.root(cx).map(|r| Settings::load(&r)).unwrap_or_default();
                        // Pull on open: bring in what changed elsewhere before anything is edited.
                        if this.settings.auto {
                            this.sync_round(cx);
                        } else {
                            this.refresh(false, cx);
                        }
                    }
                    HostEvent::NoteSaved | HostEvent::Reloaded => {
                        // Every file the app wrote (saves, commands like rename, undo), so a
                        // rename's old and new paths go into one commit.
                        this.saved.extend(this.host.take_written(cx));
                        this.refresh(false, cx);
                    }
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
        // Sync in the background, when the vault asks for it.
        let auto = cx.spawn(async move |this, cx| {
            let mut waited = 0u64;
            loop {
                cx.background_executor().timer(Duration::from_secs(60)).await;
                waited += 1;
                let go = this.update(cx, |this, _| {
                    this.settings.auto && waited >= this.settings.every_minutes.max(1)
                });
                match go {
                    Err(_) => break,
                    Ok(true) => {
                        waited = 0;
                        let _ = this.update(cx, |this, cx| this.sync_round(cx));
                    }
                    Ok(false) => {}
                }
            }
        });
        let settings = host.root(cx).map(|r| Settings::load(&r)).unwrap_or_default();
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
            settings,
            saved: BTreeSet::new(),
            last: None,
            _poll: Some(poll),
            _auto: Some(auto),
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

    /// Run one sync round off the UI thread: pull, commit the notes saved here, push.
    pub fn sync_round(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root(cx) else { return };
        if self.busy.is_some() {
            return;
        }
        self.saved.extend(self.host.take_written(cx));
        let round = Round {
            commit: if self.settings.commit {
                self.saved.iter().cloned().collect()
            } else {
                Vec::new()
            },
            message: String::new(),
            push: self.settings.push,
        };
        let sent = round.commit.clone();
        self.busy = Some("Syncing…");
        cx.notify();
        let task = tasks::start("Syncing with GitHub", "Pull, commit and push", cx);
        cx.spawn(async move |this, cx| {
            let r2 = root.clone();
            let out = cx
                .background_spawn(async move { sync::sync_once(&r2, &round, &check_errors) })
                .await;
            cx.update(|cx| {
                tasks::finish(
                    task,
                    match &out {
                        Ok(rep) => Ok(sync_line(rep.committed, rep.pulled)),
                        Err(e) => Err(e.clone()),
                    },
                    cx,
                )
            });
            let st = cx
                .background_spawn(async move { (git::status(&root), root) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match out {
                    Ok(rep) => {
                        if rep.committed > 0 {
                            // Only what this round sent: files saved while it ran wait for the next.
                            for f in &sent {
                                this.saved.remove(f);
                            }
                        }
                        if rep.pulled > 0 {
                            this.host.reload_from_disk(cx);
                        }
                        let now = SystemTime::now()
                            .duration_since(SystemTime::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        this.last = Some((now, rep));
                    }
                    Err(e) => this.note = e,
                }
                this.take_status(st.0, &st.1, cx);
            });
        })
        .detach();
    }

    fn set_auto(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.auto = on;
        if let Some(root) = self.root(cx)
            && let Err(e) = self.settings.save(&root)
        {
            self.note = e;
        }
        if on {
            self.sync_round(cx);
        }
        cx.notify();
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
            let docs = self.host.vault(cx).map(|v| v.docs.clone());
            let mut lorewright_wrote: Option<BTreeSet<String>> = None;
            for c in &s.changes {
                if self.seen.insert(c.path.clone()) {
                    // A deleted file has no time to go by: one the app removed (a rename's old
                    // name) starts ticked like its new name, so they publish together.
                    let recent = self.saved.contains(&c.path)
                        || std::fs::metadata(root.join(&c.path))
                            .and_then(|m| m.modified())
                            .is_ok_and(|t| t >= self.opened)
                        // Changed through Lorewright before the app opened (the CLI, say), and
                        // still as Lorewright left it.
                        || lorewright_wrote
                            .get_or_insert_with(|| still_as_written(root, docs.as_deref()))
                            .contains(&c.path);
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
        let task = tasks::start(
            match what {
                "Connecting…" => "Connecting to GitHub",
                w => w.trim_end_matches('…'),
            },
            "",
            cx,
        );
        cx.spawn(async move |this, cx| {
            let r2 = root.clone();
            let out = cx.background_spawn(async move { job(r2) }).await;
            cx.update(|cx| tasks::finish(task, out.clone(), cx));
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

/// Errors the checker finds in the vault on disk, for sync's push gate.
fn check_errors(root: &std::path::Path) -> usize {
    let Ok(v) = lorewright_core::Vault::open(root) else {
        return 1;
    };
    match lorewright_core::Schema::load(&root.join(".types")) {
        Ok(s) => lorewright_core::check(&v, &s)
            .values()
            .flatten()
            .filter(|f| !f.warning)
            .count(),
        Err(_) => 0,
    }
}

/// "Edit Kaldar Range, Earthspur Beck and 3 more" from the picked files.
fn default_message(paths: &[String]) -> String {
    sync::message_for(paths)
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

        let auto = self.settings.auto;
        let last = match &self.last {
            Some((_, r)) => format!("Last sync: {}.", r.line()),
            None if auto => "Syncs when the vault opens and every few minutes.".into(),
            None => "Off: publish and pull by hand below.".into(),
        };
        page = page.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Button::new("auto-sync")
                        .small()
                        .when(auto, |b| b.primary())
                        .when(!auto, |b| b.outline())
                        .label(if auto {
                            "Syncing automatically"
                        } else {
                            "Sync automatically"
                        })
                        .disabled(busy.is_some() || s.remote.is_none())
                        .on_click(cx.listener(move |this, _, _, cx| this.set_auto(!auto, cx))),
                )
                .child(
                    Button::new("sync-now")
                        .small()
                        .ghost()
                        .label("Sync now")
                        .disabled(busy.is_some() || s.remote.is_none())
                        .on_click(cx.listener(|this, _, _, cx| this.sync_round(cx))),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(last)),
        );
        if auto {
            page = page.child(div().text_xs().text_color(theme.muted_foreground).child(
                "Sync commits only what Lorewright writes: saves, renames, moves, undo. Edits made in other programs wait for Publish. It never force-pushes, and it holds a push while the checker finds errors.",
            ));
        }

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
                .child("Files changed since opening the vault, or by Lorewright from anywhere (its command line too), start ticked. Unticked files stay as they are, uncommitted."),
        )
        .child(v_flex().gap_px().children(rows))
    }
}

/// Files (paths from the repo root, `/`-separated) whose newest change in Lorewright's undo journal
/// is still what is on disk: changes Lorewright made, wherever they were made from.
fn still_as_written(root: &std::path::Path, docs: Option<&std::path::Path>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let (Some(docs), Ok(journal)) = (docs, lorewright_core::Journal::for_vault(root)) else {
        return out;
    };
    let mut newest: std::collections::BTreeMap<String, Option<String>> = Default::default();
    for e in journal.entries() {
        for ed in e.edits {
            newest.insert(ed.rel, ed.after);
        }
    }
    for (rel, after) in newest {
        let abs = docs.join(&rel);
        let now = std::fs::read_to_string(&abs).ok();
        if now != after {
            continue;
        }
        let Ok(full) = abs.canonicalize().or_else(|_| {
            abs.parent()
                .and_then(|p| p.canonicalize().ok())
                .map(|p| p.join(abs.file_name().unwrap_or_default()))
                .ok_or(())
        }) else {
            continue;
        };
        let base = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        if let Ok(r) = full.strip_prefix(&base) {
            out.insert(r.to_string_lossy().replace('\\', "/"));
        }
    }
    out
}

/// How a sync round went, in a line for the background tasks.
fn sync_line(committed: usize, pulled: usize) -> String {
    match (committed, pulled) {
        (0, 0) => "Nothing to send or bring in".to_string(),
        (c, 0) => format!("Sent {c} file(s)"),
        (0, p) => format!("Brought in {p} file(s)"),
        (c, p) => format!("Sent {c} file(s), brought in {p}"),
    }
}
