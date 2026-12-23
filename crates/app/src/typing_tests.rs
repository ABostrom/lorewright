//! Nothing typed is ever lost, and nothing holds up the typing: the editor and [`Lore`] together,
//! with keys pressed in a real (test) window while files change and plugins stall.

// Rust's own, not the one `gpui_kit::*` brings in.
use core::prelude::v1::test;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gpui_kit::component::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use lorewright_core::hook::{self, Handler, Hook, HookCx, Installed};
use lorewright_core::ops::Ops;
use lorewright_core::snapshot::{self, Pinned, Snapshot};
use lorewright_core::{Journal, Schema, Vault};

use crate::editor::{Mode, NoteEditor};
use crate::state::drafts::Clash;
use crate::state::{Change, Lore, LoreEvent, Made, Stopped};

/// How long the bad plugins stall: as long as a package's call may take.
const STALL: Duration = Duration::from_secs(5);
/// The longest a key press may take. Generous, for a busy test machine; a stall is far beyond it.
const KEY: Duration = Duration::from_millis(900);

/// Where a change made in the background puts how it went.
type Answer = Arc<std::sync::Mutex<Option<Result<Made<()>, Stopped>>>>;

/// An open vault and an editor on it, ready to type at the start of note `A`.
struct Desk<'a> {
    root: PathBuf,
    lore: Entity<Lore>,
    editor: Entity<NoteEditor>,
    cx: &'a mut VisualTestContext,
    _plugins: Pinned,
}

fn desk<'a>(name: &str, hooks: &[Hook], cx: &'a mut TestAppContext) -> Desk<'a> {
    // Plugins run on real threads, so real time passes.
    cx.executor().allow_parking();
    cx.update(gpui_kit::init);
    let root = std::env::temp_dir().join(format!("lw-typing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("docs/A.md"), "one\n").unwrap();
    std::fs::write(root.join("docs/B.md"), "two\n").unwrap();
    let hooks = hooks.iter().map(|&hook| Installed { plugin: "t", hook });
    let installed = Snapshot {
        hooks: hooks.collect(),
        ..Default::default()
    };
    let plugins = snapshot::pin(installed.settled());
    let lore = cx.new(|_| {
        let mut l = Lore::new();
        l.vault = Some(Arc::new(Vault::open(&root).unwrap()));
        l.schema = Some(Arc::new(Schema::default()));
        l.journal = Some(Journal::open(root.join("journal")).unwrap());
        l.current = l.vault.as_ref().unwrap().index_of("A.md");
        l
    });
    let mut editor = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let e = cx.new(|cx| NoteEditor::new(lore.clone(), window, cx));
        e.update(cx, |e, cx| e.set_mode(Mode::Markdown, window, cx));
        editor = Some(e.clone());
        Root::new(e, window, cx)
    });
    cx.run_until_parked();
    Desk {
        root,
        lore,
        editor: editor.unwrap(),
        cx,
        _plugins: plugins,
    }
}

impl Desk<'_> {
    /// Press these keys, each of which must be answered at once.
    fn type_(&mut self, keys: &str) {
        for key in keys.chars() {
            let start = Instant::now();
            self.cx.simulate_input(&key.to_string());
            let took = start.elapsed();
            assert!(took < KEY, "the window froze for {took:?}");
        }
    }

    /// Stop typing for long enough that it's saved.
    fn pause(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(900));
        self.cx.run_until_parked();
    }

    fn shown(&mut self) -> String {
        self.editor.read_with(self.cx, |e, cx| e.shown_text(cx))
    }

    fn disk(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join("docs").join(file)).ok()
    }

    /// Another program writes a note, or deletes it, and the app notices.
    fn outside(&mut self, file: &str, text: Option<&str>) {
        let path = self.root.join("docs").join(file);
        match text {
            Some(t) => std::fs::write(path, t).unwrap(),
            None => std::fs::remove_file(path).unwrap(),
        }
        self.lore.update(self.cx, |l, cx| l.reload_here(cx));
        self.cx.run_until_parked();
    }

    fn clash(&mut self, rel: &str) -> Option<Clash> {
        self.lore.read_with(self.cx, |l, _| l.drafts().get(rel)?.clash)
    }

    fn settle(&mut self, rel: &str, mine: bool) {
        self.lore.update(self.cx, |l, cx| l.settle(rel, mine, cx));
        self.cx.run_until_parked();
    }

    fn open(&mut self, rel: &str) {
        self.lore.update(self.cx, |l, cx| {
            let i = l.vault.as_ref().unwrap().index_of(rel).unwrap();
            l.open_note(i, cx)
        });
        self.cx.run_until_parked();
    }

    /// Let real time pass until `done`, with the window running.
    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < STALL * 3, "never happened: {what}");
            std::thread::sleep(Duration::from_millis(10));
            self.cx.run_until_parked();
        }
    }

    /// Start a change in the background; the answer turns up in what's returned.
    fn change(&mut self, f: impl FnOnce(&mut Ops) -> Result<(), String> + Send + 'static) -> Answer {
        let answer = Answer::default();
        let to = answer.clone();
        let job = self
            .lore
            .update(self.cx, |l, cx| l.run_later(Change::new("change"), f, cx));
        self.cx
            .spawn(async move |_| *to.lock().unwrap() = Some(job.await))
            .detach();
        self.cx.run_until_parked();
        answer
    }
}

impl Drop for Desk<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Live mode is the same editor seen through a gap: typing, moving from block to block, undo and
/// saving all work as in Markdown mode, and a click on a drawn block goes to what was clicked.
#[gpui_kit::test]
fn a_link_picked_from_the_list_is_finished(cx: &mut TestAppContext) {
    let mut d = desk("picked", &[], cx);
    d.type_("[[B");
    d.pause();
    d.cx.simulate_keystrokes("enter");
    d.type_(" too. ");
    assert_eq!(d.shown(), "[[B]] too. one\n");
}

#[gpui_kit::test]
fn live_mode_types_in_place(cx: &mut TestAppContext) {
    let mut d = desk("live", &[], cx);
    let note = "---\nstatus: draft\n---\n# Ash\n\nA **grim** city.\n\n- salt\n- iron\n";
    d.outside("A.md", Some(note));
    d.editor
        .update_in(d.cx, |e, window, cx| e.set_mode(Mode::Live, window, cx));
    d.cx.run_until_parked();
    // It starts in the text, not in the fields.
    d.type_("X");
    assert_eq!(d.shown(), note.replace("# Ash", "X# Ash"));
    // Down through a blank line into the paragraph, which is drawn until the cursor is in it.
    d.cx.simulate_keystrokes("down down end");
    d.type_(" Old");
    let typed = note.replace("# Ash", "X# Ash").replace("city.", "city. Old");
    assert_eq!(d.shown(), typed);
    let place = d.editor.read_with(d.cx, |e, _| e.live_spot_of("iron")).unwrap();
    d.cx.simulate_click(place, Default::default());
    d.cx.simulate_keystrokes("end");
    d.type_("!");
    assert_eq!(d.shown(), typed.replace("- iron", "- iron!"));
    d.pause();
    assert_eq!(d.disk("A.md"), Some(typed.replace("- iron", "- iron!")));
    d.cx.simulate_keystrokes("secondary-z");
    assert_eq!(d.shown(), typed);

    // A picture let go over a drawn paragraph goes below it.
    use gpui_kit::{ExternalPaths, FileDropEvent};
    let from = d.root.with_extension("crest.png");
    std::fs::write(&from, png(3)).unwrap();
    let position = d.editor.read_with(d.cx, |e, _| e.live_spot_of("grim")).unwrap();
    d.cx.simulate_event(FileDropEvent::Entered {
        position,
        paths: ExternalPaths(vec![from.clone()].into()),
    });
    d.cx.run_until_parked();
    d.cx.simulate_event(FileDropEvent::Submit { position });
    let name = from.file_name().unwrap().to_string_lossy().into_owned();
    d.until("the dropped picture", |d| d.shown().contains(&name));
    let with = format!("city. Old\n\n![[{name}]]\n");
    assert_eq!(d.shown(), typed.replace("city. Old\n", &with));
    let _ = std::fs::remove_file(&from);
}

#[gpui_kit::test]
fn a_reload_keeps_what_is_typed(cx: &mut TestAppContext) {
    let mut d = desk("reload", &[], cx);
    d.type_("ab");
    d.outside("C.md", Some("three\n"));
    d.type_("c");
    assert_eq!(d.shown(), "abcone\n");
    d.pause();
    assert_eq!(d.disk("A.md").as_deref(), Some("abcone\n"));
    // Nothing typed: the file's new text comes in, and the cursor keeps its place.
    d.outside("A.md", Some("abcone\nmore\n"));
    assert_eq!(d.shown(), "abcone\nmore\n");
    d.type_("d");
    assert_eq!(d.shown(), "abcdone\nmore\n");
    // Its folder was renamed: the typing goes with it.
    std::fs::create_dir(d.root.join("docs/Old")).unwrap();
    std::fs::rename(d.root.join("docs/A.md"), d.root.join("docs/Old/A.md")).unwrap();
    d.outside("C.md", Some("three\n"));
    d.type_("e");
    d.pause();
    assert_eq!(d.disk("Old/A.md").as_deref(), Some("abcdeone\nmore\n"));
    assert_eq!(d.disk("A.md"), None);
}

#[gpui_kit::test]
fn a_change_underneath_is_settled_by_the_user(cx: &mut TestAppContext) {
    let mut d = desk("clash", &[], cx);
    d.type_("ab");
    d.outside("A.md", Some("theirs\n"));
    assert_eq!(d.clash("A.md"), Some(Clash::Changed));
    d.type_("c");
    d.pause();
    assert_eq!(d.shown(), "abcone\n");
    assert_eq!(d.disk("A.md").as_deref(), Some("theirs\n"), "not saved over it");
    // Going away and coming back changes nothing.
    d.open("B.md");
    assert_eq!(d.shown(), "two\n");
    d.open("A.md");
    assert_eq!(d.shown(), "abcone\n");
    d.settle("A.md", true);
    assert_eq!(d.disk("A.md").as_deref(), Some("abcone\n"));
    assert_eq!(d.clash("A.md"), None);
    // Their text can be had back.
    d.lore.update(d.cx, |l, cx| l.undo(cx)).unwrap();
    d.cx.run_until_parked();
    assert_eq!(d.shown(), "theirs\n");

    // The app didn't notice before the save did: it is caught all the same.
    d.type_("x");
    std::fs::write(d.root.join("docs/A.md"), "theirs again\n").unwrap();
    d.pause();
    assert_eq!(d.clash("A.md"), Some(Clash::Changed));
    assert_eq!(d.disk("A.md").as_deref(), Some("theirs again\n"));
    d.settle("A.md", false);
    assert_eq!(d.shown(), "theirs again\n");
    assert!(d.lore.read_with(d.cx, |l, _| l.drafts().is_empty()));
}

/// Another program changes other words of the note that is being typed in: both stay.
#[gpui_kit::test]
fn changes_in_different_places_are_put_together(cx: &mut TestAppContext) {
    let mut d = desk("together", &[], cx);
    let note = "---\nsize: town\n---\nA mill by [[B]], on the river.\n";
    d.outside("A.md", Some(note));
    // To the end of the note, as each system has it.
    let mac = cfg!(target_os = "macos");
    d.cx.simulate_keystrokes(if mac { "cmd-down" } else { "ctrl-end" });
    d.cx.simulate_keystrokes("up end");
    d.type_(" Old");
    let typed = note.replace("river.", "river. Old");
    assert_eq!(d.shown(), typed);
    let theirs = |t: &str| t.replace("town", "city").replace("[[B]]", "[[Lark's Rest]]");
    d.outside("A.md", Some(&theirs(note)));
    assert_eq!(d.clash("A.md"), None);
    // The cursor is still behind the last word.
    d.type_("er");
    d.pause();
    let both = theirs(&typed).replace("Old", "Older");
    assert_eq!((d.shown(), d.disk("A.md")), (both.clone(), Some(both.clone())));

    // The app didn't notice before the save did.
    d.type_("!");
    let theirs = both.replace("city", "hamlet");
    std::fs::write(d.root.join("docs/A.md"), &theirs).unwrap();
    d.pause();
    let both = theirs.replace("Older", "Older!");
    assert_eq!((d.shown(), d.disk("A.md")), (both.clone(), Some(both)));
    assert!(d.lore.read_with(d.cx, |l, _| l.drafts().is_empty()));
}

/// Another program renames the note that is being typed in: the typing goes with it, and so does the window.
#[gpui_kit::test]
fn typing_follows_a_rename(cx: &mut TestAppContext) {
    let mut d = desk("renamed", &[], cx);
    std::fs::create_dir(d.root.join("docs/Old")).unwrap();
    // A note by the old name elsewhere is not the one.
    d.outside("Old/A.md", Some("another\n"));
    d.type_("ab");
    let journal = Journal::open(d.root.join("journal")).unwrap();
    let root = d.root.clone();
    let rename = |from: &str, to: &str| {
        let vault = Vault::open(&root).unwrap();
        let mut ops = Ops::new(&vault, None, "rename");
        ops.rename(from, to, false).unwrap();
        ops.plan()
            .commit(lorewright_core::Gate::Warn, Some(&journal))
            .unwrap();
    };
    rename("A.md", "Core");
    rename("Core", "Heart");
    d.lore.update(d.cx, |l, cx| l.reload_here(cx));
    d.cx.run_until_parked();
    d.type_("c");
    d.pause();
    assert_eq!(d.shown(), "abcone\n");
    assert_eq!(d.disk("Heart.md").as_deref(), Some("abcone\n"));
    assert_eq!((d.disk("A.md"), d.disk("Core.md")), (None, None));
    assert_eq!(d.disk("Old/A.md").as_deref(), Some("another\n"));

    // Renamed right after a save, before the app has noticed: what's shown stays, and the next letters go
    // to the same note.
    d.type_("d");
    let i = d
        .lore
        .read_with(d.cx, |l, _| l.vault.as_ref().unwrap().index_of("Heart.md"));
    d.pause();
    rename("Heart", "Soul");
    d.lore.update(d.cx, |l, cx| l.open_note(i.unwrap(), cx));
    d.cx.run_until_parked();
    d.type_("e");
    d.lore.update(d.cx, |l, cx| l.reload_here(cx));
    d.cx.run_until_parked();
    d.type_("f");
    d.pause();
    assert_eq!(d.shown(), "abcdefone\n");
    assert_eq!(d.disk("Soul.md").as_deref(), Some("abcdefone\n"));
    assert_eq!(d.disk("Heart.md"), None);

    // While its save waits for another program, too.
    let lock = std::fs::File::create(d.root.join("journal/lock")).unwrap();
    lock.lock().unwrap();
    d.type_("g");
    d.pause();
    drop(lock);
    rename("Soul", "Mind");
    d.lore.update(d.cx, |l, cx| l.reload_here(cx));
    d.type_("h");
    d.pause();
    d.pause();
    assert_eq!(d.disk("Mind.md").as_deref(), Some("abcdefghone\n"));
}

/// Another program holds the vault: no key waits for it, and the text is saved once it lets go.
#[gpui_kit::test]
fn a_busy_vault_holds_up_no_typing(cx: &mut TestAppContext) {
    let mut d = desk("busy", &[], cx);
    let lock = std::fs::File::create(d.root.join("journal/lock")).unwrap();
    lock.lock().unwrap();
    for key in ["a", "b", "c"] {
        d.type_(key);
        let start = Instant::now();
        d.pause();
        assert!(start.elapsed() < KEY, "the window froze");
    }
    assert_eq!(d.disk("A.md").as_deref(), Some("one\n"));
    // Should the app close now, the text is kept.
    d.lore.update(d.cx, |l, cx| l.finish_saves(cx));
    let kept = crate::state::drafts::kept(&d.root.join("journal/unsaved.json"));
    assert_eq!(kept["A.md"].text, "abcone\n");
    drop(lock);
    d.pause();
    assert_eq!(d.disk("A.md").as_deref(), Some("abcone\n"));
    assert!(!d.root.join("journal/unsaved.json").exists());
}

#[gpui_kit::test]
fn a_note_deleted_under_the_typing_can_be_kept(cx: &mut TestAppContext) {
    let mut d = desk("gone", &[], cx);
    d.open("B.md");
    d.open("A.md");
    d.type_("ab");
    d.outside("A.md", None);
    assert_eq!(d.clash("A.md"), Some(Clash::Gone));
    d.type_("c");
    d.pause();
    assert_eq!((d.shown().as_str(), d.disk("A.md")), ("abcone\n", None));
    d.settle("A.md", true);
    assert_eq!(d.disk("A.md").as_deref(), Some("abcone\n"));
    d.type_("d");
    d.outside("A.md", None);
    d.settle("A.md", false);
    assert_eq!((d.shown().as_str(), d.disk("A.md")), ("two\n", None));
}

/// Two notes share a name and one is deleted: its typing never lands on the other's.
#[gpui_kit::test]
fn typing_never_lands_on_a_namesake(cx: &mut TestAppContext) {
    let mut d = desk("namesake", &[], cx);
    std::fs::create_dir(d.root.join("docs/Old")).unwrap();
    d.outside("Old/A.md", Some("old\n"));
    d.type_("ab");
    d.outside("A.md", Some("theirs\n"));
    d.open("Old/A.md");
    d.type_("cd");
    d.outside("Old/A.md", None);
    assert_eq!(d.clash("A.md"), Some(Clash::Changed));
    assert_eq!(d.clash("Old/A.md"), Some(Clash::Gone));
    d.settle("A.md", true);
    d.settle("Old/A.md", true);
    assert_eq!(d.disk("A.md").as_deref(), Some("abone\n"));
    assert_eq!(d.disk("Old/A.md").as_deref(), Some("cdold\n"));
}

#[gpui_kit::test]
fn a_clash_outlives_the_app(cx: &mut TestAppContext) {
    let mut d = desk("restart", &[], cx);
    d.type_("ab");
    d.outside("A.md", Some("theirs\n"));
    d.type_("c");
    d.lore.update(d.cx, |l, cx| l.close(cx));
    let kept = crate::state::drafts::kept(&d.root.join("journal/unsaved.json"));
    assert_eq!(kept["A.md"].text, "abcone\n");
    d.settle("A.md", false);
    assert!(!d.root.join("journal/unsaved.json").exists());
}

fn stall_typing(cx: &HookCx, text: &mut String) -> Result<(), String> {
    if cx.files.iter().any(|f| f == "A.md") {
        std::thread::sleep(STALL);
        text.push_str("rewritten\n");
    }
    Ok(())
}

/// A save hook and an action that each stall for 5 seconds while text is typed: every key is
/// answered at once, the text is saved as typed within the limit, and no letter is lost.
#[gpui_kit::test]
fn stalling_plugins_hold_up_nothing(cx: &mut TestAppContext) {
    let hook = Hook::new(hook::NOTE_SAVING, Handler::Pipeline(&stall_typing));
    let mut d = desk("stall", &[hook], cx);
    d.type_("ab");
    let start = Instant::now();
    d.pause();
    d.type_("cd");
    assert_eq!(d.disk("A.md").as_deref(), Some("one\n"), "the hook has it still");
    d.until("the first save", |d| d.disk("A.md").as_deref() == Some("abone\n"));
    assert!(start.elapsed() < STALL / 2, "the save waited for the hook");
    assert_eq!(d.shown(), "abcdone\n");

    // Two slow actions: one on the note being typed in, one on another.
    let slow = |rel: &'static str| {
        move |ops: &mut Ops| {
            let text = ops.text(rel)?;
            std::thread::sleep(STALL);
            ops.tx_mut().write(rel, format!("{text}acted\n"));
            Ok(())
        }
    };
    let here = d.change(slow("A.md"));
    let there = d.change(slow("B.md"));
    // They start once what is typed so far is in.
    d.until("the typing goes in first", |d| {
        d.disk("A.md").as_deref() == Some("abcdone\n")
    });
    let mut typed = String::from("abcd");
    d.until("the actions end", |d| {
        if typed.len() < 60 {
            d.type_("x");
            typed.push('x');
        }
        assert_eq!(d.shown(), format!("{typed}one\n"));
        here.lock().unwrap().is_some() && there.lock().unwrap().is_some()
    });
    assert_eq!(
        here.lock().unwrap().take().unwrap().unwrap_err(),
        Stopped::Changed("A".into())
    );
    there.lock().unwrap().take().unwrap().unwrap();
    assert_eq!(d.disk("B.md").as_deref(), Some("two\nacted\n"));
    d.type_("z");
    d.pause();
    let all = format!("{typed}zone\n");
    d.until("the last save", |d| d.disk("A.md").as_ref() == Some(&all));
    assert_eq!(d.shown(), all);
    assert_eq!(d.clash("A.md"), None);
}

fn shout(_: &HookCx, text: &mut String) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(200));
    if text.starts_with("no") {
        return Ok(());
    }
    *text = text.replace("one", "ONE!");
    Ok(())
}

fn refuse(cx: &HookCx) -> Result<(), String> {
    let bad = |e: &lorewright_core::tx::Edit| e.after.as_deref().is_some_and(|t| t.contains("bad"));
    if cx.edits.iter().any(bad) {
        return Err("no bad words".into());
    }
    Ok(())
}

#[gpui_kit::test]
fn a_hooks_rewrite_shows_unless_more_was_typed(cx: &mut TestAppContext) {
    let hooks = [
        Hook::new(hook::NOTE_SAVING, Handler::Pipeline(&shout)),
        Hook::new(
            hook::NOTE_BEFORE_SAVE,
            Handler::Gate(&refuse, hook::OnFailure::Allow),
        ),
    ];
    let mut d = desk("rewrite", &hooks, cx);
    d.type_("a");
    d.pause();
    d.type_("b");
    d.until("saved as typed", |d| d.disk("A.md").as_deref() == Some("aone\n"));
    assert_eq!(d.shown(), "abone\n");
    d.pause();
    d.until("the rewrite", |d| d.disk("A.md").as_deref() == Some("abONE!\n"));
    assert_eq!(d.shown(), "abONE!\n");
    // The cursor is where it was, and the rewrite isn't taken for someone else's change.
    d.type_("c");
    d.pause();
    d.until("the next save", |d| {
        d.disk("A.md").as_deref() == Some("abcONE!\n")
    });
    assert_eq!(d.shown(), "abcONE!\n");

    // A refusal keeps the text, here and through a restart, and says why.
    d.type_("bad");
    d.pause();
    let refused = |d: &mut Desk| {
        d.lore
            .read_with(d.cx, |l, _| l.drafts().get("A.md")?.refused.clone())
    };
    d.until("the refusal", |d| refused(d).is_some());
    assert!(refused(&mut d).unwrap().contains("no bad words"));
    assert_eq!(d.shown(), "abcbadONE!\n");
    assert_eq!(d.disk("A.md").as_deref(), Some("abcONE!\n"));
    assert!(d.root.join("journal/unsaved.json").exists());
}

/// Saves of `A.md` that [`index`] has answered or is about to, and whether it may answer the second.
static SAVES: AtomicUsize = AtomicUsize::new(0);
static ANSWER: AtomicBool = AtomicBool::new(false);

fn index(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
    if cx.files.iter().any(|f| f == "A.md") {
        // Held back by the test, not by time: on a busy computer any time is too short.
        let start = Instant::now();
        let first = SAVES.fetch_add(1, Ordering::SeqCst) == 0;
        while !first && !ANSWER.load(Ordering::SeqCst) && start.elapsed() < STALL {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(200));
        ops.tx_mut().write("B.md", "A was saved\n");
    }
    Ok(())
}

/// What a plugin does after a save turns up too, without anyone waiting for it.
#[gpui_kit::test]
fn an_answer_to_a_save_arrives_later(cx: &mut TestAppContext) {
    let hook = Hook::new(hook::NOTE_SAVED, Handler::Event(&index));
    let mut d = desk("answer", &[hook], cx);
    d.type_("a");
    d.pause();
    assert_eq!(d.disk("A.md").as_deref(), Some("aone\n"));
    d.type_("b");
    d.until("the answer", |d| {
        d.disk("B.md").as_deref() == Some("A was saved\n")
    });
    assert_eq!(d.shown(), "abone\n");
    d.open("B.md");
    assert_eq!(d.shown(), "A was saved\n");
    // Closing waits for it.
    d.open("A.md");
    std::fs::write(d.root.join("docs/B.md"), "two\n").unwrap();
    ANSWER.store(true, Ordering::SeqCst);
    d.lore.update(d.cx, |l, cx| l.close(cx));
    assert_eq!(d.disk("A.md").as_deref(), Some("abone\n"));
    assert_eq!(d.disk("B.md").as_deref(), Some("A was saved\n"));
}

/// Another program's change is noticed however soon it comes after a save of our own, and our own
/// saves aren't taken for one.
#[gpui_kit::test]
fn a_change_right_after_a_save_is_noticed(cx: &mut TestAppContext) {
    let mut d = desk("watch", &[], cx);
    d.lore.update(d.cx, |l, _| l.watch());
    let reloads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = reloads.clone();
    let _seen = d.cx.update(|_, cx| {
        cx.subscribe(&d.lore, move |_, ev, _| {
            if matches!(ev, LoreEvent::Reloaded) {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        })
    });
    let poll = |d: &mut Desk| {
        d.lore.update(d.cx, |l, cx| l.poll_outside_changes(cx));
        d.cx.run_until_parked();
    };
    let count = || reloads.load(std::sync::atomic::Ordering::Relaxed);

    // Only our own save: long enough for the news to arrive, and nothing to do about it.
    d.type_("a");
    d.pause();
    std::thread::sleep(Duration::from_millis(300));
    poll(&mut d);
    assert_eq!(count(), 0);

    d.type_("b");
    d.pause();
    assert_eq!(d.disk("A.md").as_deref(), Some("abone\n"));
    std::fs::write(d.root.join("docs/A.md"), "abone\ntheirs\n").unwrap();
    // The first look comes at once, the way the timer's may.
    poll(&mut d);
    d.until("their text", |d| {
        poll(d);
        d.shown() == "abone\ntheirs\n"
    });

    // They put back what we last wrote: that is news too.
    std::fs::write(d.root.join("docs/A.md"), "abone\n").unwrap();
    d.until("the old text", |d| {
        poll(d);
        d.shown() == "abone\n"
    });
}

fn png(shade: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let img = image::RgbImage::from_pixel(4, 4, image::Rgb([shade; 3]));
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A pasted picture goes where the cursor is, into the vault, and to sync; one dropped on the
/// preview goes at the end of the note.
#[gpui_kit::test]
fn a_pasted_picture_is_kept_and_shown(cx: &mut TestAppContext) {
    use gpui_kit::{ClipboardItem, ExternalPaths, FileDropEvent, Image, ImageFormat, point, px};
    let mut d = desk("paste", &[], cx);
    d.type_("ab ");
    d.cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
        ImageFormat::Png,
        png(1),
    )));
    d.cx.dispatch_action(gpui_kit::component::input::Paste);
    // Typed before it is in: it still goes where it was pasted.
    d.type_("c");
    d.until("the picture", |d| d.shown().contains("![["));
    assert_eq!(d.shown(), "ab ![[A picture.png]]cone\n");
    d.pause();
    assert_eq!(d.disk("A.md").as_deref(), Some("ab ![[A picture.png]]cone\n"));
    assert_eq!(
        std::fs::read(d.root.join("images/A picture.png")).unwrap(),
        png(1)
    );
    let (found, written) = d.lore.update(d.cx, |l, _| {
        let found = l.vault.as_ref().unwrap().attachment("A picture.png").is_some();
        (found, l.take_written())
    });
    assert!(found);
    assert_eq!(written, ["docs/A.md", "images/A picture.png"]);
    // Text is pasted as ever.
    d.cx.write_to_clipboard(ClipboardItem::new_string("d".into()));
    d.cx.dispatch_action(gpui_kit::component::input::Paste);
    assert_eq!(d.shown(), "ab ![[A picture.png]]cdone\n");

    let from = d.root.with_extension("seal.png");
    std::fs::write(&from, png(2)).unwrap();
    let editor = d.editor.clone();
    d.cx.update(|window, cx| editor.update(cx, |e, cx| e.set_mode(Mode::Preview, window, cx)));
    d.cx.run_until_parked();
    let position = point(px(200.), px(200.));
    d.cx.simulate_event(FileDropEvent::Entered {
        position,
        paths: ExternalPaths(vec![from.clone()].into()),
    });
    d.cx.run_until_parked();
    d.cx.simulate_event(FileDropEvent::Submit { position });
    let name = from.file_name().unwrap().to_string_lossy().into_owned();
    d.until("the dropped one", |d| d.shown().contains(&name));
    assert_eq!(d.shown(), format!("ab ![[A picture.png]]cdone\n\n![[{name}]]\n"));
    let _ = std::fs::remove_file(&from);
}
