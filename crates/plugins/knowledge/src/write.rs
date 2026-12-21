//! Writing claims into a note's body: a new callout at the end (the Claims panel's Add), or the
//! selected text turned into one (the right-click actions). Pure text in, text out.

use std::ops::Range;

/// What "Add" writes: a claim that's false, a secret truth, or a question left open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewClaim {
    False,
    Secret,
    Open,
}

impl NewClaim {
    /// The callout's head and its lines after the title.
    pub fn callout(self) -> (&'static str, &'static str) {
        match self {
            NewClaim::False => ("claim", "> truth:: false\n"),
            NewClaim::Secret => ("truth", ""),
            NewClaim::Open => ("claim", "> truth:: open\n"),
        }
    }
}

/// A block id from a claim's first words: `The well is poisoned` -> `well-is-poisoned`,
/// made unique within `body`.
pub fn block_id(title: &str, body: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .filter(|w| !matches!(w.as_str(), "the" | "a" | "an"))
        .take(4)
        .collect();
    let base = if words.is_empty() {
        "claim".to_string()
    } else {
        words.join("-")
    };
    let taken = |id: &str| body.contains(&format!("^{id}"));
    let mut id = base.clone();
    let mut n = 2;
    while taken(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// `body` with the new callout at its end.
pub fn with_claim(body: &str, kind: NewClaim, title: &str) -> String {
    let (head, rest) = kind.callout();
    let id = block_id(title, body);
    let mut out = body.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&format!("> [!{head}] {title} ^{id}\n{rest}"));
    out
}

/// `body` with the text in `sel` (byte offsets) turned into a claim callout of `kind`. The
/// selection's first words are its title and the whole selection its text. Text before or after it
/// on the same lines stays where it is, as paragraphs of their own.
pub fn wrap_selection(body: &str, sel: Range<usize>, kind: NewClaim) -> Result<String, String> {
    if sel.start > sel.end
        || sel.end > body.len()
        || !body.is_char_boundary(sel.start)
        || !body.is_char_boundary(sel.end)
    {
        return Err("the selection isn't in the note any more".into());
    }
    let picked = body[sel.clone()].trim();
    if picked.is_empty() {
        return Err("select the words that are claimed first".into());
    }
    let line_start = body[..sel.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = body[sel.end..].find('\n').map_or(body.len(), |i| sel.end + i);
    if body[line_start..line_end]
        .lines()
        .any(|l| l.trim_start().starts_with('>'))
    {
        return Err("the selection is already in a callout or quote".into());
    }
    let words: Vec<&str> = picked.split_whitespace().collect();
    let title = if words.len() <= 8 {
        words.join(" ")
    } else {
        format!("{}…", words[..8].join(" "))
    };
    let title = title.trim_end_matches(['.', ',', ';', ':']).to_string();
    let (head, rest) = kind.callout();
    let id = block_id(&title, body);
    let mut callout = format!("> [!{head}] {title} ^{id}\n{rest}");
    for l in picked.lines() {
        callout.push_str(if l.trim().is_empty() { ">" } else { "> " });
        callout.push_str(l.trim_end());
        callout.push('\n');
    }
    let before = body[line_start..sel.start].trim_end();
    let after = body[sel.end..line_end].trim_start();
    let mut mid = String::new();
    if !before.is_empty() {
        mid.push_str(before);
        mid.push_str("\n\n");
    }
    mid.push_str(callout.trim_end());
    if !after.is_empty() {
        mid.push_str("\n\n");
        mid.push_str(after);
    }
    // A blank line between the callout and the lines round it, so it stays one callout.
    let head_text = &body[..line_start];
    let tail_text = &body[line_end..];
    let mut out = head_text.to_string();
    if !head_text.is_empty() && !head_text.ends_with("\n\n") {
        out.push('\n');
    }
    out.push_str(&mid);
    let rest = tail_text.trim_start_matches('\n');
    if rest.trim().is_empty() {
        out.push('\n');
    } else {
        out.push_str("\n\n");
        out.push_str(rest);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_claims_get_their_own_ids() {
        assert_eq!(block_id("The well is poisoned!", ""), "well-is-poisoned");
        assert_eq!(
            block_id("The well is poisoned", "x ^well-is-poisoned"),
            "well-is-poisoned-2"
        );
        assert_eq!(block_id("??", ""), "claim");
        assert_eq!(
            with_claim("Text.\n", NewClaim::False, "She drowned"),
            "Text.\n\n> [!claim] She drowned ^she-drowned\n> truth:: false\n"
        );
        assert_eq!(
            with_claim("", NewClaim::Secret, "He lives"),
            "> [!truth] He lives ^he-lives\n"
        );
    }

    fn sel(body: &str, words: &str) -> Range<usize> {
        let i = body.find(words).unwrap();
        i..i + words.len()
    }

    #[test]
    fn a_whole_paragraph_becomes_the_callout() {
        let body = "Intro.\n\nThe reeve drowned by accident.\n\nAfter.\n";
        let out = wrap_selection(body, sel(body, "The reeve drowned by accident."), NewClaim::False).unwrap();
        assert_eq!(
            out,
            "Intro.\n\n> [!claim] The reeve drowned by accident ^reeve-drowned-by-accident\n> truth:: false\n> The reeve drowned by accident.\n\nAfter.\n"
        );
    }

    #[test]
    fn a_sentence_inside_a_paragraph_splits_it() {
        let body = "He came home. The well was poisoned. Nobody knew.";
        let out = wrap_selection(body, sel(body, "The well was poisoned."), NewClaim::Secret).unwrap();
        assert_eq!(
            out,
            "He came home.\n\n> [!truth] The well was poisoned ^well-was-poisoned\n> The well was poisoned.\n\nNobody knew.\n"
        );
    }

    #[test]
    fn long_selections_get_a_short_title_and_quotes_are_refused() {
        let body = "One two three four five six seven eight nine ten.";
        let out = wrap_selection(body, 0..body.len(), NewClaim::Open).unwrap();
        assert!(
            out.starts_with(
                "> [!claim] One two three four five six seven eight… ^one-two-three-four\n> truth:: open\n"
            ),
            "{out}"
        );
        assert!(wrap_selection("> [!note] x\n> quoted", 14..20, NewClaim::False).is_err());
        assert!(wrap_selection("abc", 1..1, NewClaim::False).is_err());
    }
}
