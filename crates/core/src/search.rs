//! Search inside notes: every line holding all the words asked for, like Obsidian's Ctrl Shift F.
//!
//! Words match anywhere in a line, ignoring case; `"two words"` in quotes must appear together.
//! Lines in the frontmatter count too, so `province: ashen` finds notes by a field's value.

use crate::Vault;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Index into `vault.notes`.
    pub note: usize,
    /// 1-based line in the note's file (frontmatter included).
    pub line: usize,
    /// The line, trimmed, and cut to about `WIDTH` characters around the first match.
    pub text: String,
}

const WIDTH: usize = 140;

/// The words of a query, lowercased: plain words, and quoted phrases kept whole.
pub fn terms(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = query.trim();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('"') {
            let (phrase, after) = r.split_once('"').unwrap_or((r, ""));
            if !phrase.trim().is_empty() {
                out.push(phrase.trim().to_lowercase());
            }
            rest = after.trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            out.push(rest[..end].to_lowercase());
            rest = rest[end..].trim_start();
        }
    }
    out
}

/// Every line, in vault order, that holds all of `query`'s terms. Stops after `limit` hits.
pub fn search(vault: &Vault, query: &str, limit: usize) -> Vec<Hit> {
    let terms = terms(query);
    if terms.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (i, n) in vault.notes.iter().enumerate() {
        let Ok(text) = std::fs::read_to_string(vault.docs.join(&n.rel)) else {
            continue;
        };
        for (k, line) in text.lines().enumerate() {
            let low = line.to_lowercase();
            if terms.iter().all(|t| low.contains(t.as_str())) {
                let at = low.find(terms[0].as_str()).unwrap_or(0);
                hits.push(Hit {
                    note: i,
                    line: k + 1,
                    text: snippet(line, at),
                });
                if hits.len() >= limit {
                    return hits;
                }
            }
        }
    }
    hits
}

/// `line` trimmed and cut to about WIDTH characters, keeping byte offset `at` in view.
fn snippet(line: &str, at: usize) -> String {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let pos = chars.iter().position(|(b, _)| *b >= at).unwrap_or(0);
    if chars.len() <= WIDTH {
        return line.trim().to_string();
    }
    let start = pos.saturating_sub(WIDTH / 3);
    let end = (start + WIDTH).min(chars.len());
    let start = end.saturating_sub(WIDTH);
    let mut s: String = chars[start..end].iter().map(|(_, c)| c).collect();
    s = s.trim().to_string();
    if start > 0 {
        s.insert(0, '…');
    }
    if end < chars.len() {
        s.push('…');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_keep_quoted_phrases() {
        assert_eq!(
            terms(r#"Lion "ashen plains"  gate"#),
            vec!["lion", "ashen plains", "gate"]
        );
        assert_eq!(terms("  "), Vec::<String>::new());
    }

    #[test]
    fn finds_lines_with_every_word() {
        let root = std::env::temp_dir().join(format!("lw-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/A.md"),
            "---\nprovince: \"[[Ashen Plains]]\"\n---\n# A\nThe old gate of the Ashen Plains.\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/B.md"), "# B\nA gate.\n").unwrap();
        let v = Vault::open(&root).unwrap();
        let a = v.index_of("A.md").unwrap();
        let hits = search(&v, "ashen gate", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].note, hits[0].line), (a, 5));
        let hits = search(&v, "province: ashen", 10);
        assert_eq!((hits[0].note, hits[0].line), (a, 2));
        assert_eq!(search(&v, "gate", 1).len(), 1);
        let long = format!("{} needle {}", "x".repeat(300), "y".repeat(300));
        let s = snippet(&long, 301);
        assert!(
            s.contains("needle") && s.starts_with('…') && s.ends_with('…'),
            "{s}"
        );
    }
}
