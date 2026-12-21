//! Keep out of the way while another program has the focus: a game, most of all.
//!
//! While the window isn't the active one, it draws at most a few times a second (see
//! [`INACTIVE_FRAME`]) and, on Windows, the whole process (and the git it starts) runs below
//! normal priority, so a background sync or redraw never takes CPU time a game wants.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::Duration;

use gpui_kit::Task;

/// `job`'s answer, or None once `limit` (a timer) is up. A job that is late is dropped: one
/// already running in the background carries on, but its answer goes nowhere.
pub async fn within<T: Unpin + 'static>(mut job: Task<T>, mut limit: Task<()>) -> Option<T> {
    std::future::poll_fn(move |cx| {
        if let Poll::Ready(v) = Pin::new(&mut job).poll(cx) {
            return Poll::Ready(Some(v));
        }
        Pin::new(&mut limit).poll(cx).map(|()| None)
    })
    .await
}

/// Run a plugin's code on a thread of its own, with what is installed now. None if it crashed. A
/// plugin may take seconds, or never come back, so it gets neither the window's thread nor one of
/// the few that the app's own background work shares.
pub fn away<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = Option<T>> + 'static {
    let plugins = lorewright_core::snapshot::current();
    let (tx, rx) = futures::channel::oneshot::channel();
    let started = std::thread::Builder::new().name("plugin".into()).spawn(move || {
        let _ = tx.send(lorewright_core::snapshot::with(plugins, f));
    });
    if let Err(e) = started {
        log::warn!("couldn't start a thread: {e}");
    }
    async move { rx.await.ok() }
}

/// Lets one job of a kind run at a time, so a slow one isn't asked again on every key press.
#[derive(Clone, Default)]
pub struct OneAtATime(Arc<AtomicBool>);

/// Held by the job; dropping it (the job ended, or never got to run) lets the next one start.
pub struct Turn(Arc<AtomicBool>);

impl OneAtATime {
    /// The turn, unless a job has it.
    pub fn take(&self) -> Option<Turn> {
        (!self.0.swap(true, Ordering::AcqRel)).then(|| Turn(self.0.clone()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Longest a window waits between frames while it isn't active. GPUI's default is 30 a second.
pub const INACTIVE_FRAME: Duration = Duration::from_millis(250);

/// Run below normal priority (`true`) or at normal priority again (`false`).
pub fn set_backgrounded(back: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
        };
        let class = if back {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
        if unsafe { SetPriorityClass(GetCurrentProcess(), class) } == 0 {
            log::warn!("couldn't change process priority");
        }
    }
    #[cfg(not(windows))]
    let _ = back;
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one gpui brings in.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn one_job_at_a_time() {
        let jobs = OneAtATime::default();
        let turn = jobs.take().unwrap();
        assert!(jobs.take().is_none());
        drop(turn);
        assert!(jobs.take().is_some());
    }

    #[gpui_kit::test]
    async fn a_late_job_is_let_go(cx: &mut gpui_kit::TestAppContext) {
        let ex = cx.executor();
        let quick = ex.spawn(async { 1 });
        assert_eq!(within(quick, ex.timer(Duration::from_secs(1))).await, Some(1));
        let slow = {
            let ex = ex.clone();
            cx.executor().spawn(async move {
                ex.timer(Duration::from_secs(5)).await;
                1
            })
        };
        let limit = ex.timer(Duration::from_millis(300));
        ex.advance_clock(Duration::from_millis(400));
        assert_eq!(within(slow, limit).await, None);
    }
}
