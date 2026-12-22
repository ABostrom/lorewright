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
                out.push(fold(phrase.trim()).0);
            }
            rest = after.trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            out.push(fold(&rest[..end]).0);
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
        // Not `std::fs`: a packaged plugin can't open a note at the top of a vault with no `docs/`.
        let Some(text) = vault.read_file(&n.rel) else {
            continue;
        };
        for (k, line) in text.lines().enumerate() {
            let (low, from) = fold(line);
            if terms.iter().all(|t| low.contains(t.as_str())) {
                let at = low.find(terms[0].as_str()).map_or(0, |b| from[b]);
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

/// `s` lowercased without apostrophes, so "doesnt" finds "doesn't" and "lions" finds "Lion's";
/// with, for each byte of the result, the byte in `s` it came from.
pub(crate) fn fold(s: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(s.len());
    let mut from = Vec::with_capacity(s.len());
    for (b, c) in s.char_indices() {
        if matches!(c, '\'' | '’' | '‘' | 'ʼ') {
            continue;
        }
        for l in c.to_lowercase() {
            let before = out.len();
            out.push(l);
            from.extend(std::iter::repeat_n(b, out.len() - before));
        }
    }
    (out, from)
}

/// `line` trimmed and cut to about WIDTH characters, keeping byte offset `at` in view.
pub(crate) fn snippet(line: &str, at: usize) -> String {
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

/// A snippet as words to read rather than markdown: links show their words (`[[A|b]]` is "b"),
/// table cells are parted by " · ", and bold, italics, list marks and quote marks are dropped. For
/// showing a hit; the hit's own text stays as written, for matching.
pub fn readable(text: &str) -> String {
    let mut s = text.trim().to_string();
    // A table row: its cells, parted.
    if s.trim_start_matches('…').trim_start().starts_with('|') || s.matches('|').count() >= 2 {
        let cells: Vec<String> = split_cells(&s)
            .into_iter()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty() && !c.chars().all(|ch| matches!(ch, '-' | ':' | '…')))
            .collect();
        if !cells.is_empty() {
            s = cells.join(" · ");
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(open) = rest.find("[[") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        match after.find("]]") {
            Some(close) => {
                let inner = &after[..close];
                let shown = inner.split_once('|').map_or(inner, |(_, b)| b);
                out.push_str(shown.split('#').next().unwrap_or(shown));
                rest = &after[close + 2..];
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    let out = out.replace("**", "").replace("__", "");
    let t = out.trim_start();
    let t = t
        .strip_prefix("> ")
        .or_else(|| t.strip_prefix("- "))
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    t.trim().to_string()
}

/// A table row's cells. A `|` inside `[[...]]` (display text) doesn't part cells.
fn split_cells(row: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    let b = row.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if b[k..].starts_with(b"[[") {
            depth += 1;
            k += 2;
            continue;
        }
        if b[k..].starts_with(b"]]") {
            depth = depth.saturating_sub(1);
            k += 2;
            continue;
        }
        if b[k] == b'|' && depth == 0 && (k == 0 || b[k - 1] != b'\\') {
            cells.push(&row[start..k]);
            start = k + 1;
        }
        k += 1;
    }
    cells.push(&row[start..]);
    cells
}

/// A place where a note is named in plain text but not linked: Obsidian's "unlinked mentions".
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub hit: Hit,
    /// The words as written there (the note's name or one of its aliases, in that line's case).
    pub said: String,
}

/// The note's name and aliases, longest first, skipping any too short to mean anything alone.
pub(crate) fn names_of(vault: &Vault, i: usize) -> Vec<String> {
    let n = &vault.notes[i];
    let mut names = vec![n.stem.clone()];
    if let Some(a) = n.field("aliases") {
        for item in a
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split([',', '\n'])
        {
            let item = item
                .trim()
                .trim_start_matches("- ")
                .trim()
                .trim_matches(['"', '\''])
                .trim();
            if !item.is_empty() && !names.iter().any(|x: &String| x.eq_ignore_ascii_case(item)) {
                names.push(item.to_string());
            }
        }
    }
    names.retain(|s| s.chars().count() >= 3);
    names.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    names
}

/// Every note's names (name and aliases, as [`names_of`] gives them) with their lower-case forms,
/// read once so a pass over many notes doesn't re-read them for each.
pub struct AllNames(Vec<Vec<(String, String)>>);

impl AllNames {
    pub fn of(vault: &Vault) -> Self {
        AllNames(
            (0..vault.notes.len())
                .map(|j| {
                    names_of(vault, j)
                        .into_iter()
                        .map(|n| {
                            let low = n.to_lowercase();
                            (n, low)
                        })
                        .collect()
                })
                .collect(),
        )
    }

    /// Other notes' names and aliases that hold one of note `i`'s names as a whole word: "Vel"
    /// inside "Vel Harrow", "2026-09-21" inside "2026-09-21 Design sync". Words that say the
    /// longer name are about that note, not this one.
    pub fn longer(&self, i: usize) -> Vec<String> {
        let ours = &self.0[i];
        let mut words: Option<Vec<regex::Regex>> = None;
        let mut out: Vec<String> = Vec::new();
        for (j, theirs) in self.0.iter().enumerate() {
            if j == i {
                continue;
            }
            for (other, low) in theirs {
                // Cheap test first: most names hold none of ours at all.
                if !ours
                    .iter()
                    .any(|(_, n)| low.len() > n.len() && low.contains(n.as_str()))
                {
                    continue;
                }
                let words = words.get_or_insert_with(|| {
                    ours.iter()
                        .filter_map(|(n, _)| {
                            regex::Regex::new(&format!(r"(?i)\b{}\b", regex::escape(n))).ok()
                        })
                        .collect()
                });
                if words.iter().any(|w| w.is_match(other))
                    && !ours.iter().any(|(_, n)| n == low)
                    && !out.iter().any(|o| o.eq_ignore_ascii_case(other))
                {
                    out.push(other.clone());
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        out
    }
}

/// Other notes' names and aliases that hold one of note `i`'s names as a whole word (see
/// [`AllNames::longer`]).
pub fn longer_names(vault: &Vault, i: usize) -> Vec<String> {
    AllNames::of(vault).longer(i)
}

/// A pattern for any of `names` as whole words, or None when there are none.
fn any_of(names: &[String]) -> Option<regex::Regex> {
    if names.is_empty() {
        return None;
    }
    let alts: Vec<String> = names.iter().map(|n| regex::escape(n)).collect();
    regex::Regex::new(&format!(r"(?i)\b(?:{})\b", alts.join("|"))).ok()
}

/// `s` with every match of `re` (when there is one) turned into spaces, so positions stay put.
fn blank<'a>(re: Option<&regex::Regex>, s: &'a str) -> std::borrow::Cow<'a, str> {
    match re {
        Some(re) => re.replace_all(s, |c: &regex::Captures| " ".repeat(c[0].len())),
        None => std::borrow::Cow::Borrowed(s),
    }
}

/// Every line of another note's body that names note `i` (or an alias) as a whole word outside any
/// link. One per line; stops after `limit`.
pub fn unlinked_mentions(vault: &Vault, i: usize, limit: usize) -> Vec<Mention> {
    unlinked_mentions_in(vault, &AllNames::of(vault), i, limit)
}

/// As [`unlinked_mentions`], with every note's names read once beforehand ([`AllNames::of`]), for
/// passes over many notes.
pub fn unlinked_mentions_in(vault: &Vault, all: &AllNames, i: usize, limit: usize) -> Vec<Mention> {
    let names = names_of(vault, i);
    if names.is_empty() {
        return Vec::new();
    }
    let alts: Vec<String> = names.iter().map(|n| regex::escape(n)).collect();
    let Ok(re) = regex::Regex::new(&format!(r"(?i)\b(?:{})\b", alts.join("|"))) else {
        return Vec::new();
    };
    let links = regex::Regex::new(r"!?\[\[[^\]]*\]\]|\[[^\]]*\]\([^)]*\)").expect("link pattern");
    let longer = any_of(&all.longer(i));
    let mut out = Vec::new();
    for (j, n) in vault.notes.iter().enumerate() {
        // Most notes never say the name: skip them without going line by line.
        if j == i || !re.is_match(&n.body) {
            continue;
        }
        // The fence of the code we are in, in a quote or not. A link there would only spoil the code.
        let mut fence: Option<&str> = None;
        for (k, line) in n.body.lines().enumerate() {
            let inner = crate::visibility::unquote(line).1.trim_start();
            match fence {
                Some(f) => {
                    fence = Some(f).filter(|f| !inner.starts_with(f));
                    continue;
                }
                None if inner.starts_with("```") || inner.starts_with("~~~") => {
                    fence = Some(&inner[..3]);
                    continue;
                }
                None if line.trim_start().starts_with('#') => continue,
                None => {}
            }
            // Blank out links so a name inside one doesn't count, and other notes' longer names
            // that hold this one ("Vel" in "Vel Harrow").
            let plain = links.replace_all(line, |c: &regex::Captures| " ".repeat(c[0].len()));
            let plain = blank(longer.as_ref(), &plain);
            if let Some(m) = re.find(&plain) {
                out.push(Mention {
                    hit: Hit {
                        note: j,
                        line: n.body_line + k,
                        text: snippet(line, m.start()),
                    },
                    said: line[m.start()..m.end()].to_string(),
                });
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    out
}

/// `line` with its first unlinked `said` made into a link to `target` (`[[target]]`, or
/// `[[target|said]]` when the words differ from the name). None if it isn't there any more.
pub fn link_in_line(line: &str, said: &str, target: &str) -> Option<String> {
    link_in_line_except(line, said, target, &[])
}

/// As [`link_in_line`], skipping `said` where it is part of one of the `longer` names (from
/// [`longer_names`]).
pub fn link_in_line_except(line: &str, said: &str, target: &str, longer: &[String]) -> Option<String> {
    let links = regex::Regex::new(r"!?\[\[[^\]]*\]\]|\[[^\]]*\]\([^)]*\)").expect("link pattern");
    let plain = links.replace_all(line, |c: &regex::Captures| " ".repeat(c[0].len()));
    let longer = any_of(longer);
    let plain = blank(longer.as_ref(), &plain);
    let re = regex::Regex::new(&format!(r"\b{}\b", regex::escape(said))).ok()?;
    let m = re.find(&plain)?;
    let link = if said == target {
        format!("[[{target}]]")
    } else if line.trim_start().starts_with('|') {
        // Inside a table row the display bar has to be escaped.
        format!("[[{target}\\|{said}]]")
    } else {
        format!("[[{target}|{said}]]")
    };
    Some(format!("{}{link}{}", &line[..m.start()], &line[m.end()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A packaged plugin in a vault with no `docs/` has no file for a note at the top, only
    /// Lorewright to ask.
    #[test]
    fn a_note_with_no_file_here_is_searched_too() {
        let gone = std::env::temp_dir().join("lorewright-search-no-such-folder");
        let note = |rel: &str| crate::note::Note::parse(rel.into(), "The opponent waits.\n");
        let mut v = Vault::assemble(
            gone.clone(),
            gone,
            vec![note("One.md"), note("sub/Two.md")],
            vec![],
        );
        assert!(search(&v, "opponent", 10).is_empty());
        v.or_read_from(|rel| Some(format!("{rel}: the opponent moves.")));
        assert_eq!(search(&v, "opponent", 10).len(), 2);
    }

    #[test]
    fn link_in_line_skips_links_and_escapes_tables() {
        assert_eq!(
            link_in_line(
                "see [[Lion's Rest]] and Lion's Rest",
                "Lion's Rest",
                "Lion's Rest"
            )
            .as_deref(),
            Some("see [[Lion's Rest]] and [[Lion's Rest]]")
        );
        assert_eq!(
            link_in_line("| Old Lion | x |", "Old Lion", "Unimus").as_deref(),
            Some("| [[Unimus\\|Old Lion]] | x |")
        );
        assert_eq!(link_in_line("[[Vialux]] only", "Vialux", "Vialux"), None);
    }

    #[test]
    fn mentions_give_the_line_of_the_file() {
        // In memory alone: nothing is read from the disk.
        let mut v = Vault::empty();
        let with = "---\ntitle: Edda\n---\n# Edda\n\n[[Edda]] and Edda left.\n";
        v.put_many([
            ("Edda.md", Some("Text.\n")),
            ("With.md", Some(with)),
            ("Without.md", Some("Saw Edda.\n")),
            ("Empty.md", Some("---\n---\nEdda.\n")),
        ]);
        let said = unlinked_mentions(&v, v.index_of("Edda.md").unwrap(), 10);
        let at: Vec<_> = said
            .iter()
            .map(|m| (v.notes[m.hit.note].stem.as_str(), m.hit.line))
            .collect();
        assert_eq!(at, [("With", 6), ("Without", 1), ("Empty", 3)]);
        assert_eq!(with.lines().nth(5), Some("[[Edda]] and Edda left."));
    }

    #[test]
    fn apostrophes_dont_count() {
        assert_eq!(fold("Lion’s Rest").0, "lions rest");
        let (f, from) = fold("Kamran's DOESN'T");
        assert_eq!(f, "kamrans doesnt");
        assert_eq!(from[f.find("doesnt").unwrap()], "Kamran's ".len());
        assert_eq!(terms("doesn't \"Lion's Rest\""), vec!["doesnt", "lions rest"]);
    }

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

    #[test]
    fn readable_snippets() {
        assert_eq!(readable("| [[Medani]] | ✓ | | ✓ |"), "Medani · ✓ · ✓");
        assert_eq!(readable("|---|:--:|"), "|---|:--:|");
        assert_eq!(
            readable("- **Founded** by [[Unimus - First Emperor|Unimus]] of [[Pyrosia#Past]]"),
            "Founded by Unimus of Pyrosia"
        );
        assert_eq!(readable("> said [[A]]"), "said A");
        assert_eq!(readable("plain words"), "plain words");
    }

    #[test]
    fn unlinked_mentions_skip_links_and_headings() {
        let root = std::env::temp_dir().join(format!("lw-mentions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/Lion's Rest.md"),
            "---\naliases: [The Den City]\n---\n# Lion's Rest\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/B.md"),
            "---\nprovince: Lion's Rest\n---\n# Lion's Rest roads\nThe road to [[Lion's Rest]] is long.\nTraders reach lion's rest by noon.\nSome call it the den city.\n> ```mermaid\n> A[Lion's Rest]\n> ```\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let a = v.index_of("Lion's Rest.md").unwrap();
        let m = unlinked_mentions(&v, a, 10);
        let lines: Vec<usize> = m.iter().map(|m| m.hit.line).collect();
        assert_eq!(lines, vec![6, 7]);
        assert_eq!(m[0].said, "lion's rest");
        assert_eq!(
            link_in_line("Traders reach lion's rest by noon.", "lion's rest", "Lion's Rest").as_deref(),
            Some("Traders reach [[Lion's Rest|lion's rest]] by noon.")
        );
        assert_eq!(
            link_in_line("See [[Lion's Rest]].", "Lion's Rest", "Lion's Rest"),
            None
        );
    }

    #[test]
    fn a_name_inside_a_longer_name_is_not_a_mention() {
        let root = std::env::temp_dir().join(format!("lw-longer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Vel.md"), "# Vel\n").unwrap();
        std::fs::write(
            root.join("docs/Vel Harrow.md"),
            "---\naliases: [Old Harrow]\n---\n# Vel Harrow\nVel Harrow is a town.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/B.md"),
            "# B\nThe road to Vel Harrow is long.\nPast vel harrow, then Vel itself.\nOld Harrow says nothing.\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let vel = v.index_of("Vel.md").unwrap();
        assert_eq!(longer_names(&v, vel), vec!["Vel Harrow".to_string()]);
        let m = unlinked_mentions(&v, vel, 10);
        let at: Vec<(String, usize)> = m
            .iter()
            .map(|m| (v.notes[m.hit.note].stem.clone(), m.hit.line))
            .collect();
        assert_eq!(at, vec![("B".to_string(), 3)]);
        assert_eq!(m[0].said, "Vel");
        assert_eq!(
            link_in_line_except(
                "Past vel harrow, then Vel itself.",
                "Vel",
                "Vel",
                &longer_names(&v, vel)
            )
            .as_deref(),
            Some("Past vel harrow, then [[Vel]] itself.")
        );
        // The longer note still finds its own mentions, by name and by alias.
        let harrow = v.index_of("Vel Harrow.md").unwrap();
        let lines: Vec<usize> = unlinked_mentions(&v, harrow, 10)
            .iter()
            .map(|m| m.hit.line)
            .collect();
        assert_eq!(lines, vec![2, 3, 4]);
    }
}
