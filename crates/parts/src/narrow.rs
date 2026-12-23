//! The box that narrows a panel to some of its notes.

use lorewright_core::query::{self, Expr};
use lorewright_core::{Note, Schema};
use lorewright_panel::{Node, input};

/// What is in the box: words to look for, or a query. It narrows as one types.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Narrow {
    text: String,
    /// It is being typed, so what is wrong with it may yet be put right.
    typing: bool,
}

/// Whether words are a query rather than something to look for.
fn is_query(s: &str) -> bool {
    s.contains(['=', '<', '>', '&', '|', '!', '(']) || s.contains(" contains ") || s.contains(" in [")
}

impl Narrow {
    pub fn new(text: impl Into<String>) -> Narrow {
        Narrow {
            text: text.into(),
            typing: false,
        }
    }

    /// Take what the box sends. False: it is what was there.
    pub fn typed(&mut self, text: String, done: bool) -> bool {
        let new = text != self.text;
        (self.text, self.typing) = (text, !done);
        new
    }

    pub fn text(&self) -> &str {
        self.text.trim()
    }

    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }

    fn read(&self) -> Option<Result<Expr, String>> {
        is_query(self.text()).then(|| query::parse(self.text()))
    }

    /// Why a query isn't one.
    pub fn wrong(&self) -> Option<String> {
        self.read()?.err()
    }

    /// The query as it is written, when it is one that can be read.
    pub fn query(&self) -> Option<&str> {
        self.read()?.ok().map(|_| self.text())
    }

    /// Whether each note fits, given what is shown of it. A query that can't be read narrows nothing.
    pub fn fits<'a>(
        &self,
        schema: Option<&'a Schema>,
    ) -> impl Fn(&Note, &dyn Fn() -> Vec<String>) -> bool + use<'a> {
        let ask = self.read();
        let words: Vec<String> = match ask {
            Some(_) => Vec::new(),
            None => self.text().split_whitespace().map(str::to_lowercase).collect(),
        };
        let ask = ask.and_then(Result::ok);
        move |note, shown| {
            if let Some(q) = &ask {
                return query::matches(q, note, schema);
            }
            if words.is_empty() {
                return true;
            }
            let shown = shown().join("\n").to_lowercase();
            words.iter().all(|w| shown.contains(w))
        }
    }

    /// The box. `such_as` is a query that makes sense in this panel.
    pub fn view(&self, key: &str, such_as: &str) -> Node {
        let wrong = self.wrong();
        let (now, later) = if self.typing { (None, wrong) } else { (wrong, None) };
        input(key, &self.text)
            .prop("mode", "search")
            .prop("live", true)
            .prop("clear", true)
            .prop("placeholder", format!("Narrow: words, or a query like {such_as}"))
            .prop("min-width", 160)
            .maybe("error", now)
            .maybe("tip", later)
            .small()
            .grow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_words_or_a_query() {
        let note = Note::parse("Edda.md".into(), "---\nage: 41\n---\n");
        let fits = |n: &str| Narrow::new(n).fits(None)(&note, &|| vec!["Edda Vey".into(), "Reeve".into()]);
        assert!(fits("") && fits("vey REEVE") && fits("age > 40"));
        assert!(!fits("vey smith") && !fits("age > 50"));
        assert!(fits("age >"), "half a query narrows nothing");
        assert_eq!(Narrow::new("vey").query(), None);
        assert_eq!(Narrow::new("age > 40").query(), Some("age > 40"));
    }

    #[test]
    fn says_what_is_wrong_once_it_is_done() {
        let mut n = Narrow::default();
        assert!(n.typed("age >".into(), false));
        assert!(n.view("q", "a == b").props.get("error").is_none());
        assert!(!n.typed("age >".into(), true));
        assert!(n.view("q", "a == b").props.get("error").is_some());
    }
}
