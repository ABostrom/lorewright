//! Background tasks: what the app is doing off to the side (checking for updates, syncing,
//! writing PDFs, redrawing maps), so the bottom bar can say so, the way Rider's does.
//!
//! A task is started, may report a detail and a fraction done, and ends as done or failed with a
//! line saying how it went. The app shows the running ones in the status bar and keeps the
//! finished ones for a while in the tasks list. Anything with a `&mut App` can report: the app
//! itself and every plugin's view.

use std::time::{Duration, Instant, SystemTime};

use gpui_kit::{App, BorrowAppContext as _, Global, SharedString};

/// How many finished tasks the list keeps.
const KEEP: usize = 40;
/// How long a finished task's line stays in the status bar.
pub const LINGER: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TaskId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub id: TaskId,
    /// What it is, as a verb: "Checking for updates".
    pub label: SharedString,
    /// What it's at now, or how it ended: "Downloading 1.0.1-pre.103", "Up to date".
    pub detail: SharedString,
    /// Fraction done, 0 to 1, when it's known.
    pub progress: Option<f32>,
    pub state: State,
    pub started: Instant,
    /// Wall-clock start, for "at 12:31" in the list.
    pub started_at: SystemTime,
    pub ended: Option<Instant>,
}

impl Task {
    pub fn running(&self) -> bool {
        self.state == State::Running
    }

    /// Ended within [`LINGER`]: still worth a line in the status bar.
    pub fn fresh(&self) -> bool {
        self.ended.is_some_and(|e| e.elapsed() < LINGER)
    }

    /// How long it took, or has taken so far.
    pub fn took(&self) -> Duration {
        self.ended.unwrap_or_else(Instant::now) - self.started
    }
}

/// Every task this session, newest last.
#[derive(Default)]
pub struct Tasks {
    next: u64,
    list: Vec<Task>,
}

impl Global for Tasks {}

impl Tasks {
    pub fn all(&self) -> &[Task] {
        &self.list
    }

    pub fn running(&self) -> impl Iterator<Item = &Task> {
        self.list.iter().filter(|t| t.running())
    }

    /// The newest task to have ended.
    pub fn last_ended(&self) -> Option<&Task> {
        self.list
            .iter()
            .filter(|t| t.ended.is_some())
            .max_by_key(|t| t.ended)
    }

    pub fn get(&self, id: TaskId) -> Option<&Task> {
        self.list.iter().find(|t| t.id == id)
    }

    fn task(&mut self, id: TaskId) -> Option<&mut Task> {
        self.list.iter_mut().find(|t| t.id == id)
    }

    fn trim(&mut self) {
        let ended = self.list.iter().filter(|t| !t.running()).count();
        let mut drop = ended.saturating_sub(KEEP);
        self.list.retain(|t| {
            if drop > 0 && !t.running() {
                drop -= 1;
                false
            } else {
                true
            }
        });
    }
}

fn with<R>(cx: &mut App, f: impl FnOnce(&mut Tasks) -> R) -> R {
    if !cx.has_global::<Tasks>() {
        cx.set_global(Tasks::default());
    }
    cx.update_global(|t: &mut Tasks, _| f(t))
}

/// The tasks, for showing them.
pub fn read(cx: &App) -> Option<&Tasks> {
    cx.has_global::<Tasks>().then(|| cx.global::<Tasks>())
}

/// Start a task. `detail` says what it's doing first ("" for nothing more than the label).
pub fn start(label: impl Into<SharedString>, detail: impl Into<SharedString>, cx: &mut App) -> TaskId {
    let id = with(cx, |t| {
        t.next += 1;
        let id = TaskId(t.next);
        t.list.push(Task {
            id,
            label: label.into(),
            detail: detail.into(),
            progress: None,
            state: State::Running,
            started: Instant::now(),
            started_at: SystemTime::now(),
            ended: None,
        });
        id
    });
    cx.refresh_windows();
    id
}

/// Say what a running task is at, and how far along it is when that's known.
pub fn progress(id: TaskId, detail: impl Into<SharedString>, done: Option<f32>, cx: &mut App) {
    let detail = detail.into();
    let changed = with(cx, |t| match t.task(id) {
        Some(task) if task.running() => {
            let done = done.map(|d| d.clamp(0., 1.));
            let changed = task.detail != detail || task.progress != done;
            task.detail = detail;
            task.progress = done;
            changed
        }
        _ => false,
    });
    if changed {
        cx.refresh_windows();
    }
}

/// End a task that went as it should, with a line saying how it went.
pub fn done(id: TaskId, outcome: impl Into<SharedString>, cx: &mut App) {
    end(id, State::Done, outcome.into(), cx)
}

/// End a task that didn't, with why.
pub fn failed(id: TaskId, why: impl Into<SharedString>, cx: &mut App) {
    end(id, State::Failed, why.into(), cx)
}

/// End a task from a result: `Ok` lines are done, `Err` lines failed.
pub fn finish(id: TaskId, result: Result<String, String>, cx: &mut App) {
    match result {
        Ok(s) => done(id, s, cx),
        Err(e) => failed(id, e, cx),
    }
}

fn end(id: TaskId, state: State, outcome: SharedString, cx: &mut App) {
    with(cx, |t| {
        if let Some(task) = t.task(id) {
            task.state = state;
            task.detail = outcome;
            task.progress = None;
            task.ended = Some(Instant::now());
        }
        t.trim();
    });
    cx.refresh_windows();
    // Draw again once the line has had its time in the status bar, so it goes.
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(LINGER + Duration::from_millis(50))
            .await;
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_running_tasks_when_trimming() {
        let mut t = Tasks::default();
        for i in 0..(KEEP + 5) {
            t.next += 1;
            t.list.push(Task {
                id: TaskId(t.next),
                label: format!("t{i}").into(),
                detail: "".into(),
                progress: None,
                state: if i == 0 { State::Running } else { State::Done },
                started: Instant::now(),
                started_at: SystemTime::now(),
                ended: (i != 0).then(Instant::now),
            });
        }
        t.trim();
        assert_eq!(t.list.iter().filter(|x| !x.running()).count(), KEEP);
        assert!(t.list[0].running(), "the running task stays");
        assert_eq!(t.list.last().unwrap().label.as_ref(), format!("t{}", KEEP + 4));
    }
}
