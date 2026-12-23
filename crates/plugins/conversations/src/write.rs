//! Writing a conversation: starting one, and putting lines, choices and parts in its text. Everything
//! round what is changed stays as it was written.

use lorewright_core::fm::{self, as_link};
use lorewright_core::note::plain_links;
use lorewright_core::ops::Ops;
use lorewright_core::vault::Vault;
use lorewright_plugin::{config, find_note};

use crate::hear::{self, CONVERSATION};
use crate::read::{self, Part, Say, Script, Step, To};

/// Where new ones go in a vault that has none and doesn't say.
const FOLDER: &str = "Conversations";

/// Somebody or somewhere, as a link when the vault has a note for them.
fn named(ops: &Ops, name: &str) -> String {
    match find_note(ops.vault(), name) {
        Ok(i) => as_link(&ops.vault().notes[i].stem),
        Err(_) => name.trim().to_string(),
    }
}

/// Put somebody in a list of links. A cook with no note is only a name there: a link would be a broken one.
pub fn put(ops: &mut Ops, note: &str, field: &str, name: &str) -> Result<(), String> {
    let name = named(ops, name);
    if name.starts_with("[[") {
        return ops.add(note, field, &[name]);
    }
    if let Some(text) = fm::add_item(&ops.text(note)?, field, &name) {
        ops.tx_mut().write(note, text);
    }
    Ok(())
}

pub fn start(
    ops: &mut Ops,
    title: &str,
    present: &[String],
    listening: &[String],
    location: Option<&str>,
    part: &str,
) -> Result<(), String> {
    let set = config::of(crate::ID).text("folder").unwrap_or_default();
    let usual = ops.usual_folder(CONVERSATION);
    let folder = [set.as_str(), &usual, FOLDER]
        .into_iter()
        .find(|f| !f.trim().is_empty())
        .unwrap_or(FOLDER);
    let typed = ops.schema().is_some_and(|s| s.traits.contains_key(CONVERSATION));
    let traits = if typed {
        vec![CONVERSATION.to_string()]
    } else {
        Vec::new()
    };
    let note = ops.create(&traits, title, folder, &[])?;
    if !typed {
        ops.add(&note, "components", &[CONVERSATION.into()])?;
    }
    for (field, who) in [("present", present), ("listening", listening)] {
        for name in who {
            put(ops, &note, field, name)?;
        }
    }
    if let Some(place) = location {
        let place = named(ops, place);
        ops.set(&note, "location", [place])?;
    }
    if config::of(crate::ID).flag("private") {
        ops.set(&note, "publish", ["false"])?;
    }
    let title = &ops.note(&note)?.stem;
    ops.set_body(&note, &format!("# {title}\n\n## {}\n\n", part.trim()))
}

/// A line somebody says, as it is typed: links and all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub who: String,
    /// What goes in the brackets: `quietly to Linnet`.
    pub how: String,
    pub words: String,
    /// What it gives away, one thing on a line.
    pub tells: String,
}

impl Typed {
    /// With no spaces at the ends, and no empty lines: one would end what is said.
    fn tidy(&self) -> Typed {
        let lines = |text: &str| {
            let kept: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            kept.join("\n")
        };
        Typed {
            who: self.who.trim().into(),
            how: lines(&self.how).replace('\n', " "),
            words: lines(&self.words),
            tells: lines(&self.tells),
        }
    }

    /// As it is shown to be edited: a name that is a link reads as a name.
    pub fn shown(&self) -> Typed {
        Typed {
            who: plain_links(&self.who),
            ..self.clone()
        }
    }

    fn text(&self) -> Vec<String> {
        let head = match self.how.is_empty() {
            true => format!("**{}:**", self.who),
            false => format!("**{}** ({}):", self.who, self.how),
        };
        let mut words = self.words.lines();
        let mut out = vec![
            format!("{head} {}", words.next().unwrap_or_default())
                .trim_end()
                .into(),
        ];
        out.extend(words.map(String::from));
        out.extend(self.tells.lines().map(|t| format!("tells:: {t}")));
        out
    }
}

/// A conversation's text, to be changed. Lines are the body's, from 1.
pub struct Text<'a> {
    vault: &'a Vault,
    stem: String,
    lines: Vec<String>,
    script: Script,
}

impl<'a> Text<'a> {
    pub fn new(vault: &'a Vault, stem: &str, body: &str) -> Text<'a> {
        Text {
            vault,
            stem: stem.into(),
            lines: body.split('\n').map(String::from).collect(),
            script: hear::script(vault, stem, body),
        }
    }

    pub fn body(&self) -> String {
        self.lines.join("\n")
    }

    fn read_again(&mut self) {
        self.script = hear::script(self.vault, &self.stem, &self.body());
    }

    fn says(&self) -> impl Iterator<Item = &Say> {
        (self.script.parts.iter().flat_map(|p| &p.steps)).filter_map(|s| match s {
            Step::Say(say) => Some(say),
            _ => None,
        })
    }

    /// The part whose heading is on this line, or that has it in it.
    fn part(&self, line: usize) -> Option<&Part> {
        self.script.parts.iter().find(|p| p.line <= line && line <= p.end)
    }

    /// What is said on this line, as it is written.
    pub fn typed(&self, line: usize) -> Option<Typed> {
        let say = self.says().find(|s| s.line == line)?;
        let of = |n: &usize| self.lines[n - 1].trim();
        let (who, how, words) = read::spoken(of(&line))?;
        let mut words = vec![words.trim()];
        words.extend(say.more.iter().map(of));
        let tells = say.told.iter().filter_map(|n| Some(read::field(of(n))?.1));
        let typed = Typed {
            who: who.into(),
            how: how.into(),
            words: words.join("\n"),
            tells: tells.collect::<Vec<_>>().join("\n"),
        };
        Some(typed.tidy())
    }

    /// Put these lines in after line `after`, with an empty one on either side.
    fn put_in(&mut self, after: usize, new: Vec<String>) -> usize {
        let mut at = after.min(self.lines.len());
        while at > 0 && self.lines[at - 1].trim().is_empty() {
            at -= 1;
        }
        let mut block = Vec::new();
        if at > 0 {
            block.push(String::new());
        }
        block.extend(new);
        if (self.lines.get(at)).is_none_or(|next| !next.trim().is_empty()) {
            block.push(String::new());
        }
        self.lines.splice(at..at, block);
        at + if at > 0 { 2 } else { 1 }
    }

    /// Whether what was just written reads as it was meant: words can hold what means something else at
    /// the start of a line, as `- [[#A part]]` does.
    fn meant(&mut self, line: usize, typed: &Typed) -> Result<usize, String> {
        self.read_again();
        match self.typed(line).as_ref() == Some(typed) {
            true => Ok(line),
            false => Err("That would be read as something other than a line somebody says. Look for a colon or a bracket in the name or in how it is said, and for a heading or a link at the start of a line".into()),
        }
    }

    /// Change what is said on a line.
    pub fn change(&mut self, line: usize, typed: &Typed) -> Result<usize, String> {
        let typed = typed.tidy();
        if self.typed(line).as_ref() == Some(&typed) {
            return Ok(line);
        }
        self.take_out(line)?;
        self.lines.splice(line - 1..line - 1, typed.text());
        self.meant(line, &typed)
    }

    /// Take out a line with all that belongs to it; what is round it closes up only in [`Text::remove`].
    fn take_out(&mut self, line: usize) -> Result<(), String> {
        let say = self.says().find(|s| s.line == line);
        let say = say.ok_or("That line isn't in the note any more")?;
        let mut all: Vec<usize> = [line].iter().chain(&say.more).chain(&say.told).copied().collect();
        all.sort_unstable();
        for n in all.into_iter().rev() {
            self.lines.remove(n - 1);
        }
        Ok(())
    }

    pub fn remove(&mut self, line: usize) -> Result<(), String> {
        self.take_out(line)?;
        let empty = |l: Option<&String>| l.is_some_and(|l| l.trim().is_empty());
        if line > 1 && empty(self.lines.get(line - 2)) && empty(self.lines.get(line - 1)) {
            self.lines.remove(line - 1);
        }
        self.read_again();
        Ok(())
    }

    /// Say something new: after the line said on `after`, or, where that is a part's heading, at the end
    /// of the part.
    pub fn add(&mut self, after: usize, typed: &Typed) -> Result<usize, String> {
        let typed = typed.tidy();
        let last = |s: &Say| s.more.iter().chain(&s.told).copied().max().unwrap_or(s.line);
        let said = self.says().find(|s| s.line == after).map(last);
        let after = match said {
            Some(last) => last,
            None => {
                let part = self.part(after).ok_or("That part isn't in the note any more")?;
                part.ways.first().map_or(part.end, |w| w.line - 1)
            }
        };
        let line = self.put_in(after, typed.text());
        self.meant(line, &typed)
    }

    /// Lead on from the part at `line` to another.
    pub fn add_way(&mut self, line: usize, to: &str, label: &str) -> Result<(), String> {
        let label = label.trim();
        if label.contains(['[', ']', '|', '\n']) {
            return Err("What is chosen can't have [, ] or | in it".into());
        }
        let part = self.part(line).ok_or("That part isn't in the note any more")?;
        let way = match label.is_empty() || label == to {
            true => format!("- [[#{to}]]"),
            false => format!("- [[#{to}|{label}]]"),
        };
        match part.ways.last().map(|w| w.line) {
            Some(last) => self.lines.insert(last, way),
            None => {
                self.put_in(part.end, vec![way]);
            }
        }
        self.read_again();
        Ok(())
    }

    /// Add a part, and the choice that leads to it from the part at `line`. Gives the line of its heading.
    pub fn add_part(&mut self, line: usize, name: &str, label: &str) -> Result<usize, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the part a name".into());
        }
        if name.contains(['#', '|', '^', '[', ']', '%', '\\', '\n']) {
            return Err(
                "A part's name can't have #, |, ^, %, \\ or square brackets in it: links to it would break"
                    .into(),
            );
        }
        if self
            .script
            .parts
            .iter()
            .any(|p| read::same(&p.name) == read::same(name))
        {
            return Err(format!("There is a part called {name} already"));
        }
        self.add_way(line, name, label)?;
        let last = self.script.parts.last().map_or(self.lines.len(), |p| p.end);
        let headed = self.script.parts.iter().find(|p| p.level > 0);
        let level = headed.map_or(2, |p| p.level);
        let at = self.put_in(last, vec![format!("{} {name}", "#".repeat(level))]);
        self.read_again();
        let to = To::Part(name.to_string());
        let leads = self.script.parts.iter().flat_map(|p| &p.ways).any(|w| w.to == to);
        match leads && self.part(at).is_some_and(|p| p.line == at) {
            true => Ok(at),
            false => Err(format!("A part can't be called {name}")),
        }
    }
}

/// Change the text of the conversation in `note`. Lines are its file's, as [`hear::read`] gives them, and
/// so is the one that comes back.
pub fn edit<T>(
    ops: &mut Ops,
    note: &str,
    f: impl FnOnce(&mut Text, usize) -> Result<T, String>,
) -> Result<T, String> {
    let n = ops.note(note)?;
    let mut text = Text::new(ops.vault(), &n.stem, &n.body);
    let done = f(&mut text, n.body_line - 1)?;
    let body = text.body();
    if body != n.body {
        ops.set_body(note, &body)?;
    }
    Ok(done)
}

/// How a name that was typed or picked is written: a link where the vault has a note for it.
pub fn name(vault: &Vault, typed: &str) -> String {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains("[[") {
        return typed.into();
    }
    find_note(vault, typed).map_or(typed.into(), |i| as_link(&vault.notes[i].stem))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALK: &str = "\n# Talk\n\nBefore.\n\n## One\n\n**A:** Hello\nthere.\ntells:: a thing\n\n**[[B]]** (quietly to A): Hm.\n\n- [[#Two]]\n\n## Two\n\n**B:** Bye.\n\n## Notes\n\nKeep me.\n";

    fn typed(who: &str, how: &str, words: &str, tells: &str) -> Typed {
        Typed {
            who: who.into(),
            how: how.into(),
            words: words.into(),
            tells: tells.into(),
        }
    }

    fn changed(f: impl FnOnce(&mut Text) -> Result<(), String>) -> Result<String, String> {
        let vault = Vault::empty();
        let mut text = Text::new(&vault, "Talk", TALK);
        f(&mut text)?;
        Ok(text.body())
    }

    #[test]
    fn a_line_changes_and_nothing_round_it_does() {
        let vault = Vault::empty();
        let text = Text::new(&vault, "Talk", TALK);
        assert_eq!(text.typed(8), Some(typed("A", "", "Hello\nthere.", "a thing")));
        assert_eq!(text.typed(12), Some(typed("[[B]]", "quietly to A", "Hm.", "")));
        assert_eq!(text.typed(9), None);
        let new = typed("A", "to B", "Go.\n\n Now. ", "one\n\ntwo");
        let out = changed(|t| t.change(8, &new).map(|line| assert_eq!(line, 8))).unwrap();
        let want = TALK.replace(
            "**A:** Hello\nthere.\ntells:: a thing",
            "**A** (to B): Go.\nNow.\ntells:: one\ntells:: two",
        );
        assert_eq!(out, want);
        assert_eq!(
            changed(|t| t.remove(8)).unwrap(),
            TALK.replace("**A:** Hello\nthere.\ntells:: a thing\n\n", "")
        );
    }

    #[test]
    fn a_new_line_goes_after_another_or_at_the_end_of_a_part() {
        let new = typed("C", "", "Well.", "");
        let out = changed(|t| t.add(8, &new).map(|line| assert_eq!(line, 12))).unwrap();
        assert_eq!(out, TALK.replace("a thing\n", "a thing\n\n**C:** Well.\n"));
        let out = changed(|t| t.add(6, &new).map(|_| ())).unwrap();
        assert_eq!(out, TALK.replace("Hm.\n", "Hm.\n\n**C:** Well.\n"));
        let out = changed(|t| t.add(16, &new).map(|_| ())).unwrap();
        assert_eq!(out, TALK.replace("Bye.\n", "Bye.\n\n**C:** Well.\n"));
    }

    #[test]
    fn a_new_part_comes_last_with_the_choice_that_leads_to_it() {
        let out = changed(|t| t.add_part(6, "Three", "Leave").map(|_| ())).unwrap();
        let want = TALK
            .replace("- [[#Two]]\n", "- [[#Two]]\n- [[#Three|Leave]]\n")
            .replace("Bye.\n", "Bye.\n\n## Three\n");
        assert_eq!(out, want);
        let out = changed(|t| t.add_way(16, "One", "")).unwrap();
        assert_eq!(out, TALK.replace("Bye.\n", "Bye.\n\n- [[#One]]\n"));
        for wrong in ["", "two", "A [b]"] {
            assert!(
                changed(|t| t.add_part(6, wrong, "").map(|_| ())).is_err(),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_part_may_have_its_heading_underlined() {
        let vault = Vault::empty();
        let mut text = Text::new(
            &vault,
            "Talk",
            "Talk\n====\n\nOne\n---\n\nTwo\n---\n\n**B:** Bye.\n",
        );
        text.add_way(7, "One", "").unwrap();
        text.add(4, &typed("A", "", "Hi.", "")).unwrap();
        text.add_part(4, "Three", "").unwrap();
        assert_eq!(
            text.body(),
            "Talk\n====\n\nOne\n---\n\n**A:** Hi.\n\n- [[#Three]]\n\nTwo\n---\n\n**B:** Bye.\n\n- [[#One]]\n\n## Three\n"
        );
    }

    #[test]
    fn what_would_be_read_as_something_else_is_not_written() {
        for wrong in [
            typed("", "", "Hello", ""),
            typed("A", "in (dim) light", "Hello", ""),
            typed("A", "", "Hello\n- [[#Two]]", ""),
            typed("A", "", "Hello\n**B:** Hi", ""),
            typed("A", "", "Hello\n## Three", ""),
        ] {
            assert!(changed(|t| t.change(8, &wrong).map(|_| ())).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_conversation_with_nothing_in_it_yet_can_begin() {
        let vault = Vault::empty();
        let mut text = Text::new(&vault, "Talk", "# Talk\n\n## Opening\n\n");
        assert_eq!(text.add(3, &typed("A", "", "Hi.", "")), Ok(5));
        assert_eq!(text.body(), "# Talk\n\n## Opening\n\n**A:** Hi.\n\n");
    }
}
