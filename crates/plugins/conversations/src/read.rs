//! A conversation as its note writes it. Nothing here looks at another note: who a name means, and who
//! hears what, is [`crate::hear`]'s work.
//!
//! ```markdown
//! ## The toast
//!
//! They stand for the memorial.
//!
//! **[[Tobias Quill]]:** To those the rotten oak took from us.
//! tells:: [[The Drowning#^gate-rotten]] (lie)
//!
//! **Tobias** (quietly to Linnet, overheard by Wren): Have those books out by morning.
//! tells:: Tobias wants the gate books gone
//!
//! leaves:: Tobias
//!
//! - [[#After he has gone|Wait for him to go]]
//! ```

use std::collections::HashSet;

use lorewright_core::note::{headings, plain_links, prose_lines, wikilinks_whole};

/// What the part before the first heading is called.
const START: &str = "Start";

#[derive(Debug, Default)]
pub struct Script {
    /// In the note's order. The conversation starts at the first.
    pub parts: Vec<Part>,
    /// Lines that can't mean what they say: the line of the body, from 1, and why.
    pub lost: Vec<(usize, String)>,
}

#[derive(Debug, Default)]
pub struct Part {
    pub name: String,
    /// The line of the body, from 1, its heading is on.
    pub line: usize,
    /// How deep its heading is, or 0 where there is none.
    pub level: usize,
    /// The last line before the next heading, whatever that one is.
    pub end: usize,
    pub steps: Vec<Step>,
    pub ways: Vec<Way>,
}

#[derive(Debug)]
pub enum Step {
    /// What happens, in plain words.
    Text(String),
    Say(Say),
    Move(Move, Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Enters,
    /// Starts to listen without the others knowing.
    Listens,
    Leaves,
}

#[derive(Debug, Default)]
pub struct Say {
    pub line: usize,
    pub who: String,
    /// What stands in the brackets, as it is written.
    pub how: String,
    pub to: Vec<String>,
    /// Only those it is said to hear it, and whoever overhears.
    pub quiet: bool,
    pub overheard: Vec<String>,
    pub text: String,
    pub tells: Vec<Tells>,
    /// The lines that go on with its words, and those that say what it gives away.
    pub more: Vec<usize>,
    pub told: Vec<usize>,
}

/// One thing a line gives away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tells {
    /// A link to a claim or a note, as `Note#^id`, and the word in brackets after it.
    Link(String, Option<String>),
    Words(String),
}

/// A way on from a part.
#[derive(Debug)]
pub struct Way {
    pub line: usize,
    pub label: String,
    pub to: To,
}

#[derive(Debug, PartialEq, Eq)]
pub enum To {
    /// A heading of this note.
    Part(String),
    /// Another note, whose conversation carries on from this one.
    Note(String),
}

/// Read a note's body. `stem` is the note's own name, which a link may use for its own headings, and
/// `talks` says whether a name is another conversation's.
pub fn read(stem: &str, body: &str, talks: impl Fn(&str) -> bool) -> Script {
    let mut script = Script::default();
    let mut parts = vec![Part {
        name: START.into(),
        ..Default::default()
    }];
    let mut comment = false;
    // The last line said, while nothing but its own words and what it tells has followed.
    let mut open = false;
    // Headings underlined with `===` or `---`. Dashes under what somebody says are only a line.
    let underlined: Vec<_> = headings(body)
        .into_iter()
        .filter(|h| h.lines == 2 && speech(h.text).is_none() && field(h.text).is_none())
        .collect();
    for l in prose_lines(body) {
        let text = l.text.trim();
        let under = underlined.iter().find(|h| h.has(l.number - 1));
        if under.is_some_and(|h| h.line + 1 == l.number - 1) {
            continue;
        }
        let marks = text.matches("%%").count();
        if comment || text.starts_with("%%") {
            comment ^= marks % 2 == 1;
            continue;
        }
        let begun = parts.len() > 1;
        let part = parts.last_mut().expect("there is always one");
        if text.is_empty() {
            open = false;
            continue;
        }
        if let Some((level, heading)) = under.map(|h| (h.level, h.text)).or_else(|| heading(text)) {
            open = false;
            // The first `# Heading` is the note's title.
            if level > 1 || begun {
                part.end = l.number - 1;
                parts.push(Part {
                    name: heading.into(),
                    line: l.number,
                    level,
                    ..Default::default()
                });
            }
        } else if let Some((key, value)) = field(text) {
            let step = match key {
                "tells" => {
                    let said = part.steps.iter_mut().rev().find_map(|s| match s {
                        Step::Say(say) => Some(say),
                        _ => None,
                    });
                    match said {
                        Some(say) => {
                            say.told.push(l.number);
                            say.tells.extend(tells(value));
                        }
                        None => {
                            let why = "tells:: comes before anybody in this part has spoken";
                            script.lost.push((l.number, why.into()));
                        }
                    }
                    continue;
                }
                "enters" => Move::Enters,
                "listens" => Move::Listens,
                _ => Move::Leaves,
            };
            open = false;
            part.steps.push(Step::Move(step, names(value)));
        } else if let Some(mut say) = speech(text) {
            say.line = l.number;
            open = true;
            part.steps.push(Step::Say(say));
        } else if let Some(way) = way(stem, text, &talks) {
            open = false;
            part.ways.push(Way {
                line: l.number,
                ..way
            });
        } else {
            match part.steps.last_mut() {
                Some(Step::Say(say)) if open => {
                    say.more.push(l.number);
                    add(&mut say.text, text);
                }
                _ => part.steps.push(Step::Text(plain_links(text))),
            }
        }
    }
    parts.last_mut().expect("there is always one").end = body.lines().count();
    // A heading nobody speaks under is a part only when something leads to it: `## Notes` is not one.
    let led_to: HashSet<String> = (parts.iter().flat_map(|p| &p.ways))
        .filter_map(|w| match &w.to {
            To::Part(name) => Some(same(name)),
            To::Note(_) => None,
        })
        .collect();
    let said = |p: &Part| !p.ways.is_empty() || p.steps.iter().any(|s| !matches!(s, Step::Text(_)));
    let begun = |p: &Part| said(p) || led_to.contains(&same(&p.name));
    if parts.iter().any(begun) {
        parts.retain(begun);
    } else {
        // Nobody has spoken yet: it will start under the first heading.
        let first = parts.len().min(2) - 1;
        parts = parts.into_iter().skip(first).take(1).collect();
    }
    script.parts = parts;
    script
}

fn add(text: &mut String, more: &str) {
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&plain_links(more));
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    ((1..=6).contains(&level) && text.starts_with(' '))
        .then(|| (level, text.trim().trim_end_matches('#').trim_end()))
}

/// A heading as links compare them: Obsidian drops what a link can't hold.
pub fn same(heading: &str) -> String {
    let kept: String = (heading.chars())
        .map(|c| match c {
            '#' | '|' | '^' | ':' | '%' | '[' | ']' | '\\' => ' ',
            c => c,
        })
        .collect();
    let words: Vec<String> = kept.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ")
}

/// One of the field lines a conversation has: `tells`, `enters`, `listens` or `leaves`.
pub fn field(line: &str) -> Option<(&'static str, &str)> {
    let (key, value) = line.split_once("::")?;
    let key = ["tells", "enters", "listens", "leaves"]
        .into_iter()
        .find(|k| key.trim().eq_ignore_ascii_case(k))?;
    Some((key, value.trim()))
}

/// `**Name:** words`, `**Name** (how): words` or `**Name (how):** words`.
pub fn speech(line: &str) -> Option<Say> {
    let (name, how, text) = spoken(line)?;
    let who = names(name).into_iter().next()?;
    let mut say = Say {
        who,
        how: plain_links(how.trim()),
        text: plain_links(text.trim()),
        ..Default::default()
    };
    addressed(how, &mut say);
    Some(say)
}

/// The name, what stands in the brackets and the words of a line somebody says, as they are written.
pub fn spoken(line: &str) -> Option<(&str, &str, &str)> {
    let (bold, rest) = line.strip_prefix("**")?.split_once("**")?;
    Some(match bold.trim_end().strip_suffix(':') {
        Some(name) => {
            let (name, how) = bracketed(name.trim());
            (name, how, rest)
        }
        None => {
            let rest = rest.trim_start();
            match rest.strip_prefix(':') {
                Some(text) => (bold, "", text),
                None => {
                    let (how, text) = rest.strip_prefix('(')?.split_once(')')?;
                    (bold, how, text.trim_start().strip_prefix(':')?)
                }
            }
        }
    })
}

/// `Name (how)` as its two halves.
fn bracketed(name: &str) -> (&str, &str) {
    match name.strip_suffix(')').and_then(|n| n.rsplit_once('(')) {
        Some((name, how)) => (name.trim(), how),
        None => (name, ""),
    }
}

/// Who a line is said to, from the words in its brackets: `quietly to Linnet, overheard by Wren`.
fn addressed(how: &str, say: &mut Say) {
    const OVER: &str = "overheard by ";
    const QUIET: &[&str] = &[
        "quietly",
        "aside",
        "whispers",
        "whispering",
        "whispered",
        "whisper",
    ];
    let is_quiet = |w: &str| QUIET.iter().any(|q| w.trim_matches(',').eq_ignore_ascii_case(q));
    let (how, over) = match how.to_ascii_lowercase().find(OVER) {
        Some(at) => (&how[..at], &how[at + OVER.len()..]),
        None => (how, ""),
    };
    say.overheard = names(over);
    say.quiet = !over.is_empty();
    let mut at = 0;
    let mut last = "";
    for word in how.split_inclusive(' ') {
        let bare = word.trim();
        at += word.len();
        if bare.eq_ignore_ascii_case("to") {
            // `leaning to one side` is said to nobody.
            let to = &how[at..];
            if last.is_empty() || last.ends_with(',') || is_quiet(last) || to.starts_with("[[") {
                say.to = names(to);
                break;
            }
        }
        say.quiet |= is_quiet(bare);
        last = bare;
    }
}

/// Names with commas or `and` between, linked or not, without what stands in brackets after one.
pub fn names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut plain = String::new();
    let flush = |plain: &mut String, out: &mut Vec<String>| {
        for n in std::mem::take(plain).replace(" and ", ",").split(',') {
            let n = n.split('(').next().unwrap_or(n).trim();
            let n = n.strip_prefix("and ").unwrap_or(n).trim();
            if !n.is_empty() && !n.starts_with(')') && n != "and" {
                out.push(n.to_string());
            }
        }
    };
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((link, after)) = after.split_once("]]") else {
            break;
        };
        plain.push_str(before);
        flush(&mut plain, &mut out);
        let target = link.split(['|', '#']).next().unwrap_or(link).trim();
        if !target.is_empty() {
            out.push(target.to_string());
        }
        rest = after;
    }
    plain.push_str(rest);
    flush(&mut plain, &mut out);
    out
}

/// What a `tells::` line gives away: the claims it links, or its own words when it says more than that.
fn tells(value: &str) -> Vec<Tells> {
    let mut found = Vec::new();
    let mut rest = value;
    while let Some(after) = rest.trim_start_matches([' ', ',']).strip_prefix("[[") {
        let Some((link, after)) = after.split_once("]]") else {
            break;
        };
        let target = link.split('|').next().unwrap_or(link).trim().to_string();
        let after = after.trim_start();
        let (word, after) = match after.strip_prefix('(').and_then(|a| a.split_once(')')) {
            Some((word, after)) => (Some(word.trim().to_lowercase()), after),
            None => (None, after),
        };
        found.push(Tells::Link(target, word));
        rest = after;
    }
    if rest.trim_matches([' ', ',']).is_empty() {
        return found;
    }
    vec![Tells::Words(plain_links(value))]
}

/// `- [[#Heading|What is chosen]]` or `- What is chosen → [[#Heading]]`.
fn way(stem: &str, line: &str, talks: impl Fn(&str) -> bool) -> Option<Way> {
    let item = ["- ", "* ", "+ "].iter().find_map(|b| line.strip_prefix(b))?;
    let link = wikilinks_whole(item).into_iter().next()?;
    let (target, shown) = match link.split_once('|') {
        Some((target, shown)) => (target.trim(), Some(shown.trim())),
        None => (link.trim(), None),
    };
    let (note, heading) = target.split_once('#').unwrap_or((target, ""));
    // `[[#Part#Smaller part]]` leads to the smaller one.
    let heading = heading.rsplit('#').next().unwrap_or(heading).trim();
    let to = if note.is_empty() || note.eq_ignore_ascii_case(stem) {
        if heading.is_empty() || heading.starts_with('^') {
            return None;
        }
        To::Part(heading.to_string())
    } else if talks(note) {
        To::Note(note.to_string())
    } else {
        return None;
    };
    let (before, after) = item.split_once(&format!("[[{link}]]"))?;
    let words = format!("{} {}", before.trim(), after.trim());
    let words = words.trim().trim_matches(['→', '>', '-', '=', ':', ' ']);
    let label = match (words.is_empty(), shown) {
        (false, _) => plain_links(words),
        (true, Some(shown)) => shown.to_string(),
        (true, None) if heading.is_empty() => note.to_string(),
        (true, None) => heading.to_string(),
    };
    Some(Way { line: 0, label, to })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(line: &str) -> Say {
        speech(line).unwrap_or_else(|| panic!("nobody speaks in {line}"))
    }

    #[test]
    fn a_line_is_a_name_in_bold_and_what_they_say() {
        for line in [
            "**[[Tobias Quill|Tobias]]:** Sit *down*.",
            "**Tobias Quill**: Sit *down*.",
        ] {
            let s = said(line);
            assert_eq!((s.who.as_str(), s.text.as_str()), ("Tobias Quill", "Sit *down*."));
            assert!(!s.quiet && s.to.is_empty());
        }
        for not in [
            "**Loud** words",
            "**Careful** (now) he says",
            "Tobias: Sit",
            "** **: x",
        ] {
            assert!(speech(not).is_none(), "{not}");
        }
    }

    #[test]
    fn an_underlined_heading_is_a_part() {
        let body = "**Wren:** Hello.\n---\n\nThe cellar\n---\n**Hob:** Quiet.\n";
        let script = read("Talk", body, |_| false);
        let parts: Vec<_> = (script.parts.iter()).map(|p| (p.name.as_str(), p.line)).collect();
        assert_eq!(parts, [(START, 0), ("The cellar", 4)]);
        assert!(matches!(&script.parts[1].steps[..], [Step::Say(_)]));
    }

    #[test]
    fn the_brackets_say_who_it_is_for() {
        let s = said("**Tobias** (quietly to [[Linnet Quill]] and Wren, overheard by the cook, Hob): Now.");
        assert_eq!(s.to, ["Linnet Quill", "Wren"]);
        assert_eq!(s.overheard, ["the cook", "Hob"]);
        assert!(s.quiet);
        let s = said("**Tobias (to Linnet):** Now.");
        assert_eq!((s.to, s.quiet), (vec!["Linnet".to_string()], false));
        let s = said("**Tobias** (angrily, to Linnet): Now.");
        assert_eq!((s.to, s.quiet), (vec!["Linnet".to_string()], false));
        let s = said("**Tobias** (leaning to one side): Now.");
        assert_eq!(
            (s.to.len(), s.quiet, s.how.as_str()),
            (0, false, "leaning to one side")
        );
        assert!(said("**Tobias** (whispers): Now.").quiet);
    }

    #[test]
    fn tells_links_claims_or_says_it_in_words() {
        let link = |t: &str, w: Option<&str>| Tells::Link(t.into(), w.map(Into::into));
        assert_eq!(
            tells("[[The Drowning#^rotten]] (lie), [[The Drowning#^opened|it]]"),
            [
                link("The Drowning#^rotten", Some("lie")),
                link("The Drowning#^opened", None)
            ]
        );
        assert_eq!(
            tells("[[Tobias Quill|Tobias]] wants the books gone"),
            [Tells::Words("Tobias wants the books gone".into())]
        );
    }

    #[test]
    fn parts_ways_and_what_is_neither() {
        let body = "\n# Supper\n\nIntro.\n\n## One\n\n**A:** Hello\nthere.\n\nHe sits.\n\n%% **A:** cut %%\n\
                    - [[#Two: the end|Go on]]\n- Stay → [[Supper#One]]\n- [[Next Day]]\n- [[A]] has a hat\n\n\
                    ## Two the end\n\nQuiet.\n\n## Notes\n\nNot a part.\n\n```\n**A:** code\n```\n";
        let s = read("Supper", body, |n| n == "Next Day");
        let names: Vec<_> = s.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["One", "Two the end"]);
        let one = &s.parts[0];
        let ways: Vec<_> = one.ways.iter().map(|w| (w.label.as_str(), &w.to)).collect();
        assert_eq!(
            ways,
            [
                ("Go on", &To::Part("Two: the end".into())),
                ("Stay", &To::Part("One".into())),
                ("Next Day", &To::Note("Next Day".into())),
            ]
        );
        let [Step::Say(say), Step::Text(sits), Step::Text(hat)] = &one.steps[..] else {
            panic!("{:?}", one.steps)
        };
        assert_eq!(say.text, "Hello\nthere.");
        assert_eq!((sits.as_str(), hat.as_str()), ("He sits.", "- A has a hat"));
    }

    #[test]
    fn a_conversation_needs_no_headings() {
        let s = read("Chat", "**A:** Hi.\n\n**B:** Hi.\n", |_| false);
        assert_eq!((s.parts.len(), s.parts[0].name.as_str()), (1, START));
        let s = read("Chat", "# Chat\n\n## Opening\n\n## Notes\n", |_| false);
        assert_eq!(
            (s.parts.len(), s.parts[0].name.as_str(), s.parts[0].end),
            (1, "Opening", 4)
        );
        let s = read("Chat", "tells:: nothing yet\n\n**A:** Hi.\n", |_| false);
        assert_eq!(s.lost.len(), 1);
    }
}
