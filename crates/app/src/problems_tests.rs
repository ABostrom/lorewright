//! The Problems panel in a real (test) window: a fix is picked, shown, made and undone.

// Rust's own, not the one `gpui_kit::*` brings in.
use core::prelude::v1::test;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::Root;
use gpui_kit::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use lorewright_core::check::{Finding, Findings, Fix};
use lorewright_core::{Journal, Schema, Vault};

use super::{Preview, Problems};
use crate::state::{Lore, LoreEvent};

const KIND: &str = "broken link (body)";

struct Desk<'a> {
    root: PathBuf,
    lore: Entity<Lore>,
    panel: Entity<Problems>,
    cx: &'a mut VisualTestContext,
}

fn fix(name: &'static str, op: &'static str, field: &str, value: &str) -> Fix {
    Fix::new(name, "A.md", op, field, value)
}

fn desk<'a>(name: &str, found: Finding, cx: &'a mut TestAppContext) -> Desk<'a> {
    // A change is worked out and written on real threads, so real time passes.
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let root = std::env::temp_dir().join(format!("lw-problems-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/A.md"), "Below [[Milford]].\n").unwrap();
    std::fs::write(root.join("docs/Millford.md"), "A mill.\n").unwrap();
    let lore = cx.new(|_| {
        let mut l = Lore::new();
        l.vault = Some(Arc::new(Vault::open(&root).unwrap()));
        l.schema = Some(Arc::new(Schema::default()));
        l.journal = Some(Journal::open(root.join("journal")).unwrap());
        l.findings = Arc::new(Findings::from([(KIND, vec![found])]));
        l
    });
    let mut panel = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let p = cx.new(|cx| Problems::new(lore.clone(), cx));
        panel = Some(p.clone());
        Root::new(p, window, cx)
    });
    cx.run_until_parked();
    Desk {
        root,
        lore,
        panel: panel.unwrap(),
        cx,
    }
}

impl Desk<'_> {
    fn press(&mut self, button: String) {
        // The name is asked for as a constant.
        let name: &'static str = Box::leak(button.into_boxed_str());
        let at = self.cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
        self.cx.simulate_click(at.center(), Modifiers::default());
        self.cx.run_until_parked();
    }

    fn pick(&mut self, k: usize) {
        self.panel.update(self.cx, |p, cx| p.pick(k, cx));
        self.until("a preview", |p| {
            !matches!(p.open.as_ref().unwrap().preview, Preview::Working)
        });
    }

    fn until(&mut self, what: &str, done: impl Fn(&Problems) -> bool) {
        let start = Instant::now();
        while !self.panel.read_with(self.cx, |p, _| done(p)) {
            assert!(start.elapsed() < Duration::from_secs(20), "never: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.run_until_parked();
        }
    }

    fn note(&self) -> String {
        std::fs::read_to_string(self.root.join("docs/A.md")).unwrap()
    }
}

#[gpui_kit::test]
fn a_guess_is_picked_seen_and_made(cx: &mut TestAppContext) {
    let f = Finding::new("A.md", "[[Milford]]")
        .fix(fix("link-to", "relink", "Milford", "Millford"))
        .fix(fix("take-off", "unlink", "Milford", ""))
        .guess();
    let id = f.id(KIND);
    let mut d = desk("guess", f, cx);
    d.press(format!("mend-{id}"));
    let (picked, sure) = d
        .panel
        .read_with(d.cx, |p, _| (p.open.as_ref().unwrap().picked, p.sure));
    assert_eq!((picked, sure), (None, 0), "nothing is picked for the user");
    // Nothing to make yet.
    d.press("mend-make".into());
    assert_eq!(d.note(), "Below [[Milford]].\n");
    d.pick(0);
    d.panel.read_with(d.cx, |p, _| {
        let Preview::Ready { files, .. } = &p.open.as_ref().unwrap().preview else {
            panic!("no preview")
        };
        assert_eq!(files.len(), 1);
        assert!(files[0].lines.contains(&(true, "Below [[Millford]].".into())));
    });
    assert_eq!(d.note(), "Below [[Milford]].\n", "seeing it writes nothing");
    d.press("mend-make".into());
    d.until("made", |p| p.open.is_none());
    assert_eq!(d.note(), "Below [[Millford]].\n");
}

#[gpui_kit::test]
fn a_change_that_was_overtaken_is_not_written(cx: &mut TestAppContext) {
    let f = Finding::new("A.md", "[[Milford]]").fix(fix("take-off", "unlink", "Milford", ""));
    let id = f.id(KIND);
    let mut d = desk("overtaken", f, cx);
    // Asked for from another panel.
    d.lore.update(d.cx, |_, cx| cx.emit(LoreEvent::Mend(id)));
    d.until(
        "a preview",
        |p| matches!(&p.open, Some(o) if matches!(o.preview, Preview::Ready { .. })),
    );
    std::fs::write(d.root.join("docs/A.md"), "Rewritten, by [[Milford]].\n").unwrap();
    d.press("mend-make".into());
    d.until("an answer", |p| p.said.is_some());
    assert_eq!(d.note(), "Rewritten, by [[Milford]].\n");
}
