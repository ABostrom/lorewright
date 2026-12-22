//! Keeps the open vault in step with git while a 2.0 panel shows it.
//!
//! The engine (`lorewright-sync`) does the work and this says when: as the vault opens, after a save,
//! and now and then. How things stand goes to the panels as a shared value ([`STATE`]), so none of
//! them runs git, and what a round brings in is read again.
//!
//! The old Publish view does all this for itself, so while it is the one shown, and while no plugin
//! with a panel for it is on, nothing runs here.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::*;
use lorewright_panel_view::Topics;
use lorewright_plugin_ui::{is_running, tasks};
use lorewright_sync::live::{self, News};
use lorewright_sync_api::{Round, STATE, State};

use crate::state::{Lore, LoreEvent};
use crate::{background, new_panels};

/// How often the engine is given the chance to do something.
const TICK: Duration = Duration::from_secs(60);
/// Ask the remote what is new every this many ticks.
const FETCH: u64 = 2;

pub struct Keeper {
    lore: Entity<Lore>,
    /// The vault being kept in step, with its clock.
    keeping: Option<(PathBuf, Task<()>)>,
    /// Git is being read.
    looking: bool,
    /// Something happened since that calls for reading it again; whether to ask the remote then.
    again: Option<bool>,
    _subs: [Subscription; 1],
    _heard: Task<()>,
}

impl Keeper {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let sub = cx.subscribe(&lore, |this, _, ev, cx| match ev {
            LoreEvent::VaultOpened => {
                this.keeping = None;
                this.follow(cx);
            }
            LoreEvent::PluginsChanged => this.follow(cx),
            LoreEvent::NoteSaved { .. } | LoreEvent::Reloaded => this.wrote(cx),
            _ => {}
        });
        let (tell, mut told) = mpsc::unbounded();
        live::listen(move |news| drop(tell.unbounded_send(news)));
        let heard = cx.spawn(async move |this, cx| {
            while let Some(news) = told.next().await {
                if this.update(cx, |this, cx| this.heard(news, cx)).is_err() {
                    break;
                }
            }
        });
        let mut keeper = Keeper {
            lore,
            keeping: None,
            looking: false,
            again: None,
            _subs: [sub],
            _heard: heard,
        };
        keeper.follow(cx);
        keeper
    }

    fn root(&self) -> Option<&Path> {
        self.keeping.as_ref().map(|(root, _)| root.as_path())
    }

    /// Start or stop, as the plugins and the setting for 2.0 panels now say.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let shown = |o: &new_panels::Offer| o.spec.role == "sync" && is_running(o.plugin);
        let wanted = new_panels::on() && new_panels::all().iter().any(shown);
        let root = self.lore.read(cx).root().filter(|_| wanted);
        if self.root() != root.as_deref() {
            self.keeping = None;
            if let Some(root) = root {
                self.start(root, cx);
            }
        }
    }

    fn start(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if !is_running("sync") {
            let off = State {
                error: "The \"Git and sync\" plugin is off. Switch it on in Plugins.".into(),
                ..State::default()
            };
            share(root, &off, cx);
            return;
        }
        // Writes from before this vault opened aren't this vault's.
        self.lore.update(cx, |l, _| l.take_written());
        live::opened(&root);
        let clock = cx.spawn(async move |this, cx| {
            let mut ticks = 0u64;
            loop {
                cx.background_executor().timer(TICK).await;
                ticks += 1;
                if this.update(cx, |this, cx| this.tick(ticks, cx)).is_err() {
                    break;
                }
            }
        });
        self.keeping = Some((root.clone(), clock));
        // What is known here comes first, as the remote can be slow to answer.
        self.look(false, cx);
        if live::state(&root).settings.auto {
            self.round(cx);
        } else {
            self.look(true, cx);
        }
    }

    fn tick(&mut self, ticks: u64, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        let settings = live::state(root).settings;
        if settings.auto && ticks.is_multiple_of(settings.every_minutes.max(1)) {
            self.round(cx);
        } else if ticks.is_multiple_of(FETCH) {
            self.look(true, cx);
        }
    }

    /// Every file the app wrote (saves, commands like rename, undo) is for the next round, so a
    /// rename's old and new paths go into one commit.
    fn wrote(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root().map(Path::to_path_buf) else {
            return;
        };
        live::wrote(&root, self.lore.update(cx, |l, _| l.take_written()));
        self.look(false, cx);
    }

    /// Read git again, away from the window. Asked meanwhile, it reads once more after.
    fn look(&mut self, fetch: bool, cx: &mut Context<Self>) {
        let Some(root) = self.root().map(Path::to_path_buf) else {
            return;
        };
        if self.looking {
            self.again = Some(fetch || self.again == Some(true));
            return;
        }
        self.looking = true;
        let looked = background::away(move || drop(live::look(&root, fetch)));
        cx.spawn(async move |this, cx| {
            looked.await;
            let _ = this.update(cx, |this, cx| {
                this.looking = false;
                if let Some(fetch) = this.again.take() {
                    this.look(fetch, cx);
                }
            });
        })
        .detach();
    }

    fn round(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root().map(Path::to_path_buf) else {
            return;
        };
        // Somebody's work is under way: the next tick will do.
        if live::state(&root).busy.is_some() {
            return;
        }
        let task = tasks::start("Syncing with GitHub", "Pull, commit and push", cx);
        let ask = Round {
            auto: true,
            ..Round::default()
        };
        let done = background::away(move || live::round(&root, ask));
        cx.spawn(async move |_, cx| {
            let done = done.await.unwrap_or_else(|| Err("It crashed.".into()));
            cx.update(|cx| tasks::finish(task, done.map(|report| report.moved()), cx));
        })
        .detach();
    }

    fn heard(&mut self, news: News, cx: &mut Context<Self>) {
        if self.lore.read(cx).root().as_ref() != Some(&news.root) {
            return;
        }
        if news.came_in {
            self.lore.update(cx, |l, cx| l.reload_here(cx));
        }
        share(news.root, &news.state, cx);
    }
}

fn share(root: PathBuf, state: &State, cx: &mut App) {
    match serde_json::to_string(state) {
        Ok(json) => Topics::set(root, STATE.into(), Some(json), cx),
        Err(e) => log::warn!("{STATE}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;
    use std::process::Command;
    use std::sync::Arc;

    use lorewright_plugin_ui::Settings;
    use lorewright_sync_api::Configure;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(me)
            .args(args)
            .output();
        let out = out.unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    }

    fn told(root: &Path, cx: &App) -> State {
        let json = Topics::read(root, cx).and_then(|t| t.get(STATE));
        json.map(|j| serde_json::from_str(j).unwrap()).unwrap_or_default()
    }

    /// Git runs on threads of its own, so give it until it is done.
    async fn until(cx: &mut TestAppContext, what: &str, mut yes: impl FnMut(&mut App) -> bool) {
        for _ in 0..400 {
            cx.run_until_parked();
            if cx.update(&mut yes) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("never: {what}");
    }

    /// What Lorewright writes shows as changed, and rounds bring in and send without being asked.
    #[gpui_kit::test]
    async fn keeps_the_vault_in_step(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let tmp = std::env::temp_dir().join(format!("lw-keeper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (hub, root, other) = (tmp.join("hub.git"), tmp.join("vault"), tmp.join("other"));
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Kell.md"), "A river.\n").unwrap();
        git(
            &tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        git(&root, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            git(&root, &["config", k, v]);
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "Start"]);
        git(&root, &["remote", "add", "origin", hub.to_str().unwrap()]);
        git(&root, &["push", "-qu", "origin", "main"]);
        git(&tmp, &["clone", "-q", hub.to_str().unwrap(), "other"]);

        let plugins = crate::plugins::all().installed(&Settings::default(), None);
        let _pinned = lorewright_core::snapshot::pin(plugins.into_snapshot().settled());
        let vault = lorewright_core::Vault::open(&root).unwrap();
        let root = vault.root.clone();
        let lore = cx.new(|_| {
            let mut l = Lore::new();
            l.vault = Some(Arc::new(vault));
            l
        });
        let keeper = cx.new(|cx| Keeper::new(lore.clone(), cx));
        cx.update(|cx| assert_eq!(told(&root, cx), State::default(), "2.0 panels are off"));
        keeper.update(cx, |k, cx| k.start(root.clone(), cx));
        until(cx, "it looks", |cx| told(&root, cx).status.is_some()).await;

        lore.update(cx, |l, cx| {
            let written = l.run(
                "write",
                Box::new(|ops: &mut lorewright_core::ops::Ops| {
                    ops.tx_mut().write("Mine.md", "New.\n".to_string());
                    Ok(())
                }),
                cx,
            );
            written.unwrap();
        });
        until(cx, "it sees what was written", |cx| {
            let changes = told(&root, cx).status.map(|s| s.changes).unwrap_or_default();
            changes.iter().any(|c| c.file == "docs/Mine.md" && c.fresh)
        })
        .await;

        std::fs::write(other.join("docs/Theirs.md"), "From elsewhere.\n").unwrap();
        git(&other, &["add", "."]);
        git(&other, &["commit", "-qm", "Theirs"]);
        git(&other, &["push", "-q"]);
        let how = Configure {
            auto: Some(true),
            every_minutes: Some(1),
            ..Configure::default()
        };
        live::configure(&root, how).unwrap();
        keeper.update(cx, |k, cx| k.tick(1, cx));
        until(cx, "a round goes both ways", |cx| {
            let last = told(&root, cx).last;
            last.is_some_and(|r| (r.committed, r.pushed > 0, r.pulled) == (1, true, 1))
        })
        .await;
        until(cx, "what came in is read", |cx| {
            let vault = lore.read(cx).vault.clone().unwrap();
            vault.index_of("Theirs.md").is_some()
        })
        .await;
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
