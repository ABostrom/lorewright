//! What each reader may read of a note, by how far they are trusted. Plugins say which lines of a
//! body are hidden from whom, as data; the core cuts them. The site, handouts and exports all ask
//! here, so a secret is kept the same way everywhere, and a plugin (or an extension) can add a kind
//! of secret without any of them knowing its markup.
//!
//! [`blocks`] finds a body's callouts and sections the way Obsidian reads them (inside quotes, not
//! inside code), so a plugin only says which ones are secret.

use std::ops::Range;
use std::sync::{Arc, LazyLock, RwLock};

use regex::Regex;

use crate::vault::Vault;

/// How far a reader is trusted, least first. What is hidden from one level is hidden from every
/// level before it too. Who they are is the vault's business: in a game, `Shared` is the players and
/// `Full` the GM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Trust {
    /// Anyone: the public site, a public export.
    Public,
    /// The people the vault is shared with: handouts.
    Shared,
    /// Its keeper: everything.
    Full,
}

/// The levels' old name, with the game table's words for two of them, for the plugin host and the
/// extension API 0.1. The 2.0 plugin API drops these.
pub type Audience = Trust;

#[allow(non_upper_case_globals)]
impl Trust {
    pub const Players: Trust = Trust::Shared;
    pub const Gm: Trust = Trust::Full;
}

/// Lines of a body (0-based, `split('\n')`, end excluded) readers at a level of trust, and every
/// level below it, mustn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub lines: Range<usize>,
    pub from: Trust,
}

/// A plugin's say on what to hide. Data only: it never edits the text.
pub trait Hider: Send + Sync {
    fn hidden(&self, body: &str) -> Vec<Hidden>;

    /// The plugin it speaks for, if any.
    fn plugin(&self) -> &str {
        ""
    }
}

/// Every installed hider's ranges for one body, in the order the hiders gave them.
pub fn hidden(body: &str) -> Vec<Hidden> {
    let now = crate::snapshot::current();
    now.hiders.iter().flat_map(|h| h.hidden(body)).collect()
}

/// Whether a note is for anyone but the vault's keeper: not under `Story/`, and not `publish: false`.
pub fn is_published(rel: &str, publish: Option<&str>) -> bool {
    let p = publish.map(|v| v.trim().trim_matches(['\'', '"']).to_lowercase());
    !rel.starts_with("Story/") && !matches!(p.as_deref(), Some("false" | "no"))
}

/// The names of the files the notes link or show, lowercase.
fn files_named(notes: &[crate::Note]) -> std::collections::HashSet<String> {
    let name = |target: &str| {
        let path = target.split(['#', '|']).next().unwrap_or(target);
        path.rsplit('/').next().unwrap_or(path).trim().to_lowercase()
    };
    let mut out = std::collections::HashSet::new();
    for n in notes {
        for text in n.meta.iter().map(|(_, v)| v.as_str()).chain([n.body.as_str()]) {
            out.extend(crate::note::links(text).iter().map(|t| name(t)));
            // `![](images/a.png)`, and a field that is just a path.
            for (_, rest) in text.match_indices("](").map(|(i, m)| text.split_at(i + m.len())) {
                if let Some((path, _)) = rest.split_once([')', '\n']) {
                    out.insert(name(&path.replace("%20", " ")));
                }
            }
        }
        out.extend(n.meta.iter().map(|(_, v)| name(v.trim_matches(['\'', '"']))));
    }
    out
}

/// The vault as a reader trusted this far may see it: the notes that are published
/// ([`is_published`]), every body cut, and of the other files' names only those the notes left
/// mention. The same value for the same vault and plugins, so what is worked out from it can be kept.
pub fn for_reader(vault: &Vault, trust: Trust) -> std::borrow::Cow<'_, Vault> {
    use std::borrow::Cow;
    use std::sync::{Arc, Mutex};
    type Cut = (u64, Trust, Arc<crate::snapshot::Snapshot>, Arc<Vault>);
    static LAST: Mutex<Vec<Cut>> = Mutex::new(Vec::new());
    if trust == Trust::Full {
        return Cow::Borrowed(vault);
    }
    let now = crate::snapshot::current();
    let known = LAST
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find_map(|(stamp, t, s, v)| {
            (*stamp == vault.stamp() && *t == trust && Arc::ptr_eq(s, &now)).then(|| v.clone())
        });
    if let Some(v) = known {
        return Cow::Owned((*v).clone());
    }
    let (seen, kept_back): (Vec<_>, Vec<_>) =
        (vault.notes.iter()).partition(|n| is_published(&n.rel, n.field("publish")));
    let kept_back: Vec<String> = kept_back.iter().map(|n| n.rel.clone()).collect();
    let changed: Vec<_> = seen
        .into_iter()
        .filter_map(|n| {
            let body = cut(&n.body, trust);
            (body != n.body).then(|| crate::Note { body, ..n.clone() })
        })
        .collect();
    let mut out = vault.clone();
    out.sync(changed, &kept_back);
    let named = files_named(&out.notes);
    let mut files = out.files();
    files.retain(|f| named.contains(&f.rsplit('/').next().unwrap_or(f).to_lowercase()));
    out.set_files(files);
    // The text of files a planned change holds is uncut, so none of it goes along.
    out.set_planned([]);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.len() >= 4 {
        last.remove(0);
    }
    last.push((vault.stamp(), trust, now, Arc::new(out.clone())));
    Cow::Owned(out)
}

/// The body without the lines hidden from readers trusted this far.
pub fn cut(body: &str, trust: Trust) -> String {
    cut_with(body, trust, &hidden(body))
}

/// The body without the lines `hidden` keeps from readers trusted this far.
pub fn cut_with(body: &str, trust: Trust, hidden: &[Hidden]) -> String {
    let ranges: Vec<&Range<usize>> = hidden
        .iter()
        .filter(|h| trust <= h.from)
        .map(|h| &h.lines)
        .collect();
    if ranges.is_empty() {
        return body.to_string();
    }
    body.split('\n')
        .enumerate()
        .filter(|(i, _)| !ranges.iter().any(|r| r.contains(i)))
        .map(|(_, l)| l)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A plugin built into the program but switched off in this vault, and what it would hide. While
/// it is off its secrets are not cut, so output for readers who mustn't see them is checked
/// against these first ([`unkept`]): switching off "GM notes" must not quietly put the GM's text
/// on a public site.
#[derive(Clone)]
pub struct Idle {
    pub id: &'static str,
    pub name: &'static str,
    pub hider: Arc<dyn Hider>,
}

static IDLE: LazyLock<RwLock<Vec<Idle>>> = LazyLock::new(Default::default);

/// Record which built-in plugins are switched off, with their hiders. The plugin host's caller
/// sets it each time it installs (`lorewright_registry::install`).
pub fn set_idle(list: Vec<Idle>) {
    *IDLE.write().unwrap_or_else(|e| e.into_inner()) = list;
}

/// The switched-off plugins recorded by [`set_idle`].
pub fn idle() -> Vec<Idle> {
    IDLE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The switched-off plugins that would keep lines of `body` from readers trusted this far, where
/// nothing switched on keeps those lines back already.
pub fn unkept(body: &str, trust: Trust) -> Vec<&'static str> {
    let idle = idle();
    if idle.is_empty() {
        return Vec::new();
    }
    let on = hidden(body);
    let kept = |i: usize| on.iter().any(|h| trust <= h.from && h.lines.contains(&i));
    idle.iter()
        .filter(|p| {
            p.hider
                .hidden(body)
                .iter()
                .any(|h| trust <= h.from && h.lines.clone().any(|i| !kept(i)))
        })
        .map(|p| p.id)
        .collect()
}

/// A switched-off plugin and the notes whose secrets it would have kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unkept {
    pub id: &'static str,
    pub name: &'static str,
    pub notes: Vec<String>,
}

/// [`unkept`] over many notes, given as (name, body): one entry per plugin, notes in the order
/// given.
pub fn unkept_in<'a>(notes: impl IntoIterator<Item = (&'a str, &'a str)>, trust: Trust) -> Vec<Unkept> {
    let idle = idle();
    let mut out: Vec<Unkept> = Vec::new();
    if idle.is_empty() {
        return out;
    }
    for (name, body) in notes {
        for id in unkept(body, trust) {
            match out.iter_mut().find(|u| u.id == id) {
                Some(u) => u.notes.push(name.to_string()),
                None => out.push(Unkept {
                    id,
                    name: idle.iter().find(|p| p.id == id).map_or(id, |p| p.name),
                    notes: vec![name.to_string()],
                }),
            }
        }
    }
    out
}

/// Refuse to write `what` for readers trusted this far while a switched-off plugin would have
/// kept secrets in it. The error names the plugins and notes and says how to go on: switch them
/// back on, or pass `flag` to write it anyway.
pub fn refuse_unkept<'a>(
    notes: impl IntoIterator<Item = (&'a str, &'a str)>,
    trust: Trust,
    what: &str,
    flag: &str,
) -> Result<(), String> {
    let unkept = unkept_in(notes, trust);
    if unkept.is_empty() {
        return Ok(());
    }
    let mut msg =
        format!("refusing to write {what}: secrets would go out that a switched-off plugin keeps back.\n");
    for u in &unkept {
        let shown: Vec<&str> = u.notes.iter().take(5).map(String::as_str).collect();
        let more = u.notes.len().saturating_sub(shown.len());
        msg += &format!(
            "  {} ({}) is off, and {} note(s) hold what it hides: {}{}\n",
            u.name,
            u.id,
            u.notes.len(),
            shown.join(", "),
            if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            }
        );
    }
    msg += &format!(
        "Switch {} back on (the Plugins page, or .lorewright/plugins.toml), or pass {flag} to write it with those secrets in.",
        if unkept.len() == 1 { "it" } else { "them" }
    );
    Err(msg)
}

static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[!(\w+)\][-+]?\s*(.*)$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.*?)\s*#*\s*$").unwrap());
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([A-Za-z_]+)::\s*(.*)$").unwrap());

/// What a [`Block`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// `> [!kind] Title`: the kind lower-cased.
    Callout { kind: String, title: String },
    /// `## Title`, running to the next heading as big.
    Section { level: usize, title: String },
}

/// A callout or section in a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// Its lines, the first (the callout's or heading's own line) included.
    pub lines: Range<usize>,
    /// How deeply its first line is quoted: 1 for a callout at the top, 0 for a top-level section.
    pub depth: usize,
}

impl Block {
    /// Its title, either kind.
    pub fn title(&self) -> &str {
        match &self.kind {
            BlockKind::Callout { title, .. } | BlockKind::Section { title, .. } => title,
        }
    }

    /// The callout's kind (`truth`), or `None` for a section.
    pub fn callout(&self) -> Option<&str> {
        match &self.kind {
            BlockKind::Callout { kind, .. } => Some(kind),
            BlockKind::Section { .. } => None,
        }
    }

    /// The callout's own `key:: value` lines (not those of callouts inside it): line, key, value.
    pub fn fields(&self, body: &str) -> Vec<(usize, String, String)> {
        if self.callout().is_none() {
            return Vec::new();
        }
        body.split('\n')
            .enumerate()
            .skip(self.lines.start + 1)
            .take(self.lines.len().saturating_sub(1))
            .filter_map(|(i, l)| {
                let (d, inner) = unquote(l);
                let c = FIELD.captures(inner).filter(|_| d == self.depth)?;
                Some((i, c[1].to_string(), c[2].trim().to_string()))
            })
            .collect()
    }
}

/// How deeply a line is quoted (`> > x` is 2), and its text inside the quotes.
pub fn unquote(line: &str) -> (usize, &str) {
    let mut depth = 0;
    let mut rest = line;
    loop {
        let t = rest.trim_start();
        match t.strip_prefix('>') {
            Some(r) => {
                depth += 1;
                rest = r;
            }
            None => return (depth, if depth == 0 { line } else { t }),
        }
    }
}

/// Every callout and section in a body, at any depth of quoting, outside fenced code, in order.
/// A callout runs while lines stay quoted at least as deep; a section runs to the next heading as
/// big at the same depth, or to where the quote it sits in ends.
pub fn blocks(body: &str) -> Vec<Block> {
    let lines: Vec<&str> = body.split('\n').collect();
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, l) in lines.iter().enumerate() {
        let (depth, inner) = unquote(l);
        let t = inner.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if depth > 0
            && let Some(c) = CALLOUT.captures(inner)
        {
            let mut end = i + 1;
            while end < lines.len() && unquote(lines[end]).0 >= depth {
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Callout {
                    kind: c[1].to_lowercase(),
                    title: c[2].trim().to_string(),
                },
                lines: i..end,
                depth,
            });
        } else if let Some(h) = HEADING.captures(inner) {
            let level = h[1].len();
            let mut end = i + 1;
            while end < lines.len() {
                let (d, text) = unquote(lines[end]);
                if d < depth || (d == depth && HEADING.captures(text).is_some_and(|h2| h2[1].len() <= level))
                {
                    break;
                }
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Section {
                    level,
                    title: h[2].to_string(),
                },
                lines: i..end,
                depth,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Secrets;
    impl Hider for Secrets {
        fn hidden(&self, body: &str) -> Vec<Hidden> {
            blocks(body)
                .into_iter()
                .filter(|b| b.callout() == Some("secret"))
                .map(|b| Hidden {
                    lines: b.lines,
                    from: Trust::Shared,
                })
                .collect()
        }
    }

    #[test]
    fn a_switched_off_keeper_stops_output_that_would_carry_its_secrets() {
        // Nothing switched on hides anything here; the keeper is off.
        let _on = crate::snapshot::pin(Default::default());
        set_idle(vec![Idle {
            id: "secrets",
            name: "Secrets",
            hider: Arc::new(Secrets),
        }]);
        let open = "Plain text.";
        let secret = "Text.\n> [!secret] Who did it\n> The butler.";
        assert!(unkept(open, Trust::Public).is_empty());
        assert_eq!(unkept(secret, Trust::Public), vec!["secrets"]);
        assert_eq!(unkept(secret, Trust::Shared), vec!["secrets"]);
        // The keeper's own readers lose nothing.
        assert!(unkept(secret, Trust::Full).is_empty());
        let err = refuse_unkept(
            [("A", open), ("B", secret)],
            Trust::Public,
            "a public site",
            "--allow-unhidden",
        )
        .unwrap_err();
        assert!(
            err.contains("Secrets (secrets) is off, and 1 note(s) hold what it hides: B"),
            "{err}"
        );
        assert!(err.contains("--allow-unhidden"), "{err}");
        assert!(refuse_unkept([("A", open)], Trust::Public, "a public site", "--x").is_ok());
        set_idle(Vec::new());
        assert!(refuse_unkept([("B", secret)], Trust::Public, "a public site", "--x").is_ok());
    }

    #[test]
    fn finds_callouts_and_sections_at_any_depth_outside_code() {
        let md = "# T\n> [!note] A\n> a\n> > [!truth] B\n> > b\n> after\n\n```\n> [!truth] code\n```\n## S\ntext\n### Sub\nmore\n## Next\nx";
        let b = blocks(md);
        let names: Vec<(&str, Range<usize>)> = b.iter().map(|b| (b.title(), b.lines.clone())).collect();
        assert_eq!(
            names,
            vec![
                ("T", 0..16),
                ("A", 1..6),
                ("B", 3..5),
                ("S", 10..14),
                ("Sub", 12..14),
                ("Next", 14..16)
            ]
        );
        assert_eq!(b[2].callout(), Some("truth"));
    }

    #[test]
    fn fields_are_the_callouts_own() {
        let md = "> [!claim] C\n> truth:: false\n> > [!note] inner\n> > x:: y\n> told_by:: [[A]] (lie)";
        let b = &blocks(md)[0];
        let f: Vec<(usize, String)> = b.fields(md).into_iter().map(|(i, k, _)| (i, k)).collect();
        assert_eq!(f, vec![(1, "truth".into()), (4, "told_by".into())]);
    }

    #[test]
    fn cut_drops_only_the_lines_kept_from_that_level() {
        let h = vec![
            Hidden {
                lines: 1..2,
                from: Trust::Public,
            },
            Hidden {
                lines: 2..3,
                from: Trust::Shared,
            },
        ];
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Public, &h), "a\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Shared, &h), "a\nb\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Full, &h), "a\nb\nc\nd");
    }
}
