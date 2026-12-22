//! Doing what a panel asks for ([`Request`]), and running its jobs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lorewright_core::ops::Change;
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault};
use lorewright_panel::{Answer, Event, Props, Request, may_open, may_visit};
use lorewright_plugin::{Applied, Disk, JobCx, Outcome, Terms, Writer};
use lorewright_plugin_ui::{self as ui, Handoff, ViewId, tasks};

use crate::env::Topics;
use crate::view::PanelView;
use crate::write::{Then, write, write_warned};

/// The jobs a panel has running, by the key it gave them, and the files its user picked.
#[derive(Default)]
pub(crate) struct Jobs {
    /// Set to stop one.
    running: BTreeMap<String, Arc<AtomicBool>>,
    /// The paths behind the names the panel was given.
    picked: BTreeMap<String, PathBuf>,
}

impl Jobs {
    /// A name for a file the user gave the panel, which a job can use it by.
    pub fn name_for(&mut self, path: PathBuf) -> String {
        let last = path.file_name().map_or("file".into(), |n| n.to_string_lossy());
        let name = format!("{}/{last}", self.picked.len() + 1);
        self.picked.insert(name.clone(), path);
        name
    }

    /// The files behind the names, with or without the `file:` a dropped one has.
    fn paths(&self, names: &[String]) -> Result<Vec<PathBuf>, String> {
        let path = |n: &String| self.picked.get(n.strip_prefix("file:").unwrap_or(n)).cloned();
        let all = names.iter();
        all.map(|n| path(n).ok_or_else(|| format!("'{n}' isn't a file you picked")))
            .collect()
    }
}

impl PanelView {
    pub(crate) fn carry_out(&mut self, r: Request, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.env.host.clone();
        match r {
            Request::Change { key, change, warned } => {
                let me = cx.entity().downgrade();
                let then: Then = Box::new(move |result: Result<_, _>, window: &mut Window, cx: &mut App| {
                    // The panel may be the one that is asking just now.
                    window.defer(cx, move |_, cx| {
                        let result = result.map(line);
                        let _ = me.update(cx, |v, cx| v.send(Event::Done { key, result }, cx));
                    });
                });
                if warned {
                    let result = write_warned(&host, &change, cx);
                    then(result, window, cx);
                } else {
                    write(&host, self.env.plugin_name, change, then, window, cx);
                }
            }
            Request::Undo { key } => {
                let result = host.undo(cx);
                self.done(key, result.map(line), window, cx);
            }
            Request::OpenNote { note, tab, front } => match self.note_at(&note, cx) {
                Some(i) => match (tab, front) {
                    (true, _) => host.open_in_tab(i, cx),
                    (_, true) => host.show_note(i, cx),
                    _ => host.open_note(i, cx),
                },
                None => say(format!("There is no note '{note}' now."), true, window, cx),
            },
            Request::Ask { what, props } => self.ask_app(&what, &props, window, cx),
            Request::Hand { to, query } => self.hand(&to, None, query, window, cx),
            Request::HandView { to, name, query } => self.hand(&to, Some(&name), query, window, cx),
            Request::EditViews(edit) => host.edit_views(Box::new(move |v| v.edit(edit)), cx),
            Request::Share { topic, json } => {
                let name = lorewright_plugin::offers()
                    .unwrap_or_default()
                    .topic(self.env.plugin, &topic);
                match (name, host.root(cx)) {
                    (Ok(topic), Some(root)) => Topics::set(root, topic, json, cx),
                    (Err(why), _) => say(why, true, window, cx),
                    _ => {}
                }
            }
            Request::Start {
                key,
                job,
                json,
                picked,
                quiet,
            } => match self.jobs.paths(&picked) {
                Ok(picked) => {
                    let start = Start {
                        key,
                        json,
                        picked,
                        quiet,
                    };
                    self.start_job(&job, start, window, cx)
                }
                Err(why) => self.done(key, Err(why), window, cx),
            },
            Request::After { key, ms } => {
                let wait = cx.background_executor().timer(Duration::from_millis(ms));
                let tick = key.clone();
                let task = cx.spawn(async move |this, cx| {
                    wait.await;
                    let _ = this.update(cx, |v, cx| {
                        v.waits.remove(&tick);
                        v.send(Event::Tick { key: tick }, cx)
                    });
                });
                // One already waiting with this key is dropped.
                self.waits.insert(key, task);
            }
            Request::Stop { key } => {
                if let Some(stop) = self.jobs.running.get(&key) {
                    stop.store(true, Ordering::Relaxed);
                }
            }
            Request::Show {
                canvas,
                points,
                camera,
            } => {
                if let Some(c) = self.canvases.get(&canvas) {
                    c.update(cx, |c, cx| c.show(&points, camera, cx));
                }
            }
            Request::Focus { key } => self.put_focus(&key, window, cx),
            Request::Reveal { key, row } => {
                if let Some(l) = self.lists.get_mut(&key) {
                    l.reveal(row);
                }
            }
            Request::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Request::OpenUrl(url) => open_url(&url, window, cx),
            Request::OpenFile(path) => {
                let root = host.root(cx);
                match root.and_then(|r| inside(&r, &path)) {
                    Some(p) if may_open(&path) || p.is_dir() => cx.open_with_system(&p),
                    // It could be a program, and a panel may not run those.
                    Some(p) => cx.reveal_path(&p),
                    None => say(
                        format!("There is no file '{path}' in the vault."),
                        true,
                        window,
                        cx,
                    ),
                }
            }
            Request::Pick {
                key,
                save,
                folder,
                name,
            } => self.pick(key, save, folder, &name, window, cx),
            Request::Say { line, error } => say(line, error, window, cx),
            other => log::warn!(
                "the panel '{}' asked for something this version can't do: {other:?}",
                self.spec.role
            ),
        }
    }

    /// Tell the panel how a request went, after the changes it made have been heard of.
    fn done(
        &mut self,
        key: String,
        result: Result<Answer, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.defer_in(window, |v, _, cx| {
            v.send(Event::Done { key, result }, cx);
        });
    }

    /// A note by path, with or without `.md`, or by name.
    pub(crate) fn note_at(&self, note: &str, cx: &App) -> Option<usize> {
        let vault = self.env.host.vault(cx)?;
        // A path looks through every note, and a name doesn't.
        let path = (note.contains('/') || note.ends_with(".md")).then(|| match note.ends_with(".md") {
            true => vault.index_of(note),
            false => vault.index_of(&format!("{note}.md")),
        });
        path.flatten().or_else(|| {
            let name = named(note.split('#').next()?.trim());
            match vault.resolve(name)? {
                Target::Note(i) => Some(i),
                Target::File => None,
            }
        })
    }

    fn ask_app(&mut self, what: &str, props: &Props, window: &mut Window, cx: &mut Context<Self>) {
        let note = props.text("note").and_then(|n| self.note_at(n, cx));
        let folder = props.text("folder").map(str::to_string);
        let ask = match what {
            "new-note" => match (props.text("name"), folder) {
                (Some(name), _) => Some(ui::Ask::NewNamed(match props.text("trait") {
                    Some(t) => format!("{t}: {name}"),
                    None => name.into(),
                })),
                (None, Some(folder)) => Some(ui::Ask::NewIn(folder)),
                (None, None) => Some(ui::Ask::NewNote {
                    like: props.text("like").map(str::to_string),
                }),
            },
            "rename" => note.map(ui::Ask::Rename),
            "move" => note.map(ui::Ask::Move),
            "delete" => note.map(ui::Ask::Delete),
            "move-folder" => folder.map(ui::Ask::MoveFolder),
            _ => None,
        };
        match ask {
            Some(ask) => self.env.host.ask(ask, window, cx),
            None => log::warn!("the panel '{}' asked for '{what}' with {props:?}", self.spec.role),
        }
    }

    fn hand(
        &mut self,
        to: &str,
        view: Option<&str>,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = &self.env.host;
        let here = host.takers(cx).into_iter().map(|t| t.view);
        let Some(seat) = here
            .chain(self.env.seats.seat(to))
            .find(|v| self.env.seats.role(*v) == to)
        else {
            say(
                format!("There is no '{to}' panel to show it in."),
                true,
                window,
                cx,
            );
            return;
        };
        // A saved view comes with its order and layout only where the app itself shows them.
        let chosen = view.and_then(|name| {
            let views = host.saved_views(cx)?;
            views.list.iter().position(|v| v.name == name)
        });
        match chosen.filter(|_| self.env.seats.seat("browser") == Some(seat)) {
            Some(k) => host.choose_view(k, cx),
            None => host.hand(ViewId(seat.0), Handoff::Query(query), cx),
        }
    }

    fn pick(
        &mut self,
        key: String,
        save: bool,
        folder: bool,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer =
            async move |this: WeakEntity<Self>, cx: &mut AsyncWindowContext, path: Result<_, String>| {
                let _ = this.update(cx, |v, cx| {
                    let result = path.map(|path: Option<PathBuf>| match path {
                        Some(p) => line(v.jobs.name_for(p)),
                        None => Answer::default(),
                    });
                    v.send(Event::Done { key, result }, cx);
                });
            };
        if save && !folder {
            let start = self.env.host.root(cx).unwrap_or_default();
            let asked = cx.prompt_for_new_path(&start, (!name.is_empty()).then_some(name));
            cx.spawn_in(window, async move |this, cx| {
                let path = match asked.await {
                    Ok(Ok(p)) => Ok(p),
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Ok(None),
                };
                answer(this, cx, path).await;
            })
            .detach();
            return;
        }
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match asked.await {
                Ok(Ok(p)) => Ok(p.and_then(|p| p.into_iter().next())),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Ok(None),
            };
            answer(this, cx, path).await;
        })
        .detach();
    }

    fn start_job(&mut self, name: &str, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        let Start {
            key,
            json,
            picked,
            quiet,
        } = start;
        let (Some(job), Some((vault, schema))) = (
            self.env.seats.job(self.env.plugin, name),
            self.env.host.shared_vault(cx),
        ) else {
            self.done(key, Err(format!("there is no job '{name}'")), window, cx);
            return;
        };
        if self.jobs.running.contains_key(&key) {
            self.done(key, Err(format!("'{name}' is still running")), window, cx);
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.jobs.running.insert(key.clone(), stop.clone());
        let (tell, told) = async_channel::unbounded();
        let thread = std::thread::Builder::new()
            .name(format!("job {name}"))
            .stack_size(8 << 20);
        let say = tell.clone();
        let started = thread.spawn(move || {
            let writer = ThroughApp(say.clone());
            let cx = JobCx {
                vault: &vault,
                schema: schema.as_deref(),
                job: job.name,
                writer: &writer,
                picked: &picked,
                tell: &|line, part| {
                    let _ = say.try_send(Told::Progress(line.to_string(), part));
                    !stop.load(Ordering::Relaxed)
                },
            };
            let result = job.call(&cx, &json);
            let _ = say.try_send(Told::Done(result));
        });
        if let Err(e) = started {
            let _ = tell.try_send(Told::Done(Err(e.to_string())));
        }
        // Not the panel's task: shut, it no longer hears of the job, which runs on to its end.
        let (host, id) = (
            self.env.host.clone(),
            (!quiet).then(|| tasks::start(job.about, "", cx)),
        );
        let (me, from) = (cx.entity().downgrade(), self.env.plugin_name);
        let window = window.window_handle();
        cx.to_async()
            .spawn(async move |cx| {
                while let Ok(told) = told.recv().await {
                    let ended = matches!(told, Told::Done(_));
                    if let Told::Write(change, answer) = told {
                        let asked = window.update(cx, |_, window, cx| {
                            let then = Box::new(move |r: Result<_, _>, _: &mut Window, _: &mut App| {
                                let _ = answer.send(r);
                            });
                            write(&host, from, change, then, window, cx);
                        });
                        // With no window left the answer is dropped, which the job hears as a no.
                        drop(asked);
                        continue;
                    }
                    cx.update(|cx| hear_job(told, &key, &me, id, cx));
                    if ended {
                        break;
                    }
                }
            })
            .detach();
    }
}

/// A job as a panel asked for it.
struct Start {
    key: String,
    json: String,
    picked: Vec<PathBuf>,
    quiet: bool,
}

/// What comes from a job's thread.
enum Told {
    Progress(String, Option<f32>),
    /// A change to write, and where to say how it went.
    Write(Change, mpsc::Sender<Result<String, String>>),
    Done(Result<Answer, String>),
}

fn hear_job(told: Told, key: &str, panel: &WeakEntity<PanelView>, id: Option<tasks::TaskId>, cx: &mut App) {
    let event = match told {
        Told::Progress(line, part) => {
            if let Some(id) = id {
                tasks::progress(id, line.clone(), part, cx);
            }
            Event::Progress {
                key: key.into(),
                line,
                part,
            }
        }
        Told::Write(..) => return,
        Told::Done(result) => {
            if let Some(id) = id {
                let said = result.as_ref().map(|a| a.line.clone()).map_err(Clone::clone);
                tasks::finish(id, said, cx);
            }
            Event::Done {
                key: key.into(),
                result,
            }
        }
    };
    let _ = panel.update(cx, |v, cx| {
        if matches!(event, Event::Done { .. }) {
            v.jobs.running.remove(key);
        }
        v.send(event, cx);
    });
}

/// Writes a job's changes the way the app writes its own, so the panels, the open note, Undo and
/// sync all know of them.
struct ThroughApp(async_channel::Sender<Told>);

impl Writer for ThroughApp {
    fn apply(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        change: Change,
        terms: Terms,
    ) -> Result<Applied, String> {
        if terms.dry_run || change.is_empty() {
            return Disk.apply(vault, schema, change, terms);
        }
        let files = change.edits.iter().map(|e| e.rel.clone()).collect();
        let (answer, answered) = mpsc::channel();
        let gone = "Lorewright is closing";
        let asked = self.0.try_send(Told::Write(change, answer));
        asked.map_err(|_| gone.to_string())?;
        let mut done = Applied {
            files,
            ..Default::default()
        };
        match answered.recv().map_err(|_| gone.to_string())? {
            Ok(_) => done.outcome = Outcome::Written,
            Err(why) => {
                done.outcome = Outcome::Refused;
                done.why = why;
            }
        }
        Ok(done)
    }
}

/// A note's name, from its path or a link to it.
pub(crate) fn named(note: &str) -> &str {
    let last = note.rsplit('/').next().unwrap_or(note);
    last.strip_suffix(".md").unwrap_or(last)
}

fn line(line: String) -> Answer {
    Answer { line, json: None }
}

fn say(line: String, error: bool, window: &mut Window, cx: &mut App) {
    let note = match error {
        true => Notification::error(line),
        false => Notification::new().message(line),
    };
    window.push_notification(note, cx);
}

/// Open a web page, and only that: other schemes start programs.
pub(crate) fn open_url(url: &str, window: &mut Window, cx: &mut App) {
    match may_visit(url) {
        true => cx.open_url(url),
        false => say(format!("'{url}' isn't a web address."), true, window, cx),
    }
}

/// `path` in the vault at `root`, if it is there and doesn't lead out of it.
pub(crate) fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let path = root.join(path).canonicalize().ok()?;
    path.starts_with(&root).then_some(path)
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn a_job_gets_only_files_that_were_given() {
        let mut jobs = Jobs::default();
        let a = jobs.name_for("/tmp/a.png".into());
        let b = jobs.name_for("/home/a.png".into());
        assert_eq!((a.as_str(), b.as_str()), ("1/a.png", "2/a.png"));
        let got = jobs.paths(&[format!("file:{b}"), a]).unwrap();
        assert_eq!(got, [PathBuf::from("/home/a.png"), PathBuf::from("/tmp/a.png")]);
        assert!(jobs.paths(&["/etc/passwd".into()]).is_err());
    }

    #[test]
    fn files_open_only_from_inside_the_vault() {
        let root = std::env::temp_dir().join(format!("lorewright-inside-{}", std::process::id()));
        std::fs::create_dir_all(root.join("vault/docs")).unwrap();
        std::fs::write(root.join("vault/docs/a.md"), "").unwrap();
        std::fs::write(root.join("b.md"), "").unwrap();
        let vault = root.join("vault");
        assert!(inside(&vault, "docs/a.md").is_some());
        assert!(inside(&vault, "../b.md").is_none());
        assert!(inside(&vault, root.join("b.md").to_str().unwrap()).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
