//! What the plugins add to the core, as one value that is swapped whole.
//!
//! The plugin host (`lorewright_plugin::Plugins::install`) builds a [`Snapshot`] from the
//! switched-on plugins and hands it over with [`install`]. Everything that asks what is installed
//! (the checker's rules, the schema's traits, hooks, renderers...) reads [`current`], one `Arc`
//! behind one lock, so nobody ever sees one plugin's rules with another set's types. Work that
//! takes a while holds on to the snapshot it started with by running inside [`with`].

use std::any::Any;
use std::cell::RefCell;
use std::sync::{Arc, LazyLock, RwLock};

use crate::action::Action;
use crate::check::Rule;
use crate::complete::Completer;
use crate::hook::{self, Point};
use crate::render::{Card, LiveBlock, Renderer};
use crate::visibility::Hider;

/// Everything the switched-on plugins add, each list in plugin order.
#[derive(Clone, Default)]
pub struct Snapshot {
    /// The checker's rules.
    pub rules: Vec<&'static dyn Rule>,
    /// Trait schemas, as `.types` file text. A vault's own file for the same trait wins.
    pub types: Vec<&'static str>,
    /// A world pack is on: its traits type a vault even when it has no `.types` folder.
    pub world_pack: bool,
    /// What decides which lines each audience mustn't read.
    pub hiders: Vec<Arc<dyn Hider>>,
    pub actions: Vec<Action>,
    /// Hook points plugins bring, with whose they are.
    pub points: Vec<(&'static str, Point)>,
    pub hooks: Vec<hook::Installed>,
    pub renderers: Vec<(&'static str, Renderer)>,
    /// How plugins' own callouts are shown, by the word in `[!word]`.
    pub cards: Vec<(&'static str, Card)>,
    /// Code blocks that are views of the vault, with whose they are.
    pub live_blocks: Vec<(&'static str, LiveBlock)>,
    pub completers: Vec<(&'static str, Completer)>,
    /// Reads a running plugin's setting, by its id and the setting's key.
    pub setting: Option<fn(&str, &str) -> Option<String>>,
    /// The plugin host's own part (exporters, contracts, settings...). The core only carries it,
    /// so that it is swapped together with the rest.
    pub host: Option<Arc<dyn Any + Send + Sync>>,
}

static CURRENT: LazyLock<RwLock<Arc<Snapshot>>> = LazyLock::new(Default::default);

thread_local! {
    /// The snapshots this thread is running [`with`], innermost last.
    static PINNED: RefCell<Vec<Arc<Snapshot>>> = const { RefCell::new(Vec::new()) };
}

impl Snapshot {
    /// Ready for use: what can't stand is dropped and reported (`lorewright hooks`). That is a
    /// hook point whose name is taken, a hook at no point or of another kind than its point, and
    /// a second renderer or live block for a language.
    pub fn settled(mut self) -> Arc<Self> {
        hook::settle(&mut self.points, &mut self.hooks);
        let mut langs: Vec<&'static str> = Vec::new();
        self.renderers.retain(|(_, r)| {
            let new = !langs.iter().any(|l| l.eq_ignore_ascii_case(r.lang));
            langs.push(r.lang);
            new
        });
        self.live_blocks.retain(|(_, b)| {
            let new = !langs.iter().any(|l| l.eq_ignore_ascii_case(b.lang));
            langs.push(b.lang);
            new
        });
        Arc::new(self)
    }
}

/// What is installed now: the snapshot this thread is running [`with`], else the process's.
pub fn current() -> Arc<Snapshot> {
    PINNED
        .with(|p| p.borrow().last().cloned())
        .unwrap_or_else(|| CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// Replace everything installed, in one step.
pub fn install(new: Snapshot) {
    let new = new.settled();
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = new;
}

/// Change part of what is installed (one setting's new value), as one step: readers see the old
/// snapshot or the new one. `f` must not ask what is installed. Inside [`with`] it changes that
/// thread's snapshot.
pub fn update(f: impl FnOnce(&mut Snapshot)) {
    let pinned = PINNED.with(|p| p.borrow().last().cloned());
    if let Some(mut s) = pinned {
        f(Arc::make_mut(&mut s));
        PINNED.with(|p| *p.borrow_mut().last_mut().expect("just read") = s);
        return;
    }
    let mut now = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    f(Arc::make_mut(&mut now));
}

/// Run `f` with `snapshot` as what is installed on this thread, whatever the process installs
/// meanwhile: a background check keeps the rules that go with its schema, and a test has plugins
/// of its own. Threads `f` starts need their own `with`.
pub fn with<T>(snapshot: Arc<Snapshot>, f: impl FnOnce() -> T) -> T {
    let _pinned = pin(snapshot);
    f()
}

/// [`with`], until the guard is dropped (at the end of a test, say). Drop guards in the reverse
/// of the order they were made.
#[must_use = "the snapshot is let go of when this is dropped"]
pub fn pin(snapshot: Arc<Snapshot>) -> Pinned {
    PINNED.with(|p| p.borrow_mut().push(snapshot));
    Pinned(std::marker::PhantomData)
}

/// Holds a snapshot in place on this thread: see [`pin`].
pub struct Pinned(std::marker::PhantomData<*const ()>);

impl Drop for Pinned {
    fn drop(&mut self) {
        PINNED.with(|p| {
            p.borrow_mut().pop();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(t: &'static str) -> Snapshot {
        Snapshot {
            types: vec![t],
            world_pack: t == "new",
            ..Default::default()
        }
    }

    #[test]
    fn a_pinned_snapshot_is_this_threads_alone() {
        with(typed("old").settled(), || {
            assert_eq!(current().types, ["old"]);
            std::thread::spawn(|| assert!(current().types.is_empty()))
                .join()
                .unwrap();
            // A change made here stays here, and one already handed out never moves.
            let held = current();
            update(|s| s.types.push("more"));
            assert_eq!(current().types, ["old", "more"]);
            assert_eq!(held.types, ["old"]);
            with(typed("new").settled(), || assert!(current().world_pack));
            assert!(!current().world_pack);
            // A crash inside lets go of it too.
            let _ = crate::crash::catch(|| with(typed("new").settled(), || panic!("on purpose")));
            assert_eq!(current().types, ["old", "more"]);
        });
        assert!(current().types.is_empty());
    }
}
