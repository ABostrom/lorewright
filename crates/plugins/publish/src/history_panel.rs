//! The History panel, as plain data (docs/Panels.md). "This note" has every saved version of the open
//! note: pick one to see what differs from the note now, and put it back. "Deleted" has the notes
//! that are gone, to bring back, and "Since" the ones changed in the last day, week or month.
//!
//! The versions come from Lorewright's git engine (`lorewright.history`), asked from jobs. Putting one
//! back is an ordinary change: Undo takes it back, and nothing is committed.

use std::collections::BTreeSet;

use lorewright_panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Value, button, card, choice, column, item, list,
    nothing, option, row, scroll, space, tab, tabs, text,
};
use lorewright_plugin::{Job, JobCx, Outcome};
use lorewright_sync_api::{self as api, All, At, Changed, Deleted, Of, Since, Version, file_of, note_of};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::history::{self, Comparison};
use crate::{answer, given};

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "history",
        title: "History",
        tip: "Every saved version of the open note, deleted notes, and what changed lately",
        icon: "rotate-ccw-clock",
        home: Dock::Right,
        slots: Vec::new(),
        takes: None,
        keys: &[],
        was: &["HistoryView"],
        make: &|cx, saved| Box::new(HistoryPanel::new(cx, saved)),
    }
}

pub fn jobs() -> Vec<Job> {
    let job = |name, about, run| Job { name, about, run };
    vec![
        job("versions", "Reading the history", &|cx, json| {
            answer(api::VERSIONS.ask(&cx.seat(), &given(json)?))
        }),
        job("deleted", "Reading the history", &|cx, _| {
            answer(api::DELETED.ask(&cx.seat(), &All {}))
        }),
        job("since", "Reading the history", &|cx, json| {
            answer(api::SINCE.ask(&cx.seat(), &given(json)?))
        }),
        job("compare", "Comparing versions", &compare),
        job("put-back", "Putting a note back", &put_back),
    ]
}

/// What the note at `note` differs by from how it was.
#[derive(Serialize, Deserialize)]
struct Compare {
    note: String,
    was: At,
}

fn compare(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let ask: Compare = given(json)?;
    let old = api::TEXT.ask(&cx.seat(), &ask.was).map_err(crate::why)?.text;
    let now = cx.vault.read_file(&ask.note).ok_or("the note is gone")?;
    answer(Ok(history::compare(&old, &now.replace("\r\n", "\n"))))
}

/// Make a file as it was.
#[derive(Serialize, Deserialize)]
struct PutBack {
    file: String,
    was: At,
    /// The undo step's name.
    label: String,
    /// Which text it is: `in version 3 (2026-12-01)`.
    what: String,
}

fn put_back(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let ask: PutBack = given(json)?;
    let text = api::TEXT.ask(&cx.seat(), &ask.was).map_err(crate::why)?.text;
    let done = cx.change(&ask.label, |ops| {
        history::restore(ops, &ask.file, &text, &ask.what).map(drop)
    })?;
    match done.outcome {
        Outcome::Refused => Err(done.why),
        _ => Ok(Answer {
            line: ask.what,
            json: None,
        }),
    }
}

/// The "Since" choices: what the button says, and what git is asked.
const SINCE: [(&str, &str); 3] = [
    ("Today", "midnight"),
    ("This week", "1 week ago"),
    ("This month", "1 month ago"),
];

/// Something read from git: None until it is there.
type Read<T> = Option<Result<T, String>>;

/// How the panel was left.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Left {
    tab: String,
    since: String,
}

impl Default for Left {
    fn default() -> Self {
        Left {
            tab: "note".into(),
            since: SINCE[1].1.into(),
        }
    }
}

struct HistoryPanel {
    left: Left,
    /// The note the versions are of.
    note: Option<String>,
    versions: Read<Vec<Version>>,
    picked: Option<Picked>,
    deleted: Read<Vec<Deleted>>,
    since: Read<Vec<Changed>>,
    /// The notes there are: a changed one that isn't there can't be opened.
    here: BTreeSet<String>,
    /// How the last restore went.
    said: String,
    /// What is being read, by the key of its job, and what to read again once that is done.
    reading: BTreeSet<String>,
    again: BTreeSet<String>,
    /// What to say once the note being put back is.
    putting: Option<String>,
}

/// The version picked, and what differs from now once that is known.
struct Picked {
    version: Version,
    differs: Option<Comparison>,
}

impl HistoryPanel {
    fn new(cx: &Cx, saved: Saved) -> Self {
        HistoryPanel {
            left: serde_json::from_str(&saved.own).unwrap_or_default(),
            note: cx.note.map(|n| n.rel.clone()),
            versions: None,
            picked: None,
            deleted: None,
            since: None,
            here: BTreeSet::new(),
            said: String::new(),
            reading: BTreeSet::new(),
            again: BTreeSet::new(),
            putting: None,
        }
    }

    /// Read something from git. Each has a key of its own, `<job>` or `<job>:<of what>`, so one for
    /// the note before never holds up the next; asked for again meanwhile, it is read once more after.
    fn read(&mut self, key: String, cx: &mut Cx) {
        if self.reading.contains(&key) {
            self.again.insert(key);
            return;
        }
        match key.split_once(':').unwrap_or((&key, "")) {
            ("versions", note) => cx.start_quietly(&key, "versions", &Of { note: note.into() }),
            ("since", when) => cx.start_quietly(&key, "since", &Since { when: when.into() }),
            ("deleted", _) => cx.start_quietly(&key, "deleted", &()),
            ("compare", _) => {
                let (Some(note), Some(p)) = (&self.note, &self.picked) else {
                    return;
                };
                let was = at(&p.version);
                let note = note.clone();
                cx.start_quietly(&key, "compare", &Compare { note, was });
            }
            _ => return,
        }
        self.reading.insert(key);
    }

    fn read_versions(&mut self, cx: &mut Cx) {
        if let Some(note) = &self.note {
            self.read(format!("versions:{note}"), cx);
        }
    }

    /// Read what the tab shows, if it isn't there yet.
    fn read_tab(&mut self, cx: &mut Cx) {
        let there = |r: Option<bool>| r == Some(true);
        match self.left.tab.as_str() {
            "deleted" if !there(self.deleted.as_ref().map(Result::is_ok)) => self.read("deleted".into(), cx),
            "since" if !there(self.since.as_ref().map(Result::is_ok)) => {
                self.read(format!("since:{}", self.left.since), cx)
            }
            "note" if !there(self.versions.as_ref().map(Result::is_ok)) => self.read_versions(cx),
            _ => {}
        }
    }

    fn note_opened(&mut self, cx: &mut Cx) {
        let note = cx.note.map(|n| n.rel.clone());
        if self.note != note {
            self.note = note;
            self.versions = None;
            self.picked = None;
        }
        if !matches!(self.versions, Some(Ok(_))) {
            self.read_versions(cx);
        }
    }

    /// Saves and pulls change what "now" is, and may add versions. What is on show stands until the
    /// new is there; the rest is read when it is next looked at.
    fn vault_changed(&mut self, cx: &mut Cx) {
        self.versions = self.versions.take().filter(Result::is_ok);
        self.note_opened(cx);
        if self.versions.is_some() {
            self.read_versions(cx);
        }
        if let Some(p) = &self.picked {
            self.read(format!("compare:{}", p.version.sha), cx);
        }
        self.here = cx.vault.notes.iter().map(|n| n.rel.clone()).collect();
        match self.left.tab.as_str() {
            "deleted" => self.read("deleted".into(), cx),
            _ => self.deleted = None,
        }
        match self.left.tab.as_str() {
            "since" => self.read(format!("since:{}", self.left.since), cx),
            _ => self.since = None,
        }
    }

    fn done(&mut self, key: &str, result: Result<Answer, String>, cx: &mut Cx) {
        if key == "put-back" {
            let what = self.putting.take().unwrap_or_default();
            self.said = match result {
                Ok(_) => {
                    self.picked = None;
                    what
                }
                Err(why) => format!("Not put back: {why}"),
            };
            return;
        }
        self.reading.remove(key);
        if self.again.remove(key) {
            self.read(key.into(), cx);
            return;
        }
        let json = result.map(|a| a.json.unwrap_or_default());
        match key.split_once(':').unwrap_or((key, "")) {
            ("versions", note) if self.note.as_deref() == Some(note) => {
                let list: Result<Vec<Version>, _> = read_as(json);
                // Its number changes as versions are added.
                self.picked = self.picked.take().and_then(|p| {
                    let version = list.as_ref().ok()?.iter().find(|v| v.sha == p.version.sha)?;
                    let version = version.clone();
                    Some(Picked { version, ..p })
                });
                self.versions = Some(list);
            }
            ("deleted", _) => self.deleted = Some(read_as(json)),
            ("since", when) if self.left.since == when => {
                self.here = cx.vault.notes.iter().map(|n| n.rel.clone()).collect();
                self.since = Some(read_as(json));
            }
            ("compare", sha) if self.picked.as_ref().is_some_and(|p| p.version.sha == sha) => {
                match (read_as(json), &mut self.picked) {
                    (Ok(differs), Some(p)) => p.differs = Some(differs),
                    (Err(why), _) => {
                        self.said = why;
                        self.picked = None;
                    }
                    _ => {}
                }
            }
            _ => cx.same(),
        }
    }

    fn put_back(&mut self, ask: PutBack, then: String, cx: &mut Cx) {
        self.said.clear();
        self.putting = Some(then);
        cx.start("put-back", "put-back", &ask);
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match key.split_once(':').unwrap_or((key, "")) {
            ("version", sha) => {
                self.said.clear();
                let list = self.versions.iter().flatten().flatten();
                let version = list.into_iter().find(|v| v.sha == sha).cloned();
                // A second click folds it.
                let open = self.picked.take().is_some_and(|p| p.version.sha == sha);
                if let Some(version) = version.filter(|_| !open) {
                    let differs = None;
                    self.picked = Some(Picked { version, differs });
                    self.read(format!("compare:{sha}"), cx);
                }
            }
            ("restore", _) => {
                let (Some(p), Some(note)) = (&self.picked, &self.note) else {
                    return;
                };
                let (v, name) = (&p.version, name_of(note));
                let what = format!("in version {} ({})", v.n, v.date);
                let then = format!("{name} is back as it was {what}. Undo takes it back.");
                let ask = PutBack {
                    file: file_of(cx.vault, note),
                    was: at(v),
                    label: format!("history: restore {name} to version {}", v.n),
                    what,
                };
                self.put_back(ask, then, cx);
            }
            ("back", path) => {
                let list = self.deleted.iter().flatten().flatten();
                let Some(d) = list.into_iter().find(|d| d.path == path) else {
                    return;
                };
                let ask = PutBack {
                    file: d.path.clone(),
                    was: history::before_it_went(d),
                    label: format!("history: bring back {}", d.name),
                    what: format!("before {}", d.date),
                };
                self.put_back(ask, format!("{} is back. Undo takes it back.", d.name), cx);
            }
            ("open", note) => cx.open(note),
            _ => cx.same(),
        }
    }

    fn note_tab(&self) -> Node {
        if self.note.is_none() {
            return nothing("Open a note to see its saved versions.");
        }
        let list = match shown(&self.versions) {
            Ok([]) => return nothing("No saved versions yet: this note hasn't been committed."),
            Ok(list) => list,
            Err(why) => return why,
        };
        let versions = list.iter().flat_map(|v| {
            let picked = self.picked.as_ref().filter(|p| p.version.sha == v.sha);
            let about = [v.n.to_string(), v.date.clone(), v.author.clone()];
            let about = about.map(|t| text(t).style("small").muted()).into_iter();
            let short = text(&v.short).style("small").muted();
            let version = card([row(about.chain([space().grow(), short])), text(&v.subject)])
                .pad(8.)
                .gap(2.)
                .key(format!("version:{}", v.sha))
                .prop("clicks", true)
                .when(picked.is_some(), |c| c.prop("border", "accent"));
            [Some(version), picked.map(|p| self.comparison(p))]
        });
        scroll("versions", versions.flatten()).grow().pad(8.).gap(4.)
    }

    /// What the version picked differs by from now, with the button that puts it back.
    fn comparison(&self, p: &Picked) -> Node {
        let small = |t: &str| text(t).style("small").muted();
        let c = match &p.differs {
            None => return column([small("Comparing…")]).pad(8.),
            Some(c) if c.is_empty() => return column([small("The same as the note now.")]).pad(8.),
            Some(c) => c,
        };
        let value = |v: &Option<String>, colour: &str| {
            text(v.as_deref().unwrap_or("(none)"))
                .style("small")
                .colour(colour)
        };
        let fields = c.fields.iter().map(|f| {
            let name = text(format!("{}:", f.field)).style("small");
            let (was, is) = (value(&f.before, "danger"), value(&f.after, "success"));
            row([name, was, text("->").style("small"), is]).prop("wrap", true)
        });
        let lines = c.body.lines().map(|l| match l.as_bytes().first() {
            Some(b'+') => text(l).colour("success"),
            Some(b'-') => text(l).colour("danger"),
            // A hunk's line numbers mean nothing here: show a gap instead.
            Some(b'@') => text("…").muted(),
            _ => text(l),
        });
        // Notes are prose, which a fixed width only makes longer.
        let lines = column(lines.map(|l| l.style("small"))).gap(2.);
        let back = button("restore", format!("Put back version {}", p.version.n))
            .small()
            .disabled(self.putting.is_some())
            .tip("Make the note as it was then. Undo takes it back; nothing is committed.");
        let head = small(&format!("VERSION {} -> NOW", p.version.n));
        let all = column([head].into_iter().chain(fields).chain([lines, row([back])]));
        // A line down the side ties it to its version.
        let side = Node::new("divider").prop("axis", "y");
        row([side, all.gap(4.).grow()])
            .prop("align", "stretch")
            .pad(8.)
            .gap(8.)
    }

    fn deleted_tab(&self) -> Node {
        match shown(&self.deleted) {
            Ok([]) => nothing("No deleted notes."),
            Ok(all) => list("deleted-notes", all.len(), 52.).grow(),
            Err(why) => why,
        }
    }

    fn since_tab(&self) -> Node {
        let picks = SINCE.map(|(label, when)| option(when, label));
        let list = match shown(&self.since) {
            Ok([]) => nothing("No notes changed."),
            Ok(all) => list("changed-notes", all.len(), 26.).grow(),
            Err(why) => why,
        };
        column([choice("when", &self.left.since, picks).small().pad(8.), list]).grow()
    }
}

fn at(v: &Version) -> At {
    At {
        commit: v.sha.clone(),
        file: v.path.clone(),
    }
}

/// The note's name, from its path or its file's.
fn name_of(path: &str) -> &str {
    let last = path.rsplit('/').next().unwrap_or(path);
    last.trim_end_matches(".md")
}

fn read_as<T: DeserializeOwned>(json: Result<String, String>) -> Result<T, String> {
    given(&json?)
}

/// What was read, or what to show instead.
fn shown<T>(read: &Read<Vec<T>>) -> Result<&[T], Node> {
    match read {
        None => Err(nothing("Reading the history…")),
        Some(Err(why)) => Err(nothing(format!("No history: {why}"))),
        Some(Ok(all)) => Ok(all),
    }
}

impl Panel for HistoryPanel {
    fn view(&mut self, _: &Cx) -> Node {
        // How the last restore went, under the tabs.
        let said = || text(&self.said).style("small").muted().pad(8.);
        let said = || (!self.said.is_empty()).then(said);
        let on = |id: &str, body: &dyn Fn() -> Node| match self.left.tab == id {
            true => said().into_iter().chain([body()]).collect(),
            false => Vec::new(),
        };
        let all = tabs(
            "tab",
            &self.left.tab,
            [
                tab("note", "This note", on("note", &|| self.note_tab())),
                tab("deleted", "Deleted", on("deleted", &|| self.deleted_tab())),
                tab("since", "Since", on("since", &|| self.since_tab())),
            ],
        );
        column([all.grow()]).grow()
    }

    fn rows(&mut self, list: &str, range: std::ops::Range<usize>, cx: &Cx) -> Vec<Node> {
        let few = |n: usize| range.start.min(n)..range.end.min(n);
        match (list, &self.deleted, &self.since) {
            ("deleted-notes", Some(Ok(all)), _) => {
                let gone = |d: &Deleted| {
                    let about = format!("{}  {}", d.date, d.subject);
                    let words = [
                        text(&d.name).prop("lines", 1),
                        text(about).style("small").muted().prop("lines", 1),
                    ];
                    let back = button(format!("back:{}", d.path), "Bring back")
                        .small()
                        .style("ghost")
                        .disabled(self.putting.is_some())
                        .tip("Write the note again as it was before it was deleted. Undo takes it back.");
                    let row = row([column(words).gap(0.).grow(), back]).grow();
                    item(format!("deleted:{}", d.path), [row]).prop("pad-x", 8)
                };
                all[few(all.len())].iter().map(gone).collect()
            }
            ("changed-notes", _, Some(Ok(all))) => {
                let changed = |c: &Changed| {
                    let colour = match c.change.as_str() {
                        "new" => "success",
                        "deleted" => "danger",
                        _ => "muted",
                    };
                    let word = text(&c.change).style("small").colour(colour).width(56.);
                    let words = row([word, text(name_of(&c.path)).prop("lines", 1).grow()]).grow();
                    let note = note_of(cx.vault, &c.path).filter(|n| self.here.contains(n));
                    match note {
                        Some(note) => item(format!("open:{note}"), [words]).prop("clicks", true),
                        None => item(format!("gone:{}", c.path), [words]),
                    }
                    .prop("pad-x", 8)
                };
                all[few(all.len())].iter().map(changed).collect()
            }
            _ => Vec::new(),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => {
                self.note_opened(cx);
                self.read_tab(cx);
            }
            Event::NoteOpened => {
                self.said.clear();
                self.note_opened(cx);
            }
            Event::VaultChanged => self.vault_changed(cx),
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed {
                key,
                value: Value::Text(to),
                ..
            } => {
                match key.as_str() {
                    "tab" => self.left.tab = to,
                    "when" => {
                        self.left.since = to;
                        self.since = None;
                    }
                    _ => return cx.same(),
                }
                self.read_tab(cx);
            }
            Event::Done { key, result } => self.done(&key, result, cx),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            own: serde_json::to_string(&self.left).unwrap_or_default(),
            ..Saved::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use lorewright_core::Vault;
    use lorewright_panel::{Driver, Request};

    use super::*;

    /// Two notes, in a folder of their own for as long as the test runs.
    fn vault(edda: &str) -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs/People")).unwrap();
        std::fs::write(dir.path().join("docs/People/Edda.md"), edda).unwrap();
        std::fs::write(dir.path().join("docs/Kell.md"), "A river.\n").unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        (dir, vault)
    }

    fn version(n: usize, sha: &str) -> Version {
        Version {
            n,
            sha: sha.into(),
            short: sha.into(),
            date: "2026-12-01".into(),
            author: "Aud".into(),
            subject: format!("Change {n}"),
            path: "docs/People/Edda.md".into(),
        }
    }

    fn give(d: &mut Driver, key: &str, value: &impl Serialize) {
        let (key, result) = (key.into(), answer(Ok(value)));
        d.send(Event::Done { key, result });
    }

    fn started(d: &mut Driver) -> Vec<(String, String)> {
        let asked = d.asked().into_iter();
        asked
            .filter_map(|r| match r {
                Request::Start { key, json, .. } => Some((key, json)),
                _ => None,
            })
            .collect()
    }

    fn keys(d: &mut Driver) -> Vec<String> {
        started(d).into_iter().map(|(key, _)| key).collect()
    }

    const EDDA: &str = "versions:People/Edda.md";

    #[test]
    fn puts_a_version_back() {
        let (_dir, v) = vault("---\nage: 40\n---\nA smith.\n");
        let mut d = Driver::open(spec().make, v, None);
        assert!(d.shows("Open a note to see its saved versions."));
        d.open_note("Edda");
        assert!(d.shows("Reading the history…"));
        assert_eq!(keys(&mut d), [EDDA]);
        give(&mut d, EDDA, &[version(1, "bbb"), version(2, "aaa")]);
        d.click("version:aaa");
        let (key, json) = started(&mut d).remove(0);
        assert_eq!(key, "compare:aaa");
        assert!(json.contains(r#""commit":"aaa""#) && json.contains("People/Edda.md"));
        let differs = history::compare(
            "---\nage: 39\n---\nA smith.\nOnce.\n",
            "---\nage: 40\n---\nA smith.\n",
        );
        give(&mut d, "compare:aaa", &differs);
        assert!(d.shows("VERSION 2 -> NOW") && d.shows("39") && d.shows("-Once."));

        // A version more, meanwhile: the one picked is still the same one.
        give(
            &mut d,
            EDDA,
            &[version(1, "ccc"), version(2, "bbb"), version(3, "aaa")],
        );
        assert!(d.shows("Put back version 3"));
        d.click("restore");
        let (key, json) = started(&mut d).remove(0);
        let ask: PutBack = given(&json).unwrap();
        assert_eq!(
            (key.as_str(), ask.file.as_str()),
            ("put-back", "docs/People/Edda.md")
        );
        assert_eq!(ask.label, "history: restore Edda to version 3");
        assert!(d.node("restore").props.flag("disabled"));
        d.done("put-back", Err("the checker found an error"));
        assert!(d.shows("Not put back: the checker found an error"));
        d.click("restore");
        d.done("put-back", Ok(""));
        assert!(d.shows("Edda is back as it was in version 3 (2026-12-01). Undo takes it back."));
        assert!(d.find("restore").is_none());
    }

    /// Reads that are late, and a note that changes while it is read.
    #[test]
    fn shows_the_open_note_as_it_is_now() {
        let (_dir, v) = vault("A smith.\n");
        let mut d = Driver::open(spec().make, v, None);
        d.open_note("Edda");
        d.open_note("Kell");
        assert_eq!(keys(&mut d), [EDDA, "versions:Kell.md"]);
        give(&mut d, EDDA, &[version(1, "aaa")]);
        assert!(d.shows("Reading the history…"), "that was the note before");
        give(&mut d, "versions:Kell.md", &Vec::<Version>::new());
        assert!(d.shows("No saved versions yet"));

        d.open_note("Edda");
        let (_dir, later) = vault("A smith no more.\n");
        d.change_vault(later);
        assert_eq!(keys(&mut d), [EDDA], "one at a time");
        give(&mut d, EDDA, &[version(1, "aaa")]);
        assert_eq!(keys(&mut d), [EDDA], "and once more after");
        d.done(EDDA, Err("This vault isn't a git repository."));
        assert!(d.shows("No history: This vault isn't a git repository."));
        // It may have become one.
        d.open_note("Edda");
        assert_eq!(keys(&mut d), [EDDA]);
    }

    #[test]
    fn brings_back_a_deleted_note() {
        let (_dir, v) = vault("");
        let mut d = Driver::open(spec().make, v, None);
        d.set("tab", "deleted");
        assert_eq!(keys(&mut d), ["deleted"]);
        let gone = Deleted {
            name: "Old Mill".into(),
            path: "docs/Old Mill.md".into(),
            sha: "abc".into(),
            date: "2026-12-02".into(),
            subject: "Tidy".into(),
        };
        give(&mut d, "deleted", &[gone]);
        assert!(d.shows("Old Mill") && d.shows("2026-12-02  Tidy"));
        d.click("back:docs/Old Mill.md");
        let ask: PutBack = given(&started(&mut d).remove(0).1).unwrap();
        assert_eq!(
            (ask.was.commit.as_str(), ask.what.as_str()),
            ("abc^", "before 2026-12-02")
        );
        d.done("put-back", Ok(""));
        assert!(d.shows("Old Mill is back. Undo takes it back."));
        let (_dir, now) = vault("");
        d.change_vault(now);
        give(&mut d, "deleted", &Vec::<Deleted>::new());
        assert!(d.shows("No deleted notes."));
    }

    #[test]
    fn lists_what_changed_lately() {
        let (_dir, v) = vault("");
        let saved = Saved {
            own: r#"{"tab":"since","since":"midnight"}"#.into(),
            ..Saved::default()
        };
        let mut d = Driver::reopen(spec().make, saved, v, None);
        assert_eq!(keys(&mut d), ["since:midnight"]);
        d.set("when", "1 week ago");
        assert_eq!(keys(&mut d), ["since:1 week ago"]);
        let changed = |change: &str, path: &str| Changed {
            change: change.into(),
            path: path.into(),
            from: None,
        };
        let all = [changed("new", "docs/Kell.md"), changed("deleted", "docs/Old.md")];
        give(&mut d, "since:midnight", &Vec::<Changed>::new());
        assert!(d.shows("Reading the history…"));
        give(&mut d, "since:1 week ago", &all);
        assert!(d.shows("Kell") && d.shows("Old"));
        d.click("open:Kell.md");
        assert!(matches!(&d.asked()[..], [Request::OpenNote { note, .. }] if note == "Kell.md"));
        assert!(d.node("gone:docs/Old.md").props.get("clicks").is_none());
        assert!(d.panel().save().own.contains("1 week ago"));
    }
}
