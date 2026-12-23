//! The Settle clashes panel, as plain data (docs/Panels.md): the files that changed both here and
//! elsewhere, each spot with the two versions beside one another, and a choice for it.
//!
//! Nothing in the vault changes until every choice is made and Settle is pressed. The choices made so
//! far are kept with the panel. Below are the clashes settled lately, to choose again.

use std::collections::BTreeMap;

use lorewright_core::merge::{Pick, Spot, compose, spots};
use lorewright_core::note::split_frontmatter;
use lorewright_panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Status as Button, Value, button, card, choice,
    column, divider, group, heading, markdown, nothing, option, row, scroll, text,
};
use lorewright_parts::{foot, name_of, open_note, sign};
use lorewright_plugin::{Job, JobCx, Outcome};
use lorewright_sync_api::{self as api, All, Choice, Clash, Clashes, Done, STATE, Settle, Side, State};
use serde::{Deserialize, Serialize};

use crate::settle::{self, word};
use crate::{answer, given, tell, why};

pub const ROLE: &str = "publish.settle";
/// With less room than this the list goes over the clash.
const NARROW: f32 = 560.;
/// And with less than this for the clash, one version goes over the other.
const BESIDE: f32 = 420.;

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "Settle clashes", Dock::Centre, &|cx, saved| {
        Box::new(SettlePanel::new(cx, saved))
    })
    .tip("Choose what to keep where a note changed on two computers")
    .icon("git-merge")
}

pub fn jobs() -> Vec<Job> {
    let job = |name, about, run| Job::new(name, about, run);
    vec![
        job("clashes", "Looking for clashes", &|cx, _| {
            answer(api::CLASHES.ask(&cx.seat(), &All {}).map(|mut found| {
                settle::as_now(cx.vault, &mut found);
                found
            }))
        }),
        job("settle", "Settling clashes", &|cx, json| {
            let done = api::SETTLE.ask(&cx.seat(), &given(json)?);
            tell(done.map(|report| Done { line: report.line() }))
        }),
        job("again", "Choosing again", &again),
    ]
}

fn again(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let ask: Choice = given(json)?;
    let known = api::CLASHES.ask(&cx.seat(), &All {}).map_err(why)?.settled;
    let s = (known
        .iter()
        .find(|s| s.clash.file == ask.file && s.clash.id == ask.id))
    .ok_or("That clash isn't remembered any more.")?;
    let label = format!("Choose again for {}", name_of(&ask.file));
    let done = cx.change(&label, |ops| settle::again(ops, s, &ask.picks))?;
    match done.outcome {
        Outcome::Refused => Err(done.why),
        _ => Ok(Answer::new(format!(
            "{} is changed. Undo takes it back.",
            name_of(&ask.file)
        ))),
    }
}

/// The picks made for a file, by the clash they were made for. One not made yet is None.
type Picks = BTreeMap<String, (String, Vec<Option<Pick>>)>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Left {
    picks: Picks,
}

/// What is shown: a clash that waits, or one that was settled.
#[derive(Clone, PartialEq)]
enum At {
    Open(String),
    Settled(String, String),
}

struct SettlePanel {
    state: State,
    /// None until they were looked for.
    found: Option<Clashes>,
    picks: Picks,
    /// Other picks for the settled clash that is shown.
    new: Vec<Option<Pick>>,
    at: Option<At>,
    reading: bool,
    /// Look once more when that is done.
    read_again: bool,
    asked: Option<&'static str>,
    said: String,
    wrong: bool,
}

impl SettlePanel {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let left: Left = serde_json::from_str(&saved.own).unwrap_or_default();
        SettlePanel {
            state: cx.shared(STATE).unwrap_or_default(),
            found: None,
            picks: left.picks,
            new: Vec::new(),
            at: None,
            reading: false,
            read_again: false,
            asked: None,
            said: String::new(),
            wrong: false,
        }
    }

    fn read(&mut self, cx: &mut Cx) {
        if self.reading {
            self.read_again = true;
            return;
        }
        self.reading = true;
        cx.start_quietly("clashes", "clashes", &());
    }

    fn open(&self) -> &[Clash] {
        self.found.as_ref().map_or(&[], |f| &f.files)
    }

    fn found(&mut self, found: Clashes) {
        // A choice holds only for the two versions it was made for.
        self.picks.retain(|file, (id, picks)| {
            let same = |c: &&Clash| c.file == *file && c.id == *id && c.choices() == picks.len();
            found.files.iter().any(|c| same(&c))
        });
        let there = |at: &At| match at {
            At::Open(file) => found.files.iter().any(|c| c.file == *file),
            At::Settled(file, id) => {
                (found.settled.iter()).any(|s| s.clash.file == *file && s.clash.id == *id)
            }
        };
        if !self.at.as_ref().is_some_and(there) {
            self.new.clear();
            self.at = found.files.first().map(|c| At::Open(c.file.clone()));
        }
        self.found = Some(found);
    }

    /// The clash shown, and the picks for it so far.
    fn shown(&self) -> Option<(&Clash, Vec<Option<Pick>>)> {
        match self.at.as_ref()? {
            At::Open(file) => {
                let c = self.open().iter().find(|c| c.file == *file)?;
                Some((c, self.picked(c)))
            }
            At::Settled(file, id) => {
                let known = &self.found.as_ref()?.settled;
                let s = known
                    .iter()
                    .find(|s| s.clash.file == *file && s.clash.id == *id)?;
                let now = s.picks.iter().copied().map(Some).collect();
                Some((
                    &s.clash,
                    if self.new.is_empty() {
                        now
                    } else {
                        self.new.clone()
                    },
                ))
            }
        }
    }

    fn picked(&self, c: &Clash) -> Vec<Option<Pick>> {
        let known = self.picks.get(&c.file).map(|(_, picks)| picks.clone());
        known.unwrap_or_else(|| vec![None; c.choices()])
    }

    fn left(&self) -> usize {
        let none = |c: &Clash| self.picked(c).iter().filter(|p| p.is_none()).count();
        self.open().iter().map(none).sum()
    }

    /// Pick a side for one spot, or for all of them.
    fn pick(&mut self, spot: Option<usize>, pick: Pick) {
        let Some((c, mut picks)) = self.shown() else {
            return;
        };
        let (file, id) = (c.file.clone(), c.id.clone());
        match spot {
            Some(i) if i < picks.len() => picks[i] = Some(pick),
            Some(_) => return,
            None => picks.fill(Some(pick)),
        }
        match self.at {
            Some(At::Settled(..)) => {
                self.new = picks;
                self.said.clear();
            }
            _ => drop(self.picks.insert(file, (id, picks))),
        }
    }

    fn work(&mut self, cx: &mut Cx, job: &str, doing: &'static str, args: &impl Serialize) {
        self.asked = Some(doing);
        self.said.clear();
        cx.start(job, job, args);
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match key.split_once(':').unwrap_or((key, "")) {
            ("at", file) => {
                self.at = Some(At::Open(file.into()));
                self.new.clear();
            }
            ("was", which) => {
                let (id, file) = which.split_once(':').unwrap_or_default();
                self.at = Some(At::Settled(file.into(), id.into()));
                self.new.clear();
            }
            ("all", side) => {
                if let Some(p) = settle::pick(side) {
                    self.pick(None, p);
                }
            }
            ("side", which) => {
                let (spot, side) = which.split_once(':').unwrap_or_default();
                if let (Ok(i), Some(p)) = (spot.parse(), settle::pick(side)) {
                    self.pick(Some(i), p);
                }
            }
            ("open", note) => cx.open(note),
            ("settle", _) => {
                let choices = self.open().iter().filter_map(|c| {
                    let picks: Option<Vec<Pick>> = self.picked(c).into_iter().collect();
                    let (file, id) = (c.file.clone(), c.id.clone());
                    Some(Choice {
                        file,
                        id,
                        picks: picks?,
                    })
                });
                let choices = choices.collect();
                self.work(cx, "settle", "Settling…", &Settle { choices });
            }
            ("again", _) => {
                let Some((c, picks)) = self.shown() else { return };
                let (file, id) = (c.file.clone(), c.id.clone());
                if let Some(picks) = picks.into_iter().collect() {
                    self.work(cx, "again", "Changing the note…", &Choice { file, id, picks });
                }
            }
            _ => cx.same(),
        }
    }

    fn done(&mut self, key: &str, result: Result<Answer, String>, cx: &mut Cx) {
        if key == "clashes" {
            self.reading = false;
            if std::mem::take(&mut self.read_again) {
                self.read(cx);
                return;
            }
            let json = result.map(|a| a.json.unwrap_or_default());
            match json.and_then(|j| serde_json::from_str(&j).map_err(|e| e.to_string())) {
                Ok(found) => self.found(found),
                Err(why) => {
                    self.found = Some(Clashes::default());
                    (self.said, self.wrong) = (why, true);
                }
            }
            return;
        }
        self.asked = None;
        self.wrong = result.is_err();
        self.said = match result {
            Ok(done) => {
                self.new.clear();
                done.line
            }
            Err(why) => why,
        };
        self.read(cx);
    }

    fn list(&self) -> Node {
        let line = |key: String, name: &str, on: bool, about: Node| {
            column([text(name).style("strong").prop("lines", 1), about])
                .key(key)
                .prop("clicks", true)
                .gap(2.)
                .prop("pad-x", 10)
                .prop("pad-y", 7)
                .prop("rounded", 5)
                .when(on, |n| n.background("hover"))
        };
        let title = |t: &str| text(t).small().muted().prop("pad-x", 10).prop("pad-y", 4);
        let mut rows = Vec::new();
        if !self.open().is_empty() {
            rows.push(title("Changed on both sides"));
        }
        for c in self.open() {
            let picks = self.picked(c);
            let made = picks.iter().flatten().count();
            let about = match (made == picks.len(), picks.len()) {
                (true, _) => sign("check", in_words(&picks), "success"),
                _ if c.pieces.is_empty() => text(differs(c)).small().colour("warning"),
                (_, n) => text(format!("{made} of {n} chosen")).small().colour("warning"),
            };
            let on = self.at == Some(At::Open(c.file.clone()));
            rows.push(line(format!("at:{}", c.file), name_of(&c.file), on, about));
        }
        let settled = self.found.iter().flat_map(|f| &f.settled);
        for (i, s) in settled.enumerate() {
            if i == 0 {
                rows.push(title("Settled lately"));
            }
            let picks: Vec<_> = s.picks.iter().copied().map(Some).collect();
            let about = text(format!("{}, {}", in_words(&picks), s.when)).small().muted();
            let on = self.at == Some(At::Settled(s.clash.file.clone(), s.clash.id.clone()));
            let key = format!("was:{}:{}", s.clash.id, s.clash.file);
            rows.push(line(key, name_of(&s.clash.file), on, about));
        }
        scroll("clashes", rows).width(250.).pad(8.).gap(3.)
    }

    fn clash(&self, cx: &Cx, c: &Clash, picks: &[Option<Pick>]) -> Node {
        let note = settle::note(cx.vault, c).filter(|n| cx.vault.index_of(n).is_some());
        let settled = matches!(self.at, Some(At::Settled(..)));
        let mut head = vec![heading(2, name_of(&c.file)).grow()];
        head.extend(note.map(|n| open_note(&n)));
        if picks.len() > 1 {
            head.push(button("all:mine", "Mine everywhere").small());
            head.push(button("all:theirs", "Theirs everywhere").small());
        }
        let mut out = vec![row(head).prop("wrap", true).gap(8.)];
        if settled {
            let line = "This was settled. Choose something else, and the note changes to that; what you wrote \
                        in it since stays.";
            out.push(text(line).small().muted());
        } else if !c.pieces.is_empty() {
            let line = "Everything else that changed on either side is put together already.";
            out.push(text(line).small().muted());
        }
        if c.pieces.is_empty() {
            out.push(self.whole(c, picks.first().copied().flatten()));
        }
        for (i, spot) in spots(&c.pieces).enumerate() {
            out.push(self.spot(c, i, spot, picks[i]));
        }
        let all: Option<Vec<Pick>> = picks.iter().copied().collect();
        if let Some(whole) = all.and_then(|p| compose(&c.pieces, &p)).filter(|w| !w.is_empty()) {
            let (fields, body) = split_frontmatter(&whole);
            let fields = fields.map(|f| text(f.trim_end()).style("mono").muted());
            let rest = [markdown(body)];
            let read = group(
                format!("reads:{}", c.file),
                "How the note will read",
                fields.into_iter().chain(rest),
            );
            out.push(read.prop("folded", true));
        }
        scroll(&format!("clash:{}:{}", c.id, c.file), out)
            .pad(16.)
            .gap(12.)
            .grow()
    }

    /// One version or the other, for a file that can't have some of each.
    fn whole(&self, c: &Clash, now: Option<Pick>) -> Node {
        let show = |s: &Side| match &s.text {
            _ if s.change == "deleted" => text("Deleted").colour("danger"),
            Some(t) if c.file.ends_with(".md") => markdown(start_of(split_frontmatter(t).1)),
            _ => text("This version of the file").muted(),
        };
        let gone = |s: &Side| s.change == "deleted";
        let label = |s: &Side, other: &Side, usual: &str| match (gone(s), gone(other)) {
            (true, _) => "Delete it".to_string(),
            (_, true) => "Keep it".to_string(),
            _ => usual.to_string(),
        };
        let options = [
            option("mine", label(&c.mine, &c.theirs, "Mine")),
            option("theirs", label(&c.theirs, &c.mine, "Theirs")),
        ];
        self.two(
            c,
            0,
            differs(c),
            [show(&c.mine), show(&c.theirs)],
            now,
            options.into(),
        )
    }

    fn spot(&self, c: &Clash, i: usize, spot: &Spot, now: Option<Pick>) -> Node {
        let title = match (spot.field, spot.place.as_str()) {
            (true, name) if name.contains(", ") => format!("Fields {name}"),
            (true, name) => format!("Field “{name}”"),
            (_, "") => "At the start".into(),
            (_, name) => format!("Under “{name}”"),
        };
        let show = |mine: &str, other: &str| match () {
            _ if mine.trim().is_empty() => text("Nothing: it was taken out").muted(),
            _ if spot.field => markdown(field(&spot.place, mine)),
            _ => markdown(marked(mine, other)),
        };
        let sides = [show(&spot.mine, &spot.theirs), show(&spot.theirs, &spot.mine)];
        let mut options = vec![option("mine", "Mine"), option("theirs", "Theirs")];
        if spot.both.is_some() {
            options.push(option("both", "Both"));
        }
        self.two(c, i, title, sides, now, options)
    }

    /// Two versions beside one another, and the choice between them. Clicking one chooses it.
    fn two(
        &self,
        c: &Clash,
        i: usize,
        title: String,
        shown: [Node; 2],
        now: Option<Pick>,
        options: Vec<Node>,
    ) -> Node {
        let same = c.mine.who == c.theirs.who;
        let who = |s: &Side, place: &str| match same {
            _ if s.when.is_empty() => String::new(),
            true => format!("{place} {}", s.when),
            false => format!("{}, {}", s.who, s.when),
        };
        let about = [
            ("Mine", "mine", Pick::Mine, who(&c.mine, "here")),
            ("Theirs", "theirs", Pick::Theirs, who(&c.theirs, "sent")),
        ];
        let cards = about
            .into_iter()
            .zip(shown)
            .map(|((name, key, pick, who), shown)| {
                let on = now == Some(pick) || now == Some(Pick::Both);
                let who = text(who).small().muted().prop("lines", 1);
                card([
                    row([text(name).style("strong").prop("min-width", 60).grow(), who]),
                    shown,
                ])
                .key(format!("side:{i}:{key}"))
                .prop("clicks", true)
                .pad(12.)
                .gap(6.)
                .grow()
                .when(on, |n| n.prop("border", "accent"))
            });
        column([
            text(title).style("strong").muted(),
            row(cards).align("stretch").prop("stack-under", BESIDE).gap(12.),
            row([choice(format!("pick:{i}"), now.map_or("", word), options)]),
        ])
        .gap(8.)
    }

    fn foot(&self) -> Node {
        let busy = self.asked.or(self.state.busy.as_deref());
        let line = match busy {
            Some(doing) => text(doing).small().colour("accent"),
            None if !self.said.is_empty() => {
                let colour = if self.wrong { "danger" } else { "accent" };
                text(&self.said).small().colour(colour).prop("select", true)
            }
            None => text(
                "Your notes stay as you left them until you press Settle. Both versions are kept, so you can \
                 choose again.",
            )
            .small()
            .muted(),
        };
        let mut parts = vec![line.grow()];
        if let Some(At::Settled(..)) = self.at {
            let changed = !self.new.is_empty();
            let off = !changed || busy.is_some();
            parts.push(button("again", "Change the note").style("primary").disabled(off));
        } else if !self.open().is_empty() {
            let left = self.left();
            if left > 0 {
                parts.push(text(format!("{left} left to choose")).small().muted());
            }
            let off = left > 0 || busy.is_some();
            parts.push(button("settle", "Settle and sync").style("primary").disabled(off));
        }
        foot(parts)
    }
}

/// How the two versions differ, for a file that can only be one of them.
fn differs(c: &Clash) -> String {
    match (c.mine.change.as_str(), c.theirs.change.as_str()) {
        ("deleted", _) => "Deleted here, changed there",
        (_, "deleted") => "Changed here, deleted there",
        _ => "Changed on both sides",
    }
    .into()
}

/// `Mine`, or `Mine and both`.
fn in_words(picks: &[Option<Pick>]) -> String {
    let some = |p: Pick| picks.contains(&Some(p)).then(|| word(p));
    let all: Vec<&str> = [Pick::Mine, Pick::Theirs, Pick::Both]
        .into_iter()
        .filter_map(some)
        .collect();
    lorewright_parts::title_case(&all.join(" and "))
}

/// The first lines of a text, enough to know it by.
fn start_of(body: &str) -> String {
    const LINES: usize = 12;
    let mut lines = body.trim_start().lines();
    let mut out: Vec<&str> = lines.by_ref().take(LINES).collect();
    if lines.next().is_some() {
        out.push("\n…");
    }
    out.join("\n")
}

/// A field's value as it reads, without its name when that is over it already.
fn field(name: &str, lines: &str) -> String {
    let bare = |v: &str| v.trim().trim_matches(['"', '\'']).to_string();
    let one = |l: &str| match l.trim_start().strip_prefix("- ") {
        Some(item) => format!("- {}", bare(item)),
        None => match l.split_once(':') {
            Some((n, v)) if n == name => Some(bare(v))
                .filter(|v| !v.is_empty())
                .unwrap_or("(empty)".into()),
            Some((n, v)) => format!("{n}: {}  ", bare(v)),
            None => l.to_string(),
        },
    };
    let all: Vec<String> = lines.lines().filter(|l| !l.trim().is_empty()).map(one).collect();
    all.join("\n")
}

/// The text with the words highlighted that the other version hasn't got.
fn marked(text: &str, other: &str) -> String {
    let (mine, theirs) = (words(text), words(other));
    let diff = similar::TextDiff::from_slices(&theirs, &mine);
    let mut new = vec![false; mine.len()];
    let mut shared = false;
    for op in diff.ops() {
        let equal = op.tag() == similar::DiffTag::Equal;
        for i in op.new_range() {
            new[i] = !equal;
            shared |= equal && mine[i].contains(char::is_alphanumeric);
        }
    }
    // All of it differs, or a mark would break what is written there.
    if !shared || text.contains(['`', '$', '|', '=', '<']) {
        return text.into();
    }
    let word = |i: usize| mine[i].contains(char::is_alphanumeric);
    let mut out = String::new();
    let mut i = 0;
    while i < mine.len() {
        if !(new[i] && word(i)) {
            out.push_str(mine[i]);
            i += 1;
            continue;
        }
        // On to the last new word before one they share, or the line's end.
        let mut end = i + 1;
        let mut at = end;
        while at < mine.len() && !mine[at].contains('\n') && (new[at] || !word(at)) {
            let plain = word(at) || mine[at].chars().all(|c| c == ' ' || c == ',' || c == '\'');
            if !plain {
                break;
            }
            at += 1;
            if new[at - 1] && word(at - 1) {
                end = at;
            }
        }
        out.push_str("==");
        out.push_str(&mine[i..end].concat());
        out.push_str("==");
        i = end;
    }
    out
}

/// Words, spaces and signs one by one; a link is one word.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let kind = |c: char| (c.is_alphanumeric(), c == ' ');
        let len = match rest.strip_prefix("[[").and_then(|r| r.find("]]")) {
            Some(end) => end + 4,
            None if kind(first) == (false, false) => first.len_utf8(),
            None => rest.find(|c| kind(c) != kind(first)).unwrap_or(rest.len()),
        };
        let (word, after) = rest.split_at(len);
        out.push(word);
        rest = after;
    }
    out
}

impl Panel for SettlePanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(found) = &self.found else {
            return nothing("Looking…");
        };
        if found.files.is_empty() && found.settled.is_empty() {
            let why = match self.said.is_empty() {
                true => {
                    "Nothing clashes. When a note changes on two computers in the same place, you choose here \
                         what to keep."
                }
                false => &self.said,
            };
            return nothing(why);
        }
        let main = match self.shown() {
            Some((c, picks)) => self.clash(cx, c, &picks),
            None => nothing("Everything is settled. Click one on the left to choose again.").grow(),
        };
        let both = row([self.list(), divider().prop("axis", "y"), main])
            .prop("stack-under", NARROW)
            .align("stretch")
            .gap(0.)
            .grow();
        column([both, divider(), self.foot()]).gap(0.).grow()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => self.read(cx),
            Event::Shared { topic, json, .. } if topic == STATE => {
                let state: State = json
                    .and_then(|j| serde_json::from_str(&j).ok())
                    .unwrap_or_default();
                let moved = state.clashing != self.state.clashing;
                self.state = state;
                if moved {
                    self.read(cx);
                }
            }
            Event::VaultChanged if self.found.as_ref().is_some_and(|f| !f.settled.is_empty()) => {
                self.read(cx)
            }
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed {
                key,
                value: Value::Text(side),
                ..
            } => {
                let spot = key.strip_prefix("pick:").and_then(|i| i.parse().ok());
                if let (Some(i), Some(p)) = (spot, settle::pick(&side)) {
                    self.pick(Some(i), p);
                }
            }
            Event::Done { key, result, .. } => self.done(&key, result, cx),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let left = Left {
            picks: self.picks.clone(),
        };
        Saved::own(serde_json::to_string(&left).unwrap_or_default())
    }

    /// Only there while something waits.
    fn status(&self) -> Option<Button> {
        let n = self.state.clashing.as_ref()?.files.len();
        let tip = "Notes changed on two computers in the same place: choose what to keep";
        Some(
            Button::new(format!("{n} to settle"))
                .icon("git-merge")
                .tip(tip)
                .loud(true),
        )
    }
}

#[cfg(test)]
mod tests {
    use lorewright_core::Vault;
    use lorewright_core::merge::pieces;
    use lorewright_panel::{Driver, Request};
    use lorewright_sync_api::{Clashing, Settled};

    use super::*;

    const NOTE: &str = "---\nruler: Ana\n---\nThe harbour freezes in winter.\n";

    fn kell() -> Clash {
        let mine = NOTE
            .replace("Ana", "\"[[Bo]]\"")
            .replace("in winter", "from midwinter");
        let theirs = NOTE
            .replace("Ana", "Cy")
            .replace("in winter", "two winters in three");
        let side = |text: &str, who: &str| Side {
            change: "changed".into(),
            who: who.into(),
            when: "2026-12-23 12:04".into(),
            text: Some(text.into()),
        };
        Clash {
            file: "docs/Kell.md".into(),
            id: "a-b".into(),
            pieces: pieces(NOTE, &mine, &theirs),
            mine: side(&mine, "Edda"),
            theirs: side(&theirs, "Wren"),
        }
    }

    fn ash() -> Clash {
        let mine = Side {
            change: "changed".into(),
            text: Some("A hill.\n".into()),
            ..Side::default()
        };
        let theirs = Side {
            change: "deleted".into(),
            ..Side::default()
        };
        Clash {
            file: "docs/Ash.md".into(),
            id: "c-gone".into(),
            mine,
            theirs,
            pieces: Vec::new(),
        }
    }

    fn found(files: Vec<Clash>) -> Clashes {
        Clashes {
            files,
            ..Clashes::default()
        }
    }

    fn tell(d: &mut Driver, found: &Clashes) {
        d.send(Event::done("clashes", answer(Ok(found))));
    }

    fn open(found: &Clashes) -> Driver {
        let mut d = Driver::open(spec().make, Vault::empty(), None).of("publish");
        assert!(d.shows("Looking…"));
        assert_eq!(started(&mut d), [("clashes".to_string(), "null".to_string())]);
        tell(&mut d, found);
        d
    }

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
    fn settles_once_every_spot_is_chosen() {
        let mut d = open(&found(vec![kell(), ash()]));
        assert!(d.shows("Field “ruler”") && d.shows("At the start") && d.shows("0 of 2 chosen"));
        assert!(d.shows("The harbour freezes ==from midwinter==."));
        assert!(d.shows("Edda, 2026-12-23 12:04"));
        assert!(d.shows("Changed here, deleted there") && d.shows("3 left to choose"));
        assert!(off(&d, "settle") && !d.shows("How the note will read"));
        // A field has one value, so there is no Both for it.
        assert_eq!(d.node("pick:0").children.len(), 2);
        assert_eq!(d.node("pick:1").children.len(), 3);
        d.click("side:0:theirs");
        d.set("pick:1", "both");
        assert!(d.shows("Theirs and both") && d.shows("How the note will read"));
        assert!(d.shows("The harbour freezes from midwinter.\n\nThe harbour freezes two winters in three."));
        d.click("at:docs/Ash.md");
        assert!(d.shows("Keep it") && d.shows("Delete it") && d.shows("A hill."));
        d.set("pick:0", "mine");
        assert!(!off(&d, "settle"));
        d.click("settle");
        let choice = |file: &str, id: &str, picks: &[Pick]| Choice {
            file: file.into(),
            id: id.into(),
            picks: picks.to_vec(),
        };
        let ask = Settle {
            choices: vec![
                choice("docs/Kell.md", "a-b", &[Pick::Theirs, Pick::Both]),
                choice("docs/Ash.md", "c-gone", &[Pick::Mine]),
            ],
        };
        assert_eq!(
            started(&mut d),
            [("settle".to_string(), serde_json::to_string(&ask).unwrap())]
        );
        assert!(d.shows("Settling…") && off(&d, "settle"));
        // It didn't go through: the choices are still there.
        d.done("settle", Err("no network"));
        assert!(d.shows("no network") && !off(&d, "settle"));
        d.click("settle");
        d.done("settle", Ok("settled 2; published 3"));
        d.asked();
        tell(&mut d, &found(Vec::new()));
        assert!(d.shows("settled 2; published 3"));
    }

    #[test]
    fn choices_last_as_long_as_what_they_were_made_for() {
        let mut d = open(&found(vec![kell()]));
        d.click("all:mine");
        assert!(!off(&d, "settle"));
        let left = d.panel().save();
        let mut d = Driver::reopen(spec().make, left, Vault::empty(), None).of("publish");
        tell(&mut d, &found(vec![kell()]));
        assert!(!off(&d, "settle"), "kept while the panel was shut");
        let state = State {
            clashing: Some(Clashing {
                files: vec!["docs/Kell.md".into()],
                between: "x..y".into(),
            }),
            ..State::default()
        };
        d.asked();
        d.share(STATE, Some(serde_json::to_string(&state).unwrap()));
        assert_eq!(d.panel().status().unwrap().text, "1 to settle");
        let mut other = kell();
        other.id = "a-d".into();
        tell(&mut d, &found(vec![other]));
        assert!(off(&d, "settle") && d.shows("2 left to choose"));
    }

    #[test]
    fn chooses_again() {
        let one = Settled {
            clash: kell(),
            picks: vec![Pick::Mine, Pick::Theirs],
            when: "2026-12-21 09:00".into(),
        };
        let mut d = open(&Clashes {
            settled: vec![one],
            ..Clashes::default()
        });
        assert!(d.shows("Everything is settled.") && d.panel().status().is_none());
        d.click("was:a-b:docs/Kell.md");
        assert!(off(&d, "again"));
        d.set("pick:1", "mine");
        d.click("again");
        let (job, json) = started(&mut d).remove(0);
        assert_eq!(job, "again");
        assert!(json.contains(r#""picks":["mine","mine"]"#), "{json}");
        d.done("again", Ok("Kell is changed. Undo takes it back."));
        assert!(d.shows("Undo takes it back."));
    }

    #[test]
    fn marks_the_words_that_differ() {
        let same = |t: &str, o: &str| assert_eq!(marked(t, o), t);
        assert_eq!(
            marked(
                "The [[Ash]] cut a long channel, by hand.\n",
                "The [[Ash]] light fires.\n"
            ),
            "The [[Ash]] ==cut a long channel, by hand==.\n"
        );
        assert_eq!(marked("by [[Ash]] now", "by [[Elm]] now"), "by ==[[Ash]]== now");
        assert_eq!(marked("a b", "a b c"), "a b");
        same("nothing alike", "all new");
        same("a `code` b", "a c");
        assert_eq!(field("ruler", "ruler: \"[[Bo]]\"\n"), "[[Bo]]");
        assert_eq!(field("ruler", "ruler: ''\n"), "(empty)");
        assert_eq!(
            field("towns", "  - \"[[A]]\"\n  - \"[[B]]\"\n"),
            "- [[A]]\n- [[B]]"
        );
    }
}
