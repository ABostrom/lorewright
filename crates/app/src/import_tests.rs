//! The Import window on a real (test) window: read, look over, bring in, take back.

// Rust's own, not the one `gpui_kit::*` brings in.
use core::prelude::v1::test;
use std::path::Path;
use std::time::{Duration, Instant};

use gpui_kit::component::Root;
use gpui_kit::{TestAppContext, VisualTestContext};
use lorewright_core::Journal;
use lorewright_core::snapshot::{self, Pinned};
use lorewright_plugin::Plugins;

use super::*;

struct Desk<'a> {
    dir: PathBuf,
    lore: Entity<Lore>,
    view: Entity<Import>,
    cx: &'a mut VisualTestContext,
    _plugins: Pinned,
}

fn write(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// The window over a vault with one note, `Oldtown`, and a folder `old` of notes to bring in.
fn desk<'a>(name: &str, cx: &'a mut TestAppContext) -> Desk<'a> {
    // Importers run on real threads, so real time passes.
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let dir = std::env::temp_dir().join(format!("lw-app-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("vault");
    write(&root.join("docs/Oldtown.md"), "Here first.\n");
    write(
        &root.join(".types/person.toml"),
        "name = \"person\"\n[fields.home]\ntype = \"link\"\n",
    );
    write(&dir.join("old/People/Edda.md"), "She waits. ![[edda.png]]\n");
    write(&dir.join("old/People/Kin/Brann.md"), "Her brother.\n");
    write(&dir.join("old/Oldtown.md"), "Theirs.\n");
    write(&dir.join("old/edda.png"), "a picture");
    let formats = Plugins::new(vec![&lorewright_import::IMPORT]);
    let on = formats.installed(&Default::default(), None).into_snapshot();
    let plugins = snapshot::pin(on.settled());
    let lore = cx.new(|_| {
        let mut l = Lore::new();
        l.vault = Some(Arc::new(Vault::open(&root).unwrap()));
        l.schema = Some(Arc::new(Schema::load(&root.join(".types")).unwrap()));
        l.journal = Some(Journal::open(dir.join("journal")).unwrap());
        l
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let v = cx.new(|cx| Import::new(lore.clone(), window, cx));
        view = Some(v.clone());
        Root::new(v, window, cx)
    });
    cx.run_until_parked();
    Desk {
        dir,
        lore,
        view: view.unwrap(),
        cx,
        _plugins: plugins,
    }
}

impl Desk<'_> {
    fn until(&mut self, what: &str, done: impl Fn(&Import, &App) -> bool) {
        let start = Instant::now();
        while !self.view.read_with(self.cx, |v, cx| done(v, cx)) {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "never happened: {what}"
            );
            std::thread::sleep(Duration::from_millis(10));
            self.cx.run_until_parked();
        }
    }

    /// Pick markdown and this folder, and wait for it to be read.
    fn look_at(&mut self, source: &str) {
        let path = self.dir.join(source).display().to_string();
        self.view.update_in(self.cx, |v, window, cx| {
            v.path.update(cx, |s, cx| s.set_value(path, window, cx));
            let k = v.formats.iter().position(|i| i.name == "markdown").unwrap();
            v.format = Some(k);
            v.read(cx);
            assert!(v.reading);
        });
        self.until("read", |v, _| !v.reading);
    }

    fn docs(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join("vault/docs").join(file)).ok()
    }
}

impl Drop for Desk<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[gpui_kit::test]
fn notes_are_shown_then_brought_in_and_taken_back(cx: &mut TestAppContext) {
    let mut d = desk("whole", cx);
    d.look_at("old");
    d.view.read_with(d.cx, |v, _| {
        let p = v.preview.as_ref().unwrap();
        assert_eq!((p.created, p.updated, p.here), (2, 0, 1));
        // (Switching the pack on would change the plugins under the other tests.)
        assert!(v.pack && !v.bare, "the world pack is offered");
        let folders = [("", 3), ("People", 1), ("People/Kin", 1)];
        assert_eq!(p.folders(), folders.map(|(f, n)| (f.to_string(), n)));
    });
    assert_eq!(d.docs("People/Edda.md"), None, "only looked at");

    // A trait for a folder is one for the folders in it.
    d.view
        .update(d.cx, |v, cx| v.choose_trait("People", Some("person".into()), cx));
    d.until("worked out again", |v, _| !v.reading);
    d.view.read_with(d.cx, |v, _| {
        let notes = &v.preview.as_ref().unwrap().notes;
        assert!(
            notes.contains(&("Brann".into(), "person · People/Kin".into())),
            "{notes:?}"
        );
    });

    d.view.update_in(d.cx, |v, window, cx| {
        v.go(window, cx);
        // Pressed twice is still one import.
        v.go(window, cx);
    });
    let lore = d.lore.clone();
    d.until("brought in", |_, cx| {
        lore.read(cx).vault.as_ref().unwrap().notes.len() == 3
    });
    let edda = d.docs("People/Edda.md").unwrap();
    assert!(
        edda.contains("components: [person]") && edda.contains("She waits."),
        "{edda}"
    );
    assert_eq!(d.docs("Oldtown.md").as_deref(), Some("Here first.\n"));

    let undone = d.lore.update(d.cx, |l, cx| l.undo(cx)).unwrap();
    assert_eq!(undone, "import from Markdown files");
    assert_eq!(d.docs("People/Edda.md"), None);
}

#[gpui_kit::test]
fn notes_already_here_are_replaced_only_when_asked(cx: &mut TestAppContext) {
    let mut d = desk("update", cx);
    d.view.update(d.cx, |v, _| v.update = true);
    d.look_at("old");
    d.view.read_with(d.cx, |v, _| {
        let p = v.preview.as_ref().unwrap();
        assert_eq!((p.created, p.updated, p.here), (2, 1, 0));
    });
}

#[gpui_kit::test]
fn a_source_that_is_not_there_says_so(cx: &mut TestAppContext) {
    let mut d = desk("missing", cx);
    d.look_at("nowhere");
    d.view.read_with(d.cx, |v, _| {
        assert!(v.preview.is_none());
        assert!(v.error.as_ref().unwrap().contains("no such file or folder"));
    });
    // Another choice starts afresh.
    d.look_at("old");
    d.view
        .read_with(d.cx, |v, _| assert!(v.error.is_none() && v.preview.is_some()));
}
