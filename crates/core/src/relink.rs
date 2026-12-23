//! Mending links that lead nowhere, in one note: lead them to another note or heading, take them off,
//! or write the note they ask for.

use crate::fm::{self, list_items};
use crate::mdlink::{self, MdLink};
use crate::note::folded;
use crate::ops::{Ops, Wikilink, each_link};

/// Where a link leads as it is written: `Name`, `Folder/Name`, `Name#Heading`, `#Heading`.
struct Place<'t> {
    name: &'t str,
    heading: Option<&'t str>,
}

impl<'t> Place<'t> {
    fn read(link: &'t str) -> Place<'t> {
        match link.split_once('#') {
            Some((name, heading)) => Place {
                name: name.trim(),
                heading: Some(heading.trim()),
            },
            None => Place {
                name: link.trim(),
                heading: None,
            },
        }
    }

    /// Without a heading here, a link to any part of the note is one to it.
    fn heading_is(&self, anchor: Option<&str>) -> bool {
        let last = |a: &str| folded(a.rsplit('#').next().unwrap_or(a).trim());
        self.heading
            .is_none_or(|h| anchor.is_some_and(|a| last(a) == folded(h)))
    }

    fn is_wiki(&self, l: &Wikilink) -> bool {
        folded(l.target) == folded(self.name) && self.heading_is(l.anchor.strip_prefix('#'))
    }

    fn is_md(&self, l: &MdLink) -> bool {
        let written = match self.name.contains('/') {
            true => mdlink::without_md(&l.path),
            false => &l.name,
        };
        folded(written) == folded(self.name) && self.heading_is(l.anchor.as_deref())
    }
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Whether the words of a link to `old` can stay when it leads to `new`: they are another way to write
/// the name (`Harrow Mouth`), or a longer or shorter form of it (`Tidewarden`), and not a misspelling.
fn reads_well(old: &str, new: &str) -> bool {
    let plain = |s: &str| -> String { folded(s).chars().filter(|c| c.is_alphanumeric()).collect() };
    let (old, new) = (plain(old), plain(new));
    old.starts_with(&new) || new.starts_with(&old)
}

impl Ops<'_> {
    /// In one note, lead every link written `old` to `new`: a name or path, with its `#Heading` if the
    /// heading is what's wrong. Its fields keep two-way links in step. A link's own words stay, and one
    /// without any keeps the old name as its words unless that was a misspelling.
    pub fn relink(&mut self, name: &str, old: &str, new: &str) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let before = self.text(&rel)?;
        let (from, to) = (Place::read(old), Place::read(new));
        let other_note = folded(from.name) != folded(to.name);
        let words = (other_note && reads_well(last(from.name), last(to.name)))
            .then(|| last(from.name))
            .filter(|w| *w != to.name);
        let target = match to.name {
            "" => rel.clone(),
            to => self.resolve(to)?,
        };
        let written = |l: &Wikilink, words: Option<&str>, row: bool| {
            let anchor = to.heading.map_or(l.anchor.to_string(), |h| format!("#{h}"));
            let shown = match words {
                Some(w) if l.shown.is_empty() && l.bang.is_empty() => {
                    format!("{}|{w}", if row { "\\" } else { "" })
                }
                _ => l.shown.to_string(),
            };
            format!("{}[[{}{anchor}{shown}]]", l.bang, to.name)
        };

        // Whole links in fields first: these may be one side of a two-way link.
        let note = self.note(&rel)?;
        for (field, raw) in &note.meta {
            if fm::is_structured(raw) {
                continue;
            }
            let items = list_items(raw);
            let led: Vec<String> = items
                .iter()
                .map(|item| {
                    each_link(item, |l| match from.is_wiki(l) && l.whole == item.trim() {
                        true => written(l, None, false),
                        false => l.whole.to_string(),
                    })
                })
                .collect();
            if led == items {
                continue;
            }
            match fm::is_list(raw) {
                true => self.set_list(&rel, field, led)?,
                false => self.set(&rel, field, led)?,
            }
        }

        let text = self.text(&rel)?;
        let body = text.len() - crate::note::split_frontmatter(&text).1.len();
        let out = each_link(&text, |l| {
            if !from.is_wiki(l) {
                return l.whole.to_string();
            }
            let row = mdlink::in_table(&text, &(l.at..l.at + l.whole.len()));
            written(l, words.filter(|_| l.at >= body), row)
        });
        let out = mdlink::led_anew(&out, |l| {
            let path = || {
                let path = mdlink::between(&rel, &target);
                match mdlink::without_md(&l.path).len() < l.path.len() {
                    true => path,
                    false => mdlink::without_md(&path).to_string(),
                }
            };
            from.is_md(l)
                .then(|| (other_note.then(path), to.heading.map(str::to_string)))
        });
        self.put(&rel, out)?;
        if self.text(&rel)? == before {
            return Err(gone(&rel, old));
        }
        self.log
            .push(format!("{}: [[{old}]] now leads to [[{new}]]", Self::stem(&rel)));
        Ok(())
    }

    /// Take the links written `old` out of a note's text, leaving the words they showed.
    pub fn unlink(&mut self, name: &str, old: &str) -> Result<(), String> {
        let rel = self.resolve(name)?;
        let text = self.text(&rel)?;
        let from = Place::read(old);
        let at = text.len() - crate::note::split_frontmatter(&text).1.len();
        let out = each_link(&text, |l| {
            if l.at < at || !from.is_wiki(l) {
                return l.whole.to_string();
            }
            let shown = l.shown.trim_start_matches('\\').trim_start_matches('|');
            match (shown, last(l.target)) {
                ("", "") => l.anchor.trim_start_matches('#').to_string(),
                ("", name) => name.to_string(),
                (words, _) => words.to_string(),
            }
        });
        let out = mdlink::unlinked(&out, |l| from.is_md(l));
        if out == text {
            return Err(gone(&rel, old));
        }
        self.put(&rel, out)?;
        self.log
            .push(format!("{}: the link to {old} taken off", Self::stem(&rel)));
        Ok(())
    }

    /// Write the note `new` that `from` links to, as a `trait_`: it lives where its kind does and starts
    /// with what `from` says of it.
    pub fn write_linked(&mut self, from: &str, trait_: &str, new: &str) -> Result<String, String> {
        if self.schema().is_some_and(|s| !s.traits.contains_key(trait_)) {
            return Err(format!("this vault has no trait '{trait_}'"));
        }
        let rel = self.resolve(from)?;
        let made = self.create_from(&[trait_.to_string()], new, "", Vec::new(), Some(&rel))?;
        let note = self.note(&rel)?;
        for (field, raw) in &note.meta {
            for item in list_items(raw) {
                if crate::note::links(&item).iter().any(|t| folded(t) == folded(new)) {
                    self.link_inverse(&note, field, &item)?;
                }
            }
        }
        Ok(made)
    }
}

fn gone(rel: &str, old: &str) -> String {
    let note = crate::note::stem_of(rel);
    format!("{note} has no link to '{old}' that can be changed")
}

#[cfg(test)]
mod tests {
    use crate::{Vault, ops::Ops};

    /// The note `A.md` holding `text`, beside a few others, after `f`.
    fn after(text: &str, f: impl Fn(&mut Ops) -> Result<(), String>) -> Result<String, String> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("Places")).unwrap();
        for (rel, text) in [
            ("A.md", text),
            ("Places/Harrowmouth.md", "## Second part: why?\n"),
            ("Tidewardens.md", ""),
        ] {
            std::fs::write(dir.path().join(rel), text).unwrap();
        }
        let v = Vault::open(dir.path()).unwrap();
        let mut ops = Ops::new(&v, None, "t");
        f(&mut ops)?;
        ops.text("A.md")
    }

    #[test]
    fn links_lead_elsewhere_and_keep_their_words() {
        let to = |text: &str, old: &str, new: &str| after(text, |o| o.relink("A", old, new)).unwrap();
        let harrow = |text: &str| to(text, "Harrow Mouth", "Harrowmouth");
        assert_eq!(harrow("[[Harrow Mouth]]"), "[[Harrowmouth|Harrow Mouth]]");
        assert_eq!(
            harrow("[[harrow mouth#Quay|the quay]]"),
            "[[Harrowmouth#Quay|the quay]]"
        );
        assert_eq!(harrow("![[Harrow Mouth]]"), "![[Harrowmouth]]");
        assert_eq!(
            harrow("| [[Harrow Mouth]] | x |"),
            "| [[Harrowmouth\\|Harrow Mouth]] | x |"
        );
        assert_eq!(
            harrow("`[[Harrow Mouth]]` [it](Harrow%20Mouth.md#quay) [[Other]]\n[[Harrow Mouth|h]]"),
            "`[[Harrow Mouth]]` [it](Places/Harrowmouth.md#quay) [[Other]]\n[[Harrowmouth|h]]"
        );
        // A slip isn't kept; a shorter form is.
        assert_eq!(
            to("[[Harowmouth]]", "Harowmouth", "Harrowmouth"),
            "[[Harrowmouth]]"
        );
        assert_eq!(
            to("A [[Tidewarden]].", "Tidewarden", "Tidewardens"),
            "A [[Tidewardens|Tidewarden]]."
        );
        // A path that is wrong, and only that one.
        assert_eq!(
            to(
                "[a](Old/Harrowmouth.md) [b](Places/Harrowmouth.md)",
                "Old/Harrowmouth",
                "Harrowmouth"
            ),
            "[a](Places/Harrowmouth.md) [b](Places/Harrowmouth.md)"
        );
    }

    #[test]
    fn links_lead_to_another_heading() {
        let to = |text: &str| {
            let (old, new) = ("Harrowmouth#Secnd part", "Harrowmouth#Second part: why?");
            after(text, |o| o.relink("A", old, new)).unwrap()
        };
        assert_eq!(
            to("[[Harrowmouth#Secnd part]] [[Harrowmouth#Other]]"),
            "[[Harrowmouth#Second part: why?]] [[Harrowmouth#Other]]"
        );
        let md = after(
            "[a](Places/Harrowmouth.md#secnd \"t\") [b](Places/Harrowmouth.md)",
            |o| o.relink("A", "Harrowmouth#secnd", "Harrowmouth#Second part: why?"),
        );
        assert_eq!(
            md.unwrap(),
            "[a](Places/Harrowmouth.md#second-part-why \"t\") [b](Places/Harrowmouth.md)"
        );
        let here = after("[[#Hre]]\n## Here", |o| o.relink("A", "#Hre", "#Here"));
        assert_eq!(here.unwrap(), "[[#Here]]\n## Here");
    }

    #[test]
    fn fields_are_led_too() {
        let text = "---\nnear: \"[[Harrow Mouth]]\"\nsees:\n  - \"[[Gone]]\"\n  - \"[[Harrow Mouth]]\"\nnote: by [[Harrow Mouth]]\n---\nx";
        assert_eq!(
            after(text, |o| o.relink("A", "Harrow Mouth", "Harrowmouth")).unwrap(),
            text.replace("Harrow Mouth", "Harrowmouth")
        );
    }

    #[test]
    fn a_change_is_shown_by_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("A.md"), "one\ntwo [[B]]\n").unwrap();
        std::fs::write(dir.path().join("B.md"), "# B\nx\n").unwrap();
        let v = Vault::open(dir.path()).unwrap();
        let mut ops = Ops::new(&v, None, "t");
        ops.rename("B", "C", false).unwrap();
        let shown = ops.into_change().shown();
        let line = |on: bool, s: &str| (on, s.to_string());
        assert_eq!(shown.len(), 2);
        assert_eq!(
            shown[0].lines,
            [line(false, "two [[B]]"), line(true, "two [[C]]")]
        );
        assert_eq!(
            (shown[1].rel.as_str(), shown[1].to.as_deref()),
            ("B.md", Some("C.md"))
        );
        assert_eq!(shown[1].lines, [line(false, "# B"), line(true, "# C")]);
        assert!(!shown[1].gone && !shown[1].new);
    }

    #[test]
    fn links_come_off_and_leave_their_words() {
        let off = |text: &str| after(text, |o| o.unlink("A", "Gone"));
        assert_eq!(
            off("[[Gone]], [[x/Gone]], [[Gone|her]], [him](Gone.md), `[[Gone]]`").unwrap(),
            "Gone, [[x/Gone]], her, him, `[[Gone]]`"
        );
        assert!(off("Nothing here").unwrap_err().contains("no link to 'Gone'"));
    }
}
