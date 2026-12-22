//! What a handout note puts on paper. Pure text in, text out: the CLI, the panel and (later) the
//! website all lay a handout out the same way.
//!
//! The player text starts at the note's first "For the players" callout: the callouts are
//! unwrapped and the rest of the note follows (a guide's tables); the lead before the callout, such
//! as how a letter is sealed, is the GM's. A note without one gives its whole body. Either way the hiding rules hold: a "Behind the Screen" section or
//! callout, a `[!truth]` callout and `%% comments %%` never reach the page, and links print as
//! plain words.

use lorewright_core::visibility::Trust;
use std::sync::LazyLock;

use lorewright_core::{Note, Vault, vault::Target};
use regex::Regex;

static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*>\s*\[!(\w+)\][-+]?\s*(.*)$").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[\[([^\[\]|#^]+)").unwrap());

/// The handout component's name.
pub const COMPONENT: &str = "handout";

fn is_players_title(t: &str) -> bool {
    t.trim()
        .trim_end_matches(':')
        .eq_ignore_ascii_case("for the players")
}

/// A handout note, read for printing.
#[derive(Clone, Debug, Default)]
pub struct Handout {
    pub name: String,
    /// The note's `format:` (letter, notice, player guide...).
    pub format: String,
    /// The markdown that goes on the paper.
    pub text: String,
    /// The text starts at a "For the players" callout (not the whole note).
    pub from_callout: bool,
    /// The lead before the first callout, such as how the prop looks. Shown to the GM, never printed.
    pub prop: String,
    /// The notes `reveals:` lists, by name.
    pub reveals: Vec<String>,
    /// Notes the printed text names, in order.
    pub names: Vec<String>,
    /// Of those, the ones the note's `reveals:` leaves out.
    pub unrevealed: Vec<String>,
    /// Of those, the ones the public site hides (`Story/`, `publish: false`): a likely spoiler.
    pub hidden: Vec<String>,
    /// Pictures the text shows (`![[x.png]]`) that aren't in the vault: they'd be left off the page.
    pub missing: Vec<String>,
    /// Switched-off plugins that would keep part of the printed text from the players (GM notes,
    /// Knowledge), by name: while they are off, that part prints.
    pub unkept: Vec<String>,
}

impl Handout {
    /// Read note `i` of the vault as a handout. Any note can be read this way; [`is_handout`] says
    /// whether it is one.
    pub fn read(vault: &Vault, i: usize) -> Self {
        let note = &vault.notes[i];
        let body = cut_hidden(&note.body);
        let (text, rest, from_callout) = match players_text(&body) {
            Some((t, rest)) => (t, rest, true),
            None => (drop_title(&body), String::new(), false),
        };
        // Its Dataview queries find what the players may read.
        let text = lorewright_dataview::Reader::new(vault, Trust::Shared).draw(&text, Some(i));
        let prop = if from_callout {
            drop_title(&rest).trim().to_string()
        } else {
            String::new()
        };
        let reveals: Vec<usize> = vault.linked(i, "reveals");
        let mut names = Vec::new();
        let mut unrevealed = Vec::new();
        let mut hidden = Vec::new();
        for t in lorewright_core::note::links(&text) {
            let t = t.split('#').next().unwrap_or(&t).trim().to_string();
            if t.is_empty() || names.contains(&t) {
                continue;
            }
            if let Some(Target::Note(k)) = vault.resolve(&t) {
                let n = &vault.notes[k];
                if k != i && !reveals.contains(&k) {
                    unrevealed.push(n.stem.clone());
                }
                if !lorewright_site::is_public(&n.rel, n.field("publish")) {
                    hidden.push(n.stem.clone());
                }
            }
            names.push(t);
        }
        let mut missing: Vec<String> = Vec::new();
        for c in EMBED.captures_iter(&text) {
            let t = c[1].trim().to_string();
            let found = vault.attachment(&t).is_some() || matches!(vault.resolve(&t), Some(Target::Note(_)));
            if !found && !missing.contains(&t) {
                missing.push(t);
            }
        }
        let unkept =
            lorewright_core::visibility::unkept_in([(note.stem.as_str(), text.as_str())], Trust::Shared)
                .into_iter()
                .map(|u| u.name.to_string())
                .collect();
        Handout {
            unkept,
            missing,
            name: note.stem.clone(),
            format: field(note, "format"),
            text: text.trim().to_string(),
            from_callout,
            prop,
            reveals: reveals.iter().map(|&k| vault.notes[k].stem.clone()).collect(),
            names,
            unrevealed,
            hidden,
        }
    }
}

/// Whether a note has the handout component.
pub fn is_handout(note: &Note) -> bool {
    note.traits.iter().any(|c| c == COMPONENT)
}

/// A field as plain text, empty when it isn't there.
pub(crate) fn field(note: &Note, key: &str) -> String {
    note.field(key)
        .map(|v| lorewright_core::note::scalar(v).trim().to_string())
        .unwrap_or_default()
}

/// The note with everything the GM keeps back cut out: `%% comments %%`, and whatever the
/// switched-on plugins hide from the players ("Behind the Screen" sections and callouts, secret
/// `[!truth]` callouts, who lies), at any depth of quoting.
pub fn cut_hidden(md: &str) -> String {
    let md = COMMENT.replace_all(md, "");
    lorewright_core::visibility::cut(&md, lorewright_core::visibility::Trust::Shared)
}

/// The paper's text and the lead before it, when the note has a "For the players" callout: the
/// callouts are unwrapped, and everything after the first one prints too (a guide's tables). What
/// comes before the first callout (how the prop looks) is the GM's. `None` without such a callout.
fn players_text(md: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = md.split('\n').collect();
    let first = lines
        .iter()
        .position(|l| CALLOUT.captures(l).is_some_and(|c| is_players_title(&c[2])))?;
    let lead = lines[..first].join("\n");
    let mut out: Vec<&str> = Vec::new();
    let mut i = first;
    while i < lines.len() {
        match CALLOUT.captures(lines[i]) {
            Some(c) if is_players_title(&c[2]) => {
                i += 1;
                while i < lines.len() && lines[i].trim_start().starts_with('>') {
                    let l = lines[i].trim_start().strip_prefix('>').unwrap_or("");
                    out.push(l.strip_prefix(' ').unwrap_or(l));
                    i += 1;
                }
                out.push("");
            }
            _ => {
                out.push(lines[i]);
                i += 1;
            }
        }
    }
    Some((out.join("\n").trim().to_string(), lead))
}

/// The body without its `# Title` line.
fn drop_title(md: &str) -> String {
    let mut seen = false;
    md.split('\n')
        .filter(|l| {
            if !seen && l.starts_with("# ") {
                seen = true;
                return false;
            }
            true
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hiders a vault has by default: GM notes and knowledge.
    fn hiders() {
        lorewright_plugin::Plugins::new(vec![
            &lorewright_gm_notes::GM_NOTES,
            &lorewright_knowledge::KNOWLEDGE,
        ])
        .install(&Default::default(), None);
    }

    #[test]
    fn cuts_what_the_gm_keeps() {
        hiders();
        let md = "# Title\n\nOpen.\n%% note to self %%\n> [!warning] Behind the screen\n> Secret.\n\n> [!truth] ^t1\n> The real story.\n\n## Behind the Screen\n- hidden\n### still hidden\n\n## After\nShown.";
        let out = cut_hidden(md);
        assert!(out.contains("Open.") && out.contains("Shown.") && out.contains("## After"));
        for s in ["note to self", "Secret.", "real story", "hidden"] {
            assert!(!out.contains(s), "{s} leaked: {out}");
        }
    }

    /// Secrets inside the players' callout: a nested Behind the Screen or truth callout, and a
    /// Behind the Screen heading in the quote. The quote around them goes on.
    #[test]
    fn cuts_secrets_inside_the_players_callout() {
        hiders();
        let md = "> [!quote] For the players\n> Dear friend.\n>\n> > [!note] Behind the Screen\n> > One.\n>\n\
                  > > [!truth]\n> > Two.\n>\n> ## Behind the Screen\n> Three.\n> > Three and a half.\n>\n\
                  > ## Signed\n> *A friend*\n\nAfter.";
        let out = cut_hidden(md);
        for s in ["One.", "Two.", "Three."] {
            assert!(!out.contains(s), "{s} leaked: {out}");
        }
        for s in ["Dear friend.", "## Signed", "*A friend*", "After."] {
            assert!(out.contains(s), "{s} lost: {out}");
        }
        let (text, _) = players_text(&out).unwrap();
        assert!(
            text.starts_with("Dear friend.") && text.contains("*A friend*"),
            "{text}"
        );
    }

    #[test]
    fn players_callout_wins() {
        hiders();
        let md = "# The Summons\n\n*Sealed in wax.*\n\n> [!quote] For the players\n> Dear friend,\n>\n> Come.\n\n## Gods\n| a |\n\n## Behind the Screen\nNo.";
        let (text, rest) = players_text(&cut_hidden(md)).unwrap();
        assert_eq!(text, "Dear friend,\n\nCome.\n\n\n## Gods\n| a |");
        assert_eq!(drop_title(&rest).trim(), "*Sealed in wax.*");
        assert!(players_text("# A\n\nJust text.").is_none());
        assert_eq!(drop_title("# A\n\nJust text.").trim(), "Just text.");
    }
}
