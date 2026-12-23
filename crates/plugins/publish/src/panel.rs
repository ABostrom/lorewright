//! The Publish panel, as plain data (docs/Panels.md): what has changed in the vault, which of it to
//! send and with what message, and what waits to come in.
//!
//! How things stand comes from Lorewright's sync engine as the shared value `lorewright.sync/state`;
//! what the user asks for goes back to it as a job.

use std::collections::BTreeSet;

use lorewright_panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Slot, Status as Button, Value, button, column, heading,
    input, row, scroll, text,
};
use lorewright_plugin::{Job, JobCx};
use lorewright_sync_api::{
    self as api, All, Change, Clashing, Configure, Connect, Done, Look, Publish, Round, STATE, State, Status,
};

use crate::{answer, given, tell};

/// What the sync engine says of a vault without git.
const NO_GIT: &str = "This vault isn't a git repository.";

pub fn spec() -> PanelSpec {
    PanelSpec::new("sync", "Publish", Dock::Centre, &|cx, _: Saved| {
        Box::new(PublishPanel::new(cx))
    })
    .tip("Publish your changes to GitHub, or pull changes")
    .icon("github")
    .slots(vec![
        Slot::new("Everything", Dock::Right)
            .stack(1)
            .order(3)
            .height(300.),
    ])
    .was(&["SyncView"])
}

pub fn jobs() -> Vec<Job> {
    let job = |name, about, run| Job::new(name, about, run);
    vec![
        job("pull", "Pulling", &|cx, _| {
            tell(api::PULL.ask(&cx.seat(), &All {}))
        }),
        job("publish", "Publishing", &|cx, json| {
            tell(api::PUBLISH.ask(&cx.seat(), &given(json)?))
        }),
        job("connect", "Connecting to GitHub", &|cx, json| {
            tell(api::CONNECT.ask(&cx.seat(), &given(json)?))
        }),
        job("sync", "Syncing with GitHub", &|cx, _| {
            let round = Round {
                auto: true,
                ..Round::default()
            };
            let done = api::ROUND
                .ask(&cx.seat(), &round)
                .map(|report| Done { line: report.moved() });
            tell(done)
        }),
        job("look", "Checking for changes", &|cx, _| {
            answer(api::LOOK.ask(&cx.seat(), &Look { fetch: true }))
        }),
        job("automatic", "Changing how it syncs", &automatic),
    ]
}

/// Sync by itself from now on, or no longer.
fn automatic(cx: &JobCx, json: &str) -> Result<lorewright_panel::Answer, String> {
    let on: bool = given(json)?;
    let changes = Configure {
        auto: Some(on),
        ..Configure::default()
    };
    api::CONFIGURE.ask(&cx.seat(), &changes).map_err(crate::why)?;
    answer(Ok(on))
}

struct PublishPanel {
    /// None until Lorewright has looked.
    state: Option<State>,
    /// Files ticked to publish.
    picked: BTreeSet<String>,
    /// Files shown before, so that the user's own ticks last.
    seen: BTreeSet<String>,
    message: String,
    address: String,
    /// What was asked for and isn't done, before the state says so too.
    asked: Option<&'static str>,
    looking: bool,
    /// How the last thing went.
    said: String,
}

impl PublishPanel {
    fn new(cx: &Cx) -> Self {
        let mut p = PublishPanel {
            state: None,
            picked: BTreeSet::new(),
            seen: BTreeSet::new(),
            message: String::new(),
            address: String::new(),
            asked: None,
            looking: false,
            said: String::new(),
        };
        p.hear(cx.shared(STATE));
        p
    }

    fn hear(&mut self, state: Option<State>) {
        self.state = state;
        let Some(status) = self.state.as_ref().and_then(|s| s.status.as_ref()) else {
            return;
        };
        for c in &status.changes {
            if self.seen.insert(c.file.clone()) && c.fresh {
                self.picked.insert(c.file.clone());
            }
        }
        let now: BTreeSet<&String> = status.changes.iter().map(|c| &c.file).collect();
        self.picked.retain(|f| now.contains(f));
        self.seen.retain(|f| now.contains(f));
    }

    fn status(&self) -> Option<&Status> {
        self.state.as_ref()?.status.as_ref()
    }

    /// What is going on, whoever started it.
    fn busy(&self) -> Option<&str> {
        self.asked.or(self.state.as_ref()?.busy.as_deref())
    }

    /// Ask for work that others wait for; `doing` shows at once.
    fn work(&mut self, cx: &mut Cx, job: &str, doing: &'static str, args: &impl serde::Serialize) {
        self.asked = Some(doing);
        self.said.clear();
        cx.start(job, job, args);
    }

    fn tick(&mut self, file: &str) {
        if !self.picked.remove(file) {
            self.picked.insert(file.into());
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match key {
            "clashes" => cx.hand(crate::settle_panel::ROLE, ""),
            "pull" => self.work(cx, "pull", "Pulling…", &()),
            "look" => {
                self.looking = true;
                cx.start_quietly("look", "look", &());
            }
            "automatic" => {
                let on = self.state.as_ref().is_some_and(|s| s.settings.auto);
                cx.start_quietly("automatic", "automatic", &!on);
            }
            "sync" => self.work(cx, "sync", "Syncing…", &()),
            "connect" => {
                let url = self.address.trim().to_string();
                if !url.is_empty() {
                    self.work(cx, "connect", "Connecting…", &Connect { url });
                }
            }
            "publish" => {
                let ask = Publish {
                    files: self.picked.iter().cloned().collect(),
                    message: self.message.trim().into(),
                };
                self.work(cx, "publish", "Publishing…", &ask);
            }
            "tick-all" => {
                let all = self.status().into_iter().flat_map(|s| &s.changes);
                self.picked = all.map(|c| c.file.clone()).collect();
            }
            "tick-none" => self.picked.clear(),
            _ => {
                if let Some(file) = key.strip_prefix("file:") {
                    self.tick(file);
                }
            }
        }
    }

    fn done(&mut self, key: &str, result: Result<lorewright_panel::Answer, String>, cx: &mut Cx) {
        match (key, result) {
            ("look", result) => {
                self.looking = false;
                // What git said comes with the state; this is for when nobody could ask it.
                if let (Err(why), None) = (result, &self.state) {
                    self.said = why;
                }
            }
            ("automatic", Ok(on)) => {
                if on.json.as_deref() == Some("true") {
                    self.work(cx, "sync", "Syncing…", &());
                }
            }
            ("automatic", Err(why)) => self.said = why,
            (key, result) => {
                self.asked = None;
                match result {
                    // The line on the last sync says how it went.
                    Ok(_) if key == "sync" => {}
                    Ok(done) => {
                        self.said = done.line;
                        match key {
                            "publish" => self.message.clear(),
                            "connect" => self.address.clear(),
                            _ => {}
                        }
                    }
                    Err(why) => self.said = why,
                }
            }
        }
    }

    /// Where it publishes to, how far apart the two are, and the buttons for that.
    fn remote(&self, s: &Status) -> [Node; 2] {
        let place = match &s.remote {
            Some(r) => format!("Branch {} → {} ({})", s.branch, r.name, r.url),
            None => format!("Branch {}: no remote yet", s.branch),
        };
        let stands = match (s.ahead, s.behind) {
            (0, 0) => "Up to date.".to_string(),
            (a, 0) => format!("{a} commit(s) to publish."),
            (0, b) => format!("{b} change(s) to pull."),
            (a, b) => format!("{a} commit(s) to publish, {b} to pull."),
        };
        let pull = match s.behind {
            0 => "Pull".to_string(),
            b => format!("Pull ({b})"),
        };
        let busy = self.busy().is_some();
        let buttons = [
            text(stands),
            button("pull", pull).disabled(busy || s.remote.is_none()),
            button("look", "Check again")
                .style("ghost")
                .disabled(busy || self.looking),
        ];
        [text(place).muted(), wrapped(buttons)]
    }

    fn syncing(&self, state: &State, s: &Status) -> Vec<Node> {
        let auto = state.settings.auto;
        let last = match &state.last {
            Some(r) => format!("Last sync: {}.", r.line()),
            None if auto => "Syncs when the vault opens and every few minutes.".into(),
            None => "Off: publish and pull by hand below.".into(),
        };
        let off = self.busy().is_some() || s.remote.is_none();
        let automatic = match auto {
            true => button("automatic", "Syncing automatically").style("primary"),
            false => button("automatic", "Sync automatically"),
        };
        let mut out = vec![wrapped([
            automatic.disabled(off),
            button("sync", "Sync now").style("ghost").disabled(off),
            text(last).style("small").muted(),
        ])];
        if auto {
            out.push(
                text(
                    "Sync commits only what Lorewright writes: saves, renames, moves, undo. Edits made in \
                     other programs wait for Publish. It never force-pushes, and it holds a push while the \
                     checker finds errors.",
                )
                .style("small")
                .muted(),
            );
        }
        out
    }

    fn address(&self) -> Node {
        let hint = "Publish to GitHub: paste the repository's address (it becomes this vault's \"github\" \
                    remote).";
        column([
            text(hint).style("small").muted(),
            row([
                boxed("address", &self.address, "https://github.com/you/your-vault.git"),
                button("connect", "Use it")
                    .prop("enter", true)
                    .disabled(self.busy().is_some()),
            ]),
        ])
    }

    fn publish(&self, s: &Status) -> [Node; 2] {
        let (all, n) = (s.changes.len(), self.picked.len());
        let label = match (n, s.ahead) {
            (0, 0) => "Publish".to_string(),
            (0, a) => format!("Publish {a} commit(s)"),
            (n, _) => format!("Publish {n} file(s)"),
        };
        let nothing = n == 0 && s.ahead == 0;
        [
            wrapped([
                text(format!("{all} file(s) changed, {n} ticked to publish")),
                button("tick-all", "Select all").small().style("ghost"),
                button("tick-none", "Clear all").small().style("ghost"),
            ]),
            row([
                boxed("message", &self.message, "Commit message (optional)"),
                button("publish", label)
                    .style("primary")
                    .disabled(self.busy().is_some() || s.remote.is_none() || nothing),
            ]),
        ]
    }

    /// What is going on, or how the last thing went.
    fn news(&self, state: &State) -> Option<Node> {
        let said = [self.busy().unwrap_or_default(), &self.said, &state.trouble];
        let line = said.into_iter().find(|l| !l.is_empty())?;
        Some(text(line).colour("accent").prop("select", true))
    }

    fn file(&self, c: &Change) -> Node {
        let colour = match c.change.as_str() {
            "deleted" => "danger",
            _ => "muted",
        };
        let tick = Node::new("checkbox")
            .key(format!("tick:{}", c.file))
            .prop("on", self.picked.contains(&c.file))
            .tip("Publish this file");
        let name = row([
            text(&c.change).style("small").colour(colour).width(64.),
            text(&c.file).grow(),
        ]);
        row([
            tick,
            name.key(format!("file:{}", c.file)).prop("clicks", true).grow(),
        ])
    }
}

/// What waits for the user to choose, and the way there.
fn clashes(c: &Clashing) -> Node {
    let title = format!("{} file(s) changed both here and elsewhere", c.files.len());
    let line = "Sync is paused until the conflicts are resolved.";
    let go = button("clashes", "Resolve conflicts").small().style("primary");
    Node::new("callout")
        .prop("level", "warning")
        .prop("title", title)
        .children([text(line), text(c.files.join(", ")).small().muted(), row([go])])
}

/// Side by side while there is room.
fn wrapped(children: impl IntoIterator<Item = Node>) -> Node {
    row(children).prop("wrap", true).gap(8.)
}

/// A box beside the button that uses it. The button needs what is typed even while the cursor is
/// still in the box, so every change is sent.
fn boxed(key: &str, value: &str, hint: &str) -> Node {
    input(key, value)
        .prop("live", true)
        .prop("placeholder", hint)
        .grow()
        .prop("max-width", 420)
}

impl Panel for PublishPanel {
    fn view(&mut self, _: &Cx) -> Node {
        let mut page = vec![heading(1, "Publish")];
        match &self.state {
            Some(state) if !state.error.is_empty() => {
                page.push(text(&state.error).colour("danger").prop("select", true));
                if state.error == NO_GIT {
                    let hint = text(
                        "Publish and sync use git. To start, run git init in the vault's folder, or add the folder \
                         in a program such as GitHub Desktop, then open this panel again.",
                    );
                    page.push(hint.style("small").muted());
                }
            }
            Some(state) if let Some(s) = &state.status => {
                page.extend(state.clashing.as_ref().map(clashes));
                page.extend(self.remote(s));
                page.extend(self.syncing(state, s));
                let on_github = (s.remote.as_ref()).is_some_and(|r| r.service.as_deref() == Some("GitHub"));
                if !on_github {
                    page.push(self.address());
                }
                page.extend(self.publish(s));
                page.extend(self.news(state));
                let hint = "Files changed since opening the vault, or by Lorewright from anywhere (its \
                            command line too), start ticked. Unticked files stay as they are, uncommitted.";
                page.push(text(hint).style("small").muted());
                page.push(column(s.changes.iter().map(|c| self.file(c))).gap(2.));
            }
            _ => page.push(text("Checking…").muted()),
        }
        scroll("page", page).pad(16.).gap(12.)
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Shared { topic, json, .. } if topic == STATE => {
                self.hear(json.and_then(|j| serde_json::from_str(&j).ok()));
            }
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed {
                key,
                value: Value::Text(typed),
                ..
            } => match key.as_str() {
                "message" => self.message = typed,
                "address" => self.address = typed,
                _ => cx.same(),
            },
            Event::Changed { key, .. } => {
                if let Some(file) = key.strip_prefix("tick:") {
                    self.tick(file);
                }
            }
            Event::Done { key, result, .. } => self.done(&key, result, cx),
            _ => cx.same(),
        }
    }

    fn status(&self) -> Option<Button> {
        let state = self.state.as_ref()?;
        let s = state.status.as_ref()?;
        let mut label = match s.changes.len() + s.ahead {
            0 => "Publish".to_string(),
            _ => format!("Publish ({})", s.changes.len().max(s.ahead)),
        };
        if s.behind > 0 {
            label += &format!(" · {} to pull", s.behind);
        }
        if state.settings.auto && state.last.as_ref().is_some_and(|r| r.offline) {
            label += " · offline";
        }
        Some(
            Button::new(label)
                .icon("github")
                .tip(spec().tip)
                .loud(s.behind > 0),
        )
    }
}

#[cfg(test)]
mod tests {
    use lorewright_core::Vault;
    use lorewright_panel::{Driver, Request};
    use lorewright_sync_api::{Remote, Report, Settings};

    use super::*;

    fn change(file: &str, change: &str, fresh: bool) -> Change {
        let (file, change) = (file.into(), change.into());
        Change { file, change, fresh }
    }

    fn state() -> State {
        let remote = Remote {
            name: "origin".into(),
            url: "https://github.com/a/b.git".into(),
            service: Some("GitHub".into()),
        };
        let status = Status {
            branch: "main".into(),
            remote: Some(remote),
            changes: vec![
                change("docs/New.md", "new", true),
                change("docs/Old.md", "deleted", false),
            ],
            ..Status::default()
        };
        State {
            status: Some(status),
            ..State::default()
        }
    }

    fn share(d: &mut Driver, state: &State) {
        d.share(STATE, Some(serde_json::to_string(state).unwrap()));
    }

    fn open(state: &State) -> Driver {
        let make = spec().make;
        let mut d = Driver::open(make, Vault::empty(), None).of("publish");
        assert!(d.shows("Checking…"));
        share(&mut d, state);
        d
    }

    /// The jobs started since last asked, with what they were given.
    fn started(d: &mut Driver) -> Vec<(String, String)> {
        let asked = d.asked().into_iter();
        asked
            .filter_map(|r| match r {
                Request::Start { job, json, .. } => Some((job, json)),
                _ => None,
            })
            .collect()
    }

    fn off(d: &Driver, key: &str) -> bool {
        d.node(key).props.flag("disabled")
    }

    #[test]
    fn publishes_the_files_ticked() {
        let mut d = open(&state());
        assert!(d.shows("Branch main → origin (https://github.com/a/b.git)"));
        assert!(d.shows("Up to date."));
        assert!(d.shows("2 file(s) changed, 1 ticked to publish"));
        assert!(d.find("address").is_none(), "it is on GitHub already");
        d.click("file:docs/Old.md");
        d.set("tick:docs/New.md", false);
        assert!(d.shows("Publish 1 file(s)"));
        // What the user ticked stays, though the file is one they'd most likely send.
        share(&mut d, &state());
        assert!(!d.node("tick:docs/New.md").props.flag("on"));
        d.typing("message", "  The old one goes ");
        d.click("publish");
        let ask = Publish {
            files: vec!["docs/Old.md".into()],
            message: "The old one goes".into(),
        };
        assert_eq!(
            started(&mut d),
            [("publish".to_string(), serde_json::to_string(&ask).unwrap())]
        );
        assert!(d.shows("Publishing…") && off(&d, "publish") && off(&d, "pull") && off(&d, "sync"));

        d.done("publish", Err("no network"));
        assert!(d.shows("no network") && !off(&d, "publish"));
        assert_eq!(d.node("message").props.text("value"), Some("  The old one goes "));
        d.click("publish");
        d.done("publish", Ok("Published to origin."));
        assert!(d.shows("Published to origin.") && !d.shows("no network"));
        assert_eq!(d.node("message").props.text("value"), Some(""));
    }

    #[test]
    fn ticks_follow_the_files() {
        let mut d = open(&state());
        d.click("tick-all");
        assert!(d.shows("2 ticked"));
        // One was published from elsewhere; another came.
        let mut s = state();
        let changes = &mut s.status.as_mut().unwrap().changes;
        changes.remove(1);
        changes.push(change("maps/world.json", "changed", true));
        share(&mut d, &s);
        assert!(d.shows("2 file(s) changed, 2 ticked"));
        d.click("tick-none");
        assert!(d.shows("0 ticked") && off(&d, "publish"));
        s.status.as_mut().unwrap().ahead = 3;
        share(&mut d, &s);
        assert!(d.shows("Publish 3 commit(s)") && !off(&d, "publish"));
        assert!(d.shows("3 commit(s) to publish."));
    }

    #[test]
    fn pulls_and_checks_again() {
        let mut s = state();
        s.status.as_mut().unwrap().behind = 2;
        let mut d = open(&s);
        assert!(d.shows("2 change(s) to pull.") && d.shows("Pull (2)"));
        let button = d.panel().status().unwrap();
        assert_eq!(
            (button.text.as_str(), button.loud),
            ("Publish (2) · 2 to pull", true)
        );
        d.click("look");
        d.click("pull");
        let jobs: Vec<String> = started(&mut d).into_iter().map(|(job, _)| job).collect();
        assert_eq!(jobs, ["look", "pull"]);
        assert!(d.shows("Pulling…"));
        d.done("look", Ok(""));
        assert!(off(&d, "pull"), "the look is done, the pull isn't");
        d.done("pull", Ok("Brought in 2 change(s)."));
        assert!(d.shows("Brought in 2 change(s).") && !off(&d, "pull"));
    }

    #[test]
    fn syncs_by_itself_once_told_to() {
        let mut s = state();
        let mut d = open(&s);
        assert!(d.shows("Sync automatically") && d.shows("Off: publish and pull by hand below."));
        d.click("automatic");
        assert_eq!(started(&mut d), [("automatic".to_string(), "true".to_string())]);
        d.send(Event::done("automatic", answer(Ok(true))));
        assert_eq!(started(&mut d)[0].0, "sync");
        s.settings = Settings {
            auto: true,
            ..s.settings
        };
        s.last = Some(Report {
            offline: true,
            ..Report::default()
        });
        share(&mut d, &s);
        d.done("sync", Ok("Nothing to send or bring in"));
        assert!(d.shows("Syncing automatically"));
        assert!(d.shows("Last sync: offline: will try again."));
        assert!(d.shows("It never force-pushes"));
        assert!(d.panel().status().unwrap().text.ends_with("· offline"));

        // A round nobody asked for here.
        s.busy = Some("Syncing…".into());
        share(&mut d, &s);
        assert!(d.shows("Syncing…") && off(&d, "sync") && off(&d, "publish"));
        s.busy = None;
        s.trouble = "the disk is full".into();
        share(&mut d, &s);
        assert!(d.shows("the disk is full") && !off(&d, "sync"));
    }

    #[test]
    fn asks_where_to_publish_to() {
        let mut s = state();
        s.status.as_mut().unwrap().remote = None;
        let mut d = open(&s);
        assert!(d.shows("Branch main: no remote yet"));
        assert!(off(&d, "publish") && off(&d, "pull") && off(&d, "automatic"));
        d.click("connect");
        assert_eq!(started(&mut d), [], "there is nowhere to connect to yet");
        d.enter("address", "https://github.com/a/b.git");
        let (job, json) = started(&mut d).remove(0);
        assert_eq!(
            (job.as_str(), json.as_str()),
            ("connect", r#"{"url":"https://github.com/a/b.git"}"#)
        );
        d.done("connect", Ok("Will publish there."));
        assert!(d.shows("Will publish there."));
    }

    #[test]
    fn leads_to_what_somebody_has_to_choose() {
        let mut s = state();
        s.clashing = Some(Clashing {
            files: vec!["docs/Kell.md".into()],
            between: "a..b".into(),
        });
        let mut d = open(&s);
        assert!(d.shows("1 file(s) changed both here and elsewhere") && d.shows("docs/Kell.md"));
        d.click("clashes");
        assert!(matches!(&d.asked()[..], [Request::Hand { to, .. }] if to == crate::settle_panel::ROLE));
    }

    #[test]
    fn says_why_there_is_nothing_to_publish() {
        let state = State {
            error: NO_GIT.into(),
            ..State::default()
        };
        let d = open(&state);
        assert!(d.shows(NO_GIT) && d.shows("git init"));
        assert!(d.find("publish").is_none() && d.panel().status().is_none());
    }
}
