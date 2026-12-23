//! Renderers: a plugin turns a fenced code block of its own language into Markdown, so the
//! editor's preview, the website, exports and handouts all draw it the same way.
//!
//! ````markdown
//! ```dice
//! d4
//! Wolves
//! Bandits
//! ```
//! ````
//!
//! A renderer answers with Markdown (a table, a list, a callout), never HTML, so every place
//! that shows notes can draw it. A block whose renderer fails is left as it was, and the trouble
//! is reported under `lorewright hooks`.

use std::sync::Arc;

use crate::Vault;
use crate::visibility::Trust;

/// One code-block language a plugin draws.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Renderer {
    /// The word after the opening fence: `dice`, `chart`.
    pub lang: &'static str,
    /// One line for `lorewright plugins`.
    pub about: &'static str,
    /// The language and the block's text (without the fences) to Markdown.
    pub run: &'static (dyn Fn(&str, &str) -> Result<String, String> + Sync),
}

impl Renderer {
    pub const fn new(
        lang: &'static str,
        about: &'static str,
        run: &'static (dyn Fn(&str, &str) -> Result<String, String> + Sync),
    ) -> Renderer {
        Renderer { lang, about, run }
    }
}

/// A code-block language that is a view of the vault: a table of notes, a board. The app shows the
/// plugin's own panel in its place, which can be edited; everything else that shows notes has it
/// drawn once, as Markdown.
#[derive(Clone)]
#[non_exhaustive]
pub struct LiveBlock {
    /// The word after the opening fence: `table`.
    pub lang: &'static str,
    pub draw: DrawLive,
}

/// The vault as the reader may see it, who they are, the note the block is in and the block's text,
/// to Markdown. Nothing at all when there is nothing to show.
pub type DrawLive = Arc<dyn Fn(&Vault, Trust, Option<usize>, &str) -> Result<String, String> + Send + Sync>;

impl LiveBlock {
    pub fn new(lang: &'static str, draw: DrawLive) -> LiveBlock {
        LiveBlock { lang, draw }
    }
}

/// The languages that are views of the vault now, as the plugins that are on have them.
pub fn live_blocks() -> Vec<LiveBlock> {
    let now = crate::snapshot::current();
    now.live_blocks.iter().map(|(_, b)| b.clone()).collect()
}

/// Whether any plugin may change what [`prepare`] is given (so it isn't just a copy).
pub fn draws(md: &str) -> bool {
    crate::hook::listening(crate::hook::RENDER_BODY)
        || ((md.contains("```") || md.contains("~~~")) && !crate::snapshot::current().renderers.is_empty())
}

/// The installed renderers, with the plugin each came from.
pub fn renderers() -> Vec<(&'static str, Renderer)> {
    crate::snapshot::current().renderers.clone()
}

/// `line` with the quote marks of `depth` quotes, and up to `indent` spaces after them, taken off. None
/// where it isn't so deeply quoted.
fn within(line: &str, depth: usize, indent: usize) -> Option<&str> {
    let mut rest = line;
    for _ in 0..depth {
        rest = rest.trim_start().strip_prefix('>')?;
        rest = rest.strip_prefix(' ').unwrap_or(rest);
    }
    let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    Some(&rest[blank.min(indent)..])
}

/// The Markdown with every code block that has a renderer drawn by it, in a quote, a callout or a list too.
pub fn expand(md: &str) -> String {
    let list = renderers();
    if list.is_empty() || !(md.contains("```") || md.contains("~~~")) {
        return md.to_string();
    }
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (depth, inner) = crate::visibility::unquote(line);
        let trimmed = inner.trim_start();
        // What the block's every line starts with: the marks of the quotes it is in, and its indent.
        let lead = &line[..line.len() - trimmed.len()];
        let indent = inner.len() - trimmed.len();
        let fence: String = trimmed.chars().take_while(|c| *c == '`' || *c == '~').collect();
        let lang = trimmed[fence.len()..].split_whitespace().next().unwrap_or("");
        let found = (fence.len() >= 3
            && (fence.chars().all(|c| c == '`') || fence.chars().all(|c| c == '~')))
        .then(|| list.iter().find(|(_, r)| r.lang.eq_ignore_ascii_case(lang)))
        .flatten();
        let Some((plugin, r)) = found else {
            out.push(line.to_string());
            i += 1;
            continue;
        };
        // Find the closing fence.
        let mut code = Vec::new();
        let end = lines[i + 1..].iter().position(|l| {
            let Some(l) = within(l, depth, indent) else {
                return true;
            };
            code.push(l);
            let t = l.trim();
            t.starts_with(&fence) && t.chars().all(|c| c == fence.chars().next().unwrap_or('`'))
        });
        // One whose quote ends before it does is not closed.
        let closed = end.filter(|&n| code.len() == n + 1);
        let Some(end) = closed.map(|n| i + 1 + n) else {
            out.push(line.to_string());
            i += 1;
            continue;
        };
        code.pop();
        let code = code.join("\n");
        let drawn = crate::crash::catch(|| (r.run)(lang, &code));
        match drawn {
            Ok(Ok(text)) if lead.is_empty() => out.push(text),
            Ok(Ok(text)) => out.extend(text.split('\n').map(|l| format!("{lead}{l}"))),
            Ok(Err(e)) => {
                crate::hook::note_trouble("render", plugin, format!("{lang} block: {e}"));
                out.extend(lines[i..=end].iter().map(|l| l.to_string()));
            }
            Err(_) => {
                crate::hook::note_trouble("render", plugin, format!("{lang} block: crashed"));
                out.extend(lines[i..=end].iter().map(|l| l.to_string()));
            }
        }
        i = end + 1;
    }
    out.join("\n")
}

/// The `key:: value` lines of every callout as one line of words, apart from the callout's own text:
/// `truth:: false` and `told_by:: [[Edda]] (lie)` read "Truth: false · Told by: [[Edda]] (lie)".
/// Only for showing, after what the reader mustn't see has been cut: that looks for the lines as written.
pub fn fields_in_words(md: &str) -> String {
    if !(md.contains("[!") && md.contains("::")) {
        return md.to_string();
    }
    let written: Vec<&str> = md.split('\n').collect();
    let mut lines: Vec<Option<String>> = written.iter().map(|l| Some(l.to_string())).collect();
    // The lines of fenced code, in a quote too.
    let mut fenced = false;
    let code: Vec<bool> = written
        .iter()
        .map(|l| {
            let words = crate::visibility::unquote(l).1.trim_start();
            let fence = words.starts_with("```") || words.starts_with("~~~");
            fenced ^= fence;
            fenced || fence
        })
        .collect();
    for block in crate::visibility::blocks(md) {
        let mut fields = block.fields(md);
        // `Vec::new` in prose is not a field.
        fields.retain(|(i, key, value)| {
            !code[*i] && (value.is_empty() || written[*i].contains(&format!("{key}:: ")))
        });
        let Some(&(first, ..)) = fields.first() else {
            continue;
        };
        let quotes = {
            let line = written[first];
            line[..line.len() - crate::visibility::unquote(line).1.len()]
                .trim_end()
                .to_string()
        };
        let words: Vec<String> = fields
            .iter()
            .filter(|(_, _, value)| !value.is_empty())
            .map(|(_, key, value)| format!("{}: {value}", label(key)))
            .collect();
        for (i, ..) in &fields {
            lines[*i] = None;
        }
        if words.is_empty() {
            continue;
        }
        // A paragraph of its own, whatever stands above and below it.
        let above = if first == block.lines.start + 1 {
            String::new()
        } else {
            format!("{quotes}\n")
        };
        lines[first] = Some(format!("{above}{quotes} {}\n{quotes}", words.join(" · ")));
    }
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

/// A field's key as a heading says it: `told_by` is "Told by".
fn label(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut c = words.chars();
    c.next()
        .map(|first| first.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// A body's Markdown as plugins want it shown: the `render.body` pipeline, then renderers.
/// The website, exports and the editor's preview all start here.
pub fn prepare(md: &str) -> String {
    let piped = if crate::hook::listening(crate::hook::RENDER_BODY) {
        crate::hook::pipeline(
            &crate::hook::HookCx::new(crate::hook::RENDER_BODY),
            md.to_string(),
        )
    } else {
        md.to_string()
    };
    // A Markdown link to a note opens the note, as `[[Note]]` does.
    let piped = crate::mdlink::to_wikilinks(&piped, |_, _| None);
    expand(&piped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Snapshot, pin};

    fn shout(_: &str, code: &str) -> Result<String, String> {
        if code.contains("bad") {
            return Err("can't".into());
        }
        Ok(format!("**{}**", code.to_uppercase()))
    }

    #[test]
    fn a_callouts_fields_read_as_words() {
        let md = "> [!claim] The gate was rotten ^rot\n> truth:: false\n> told_by:: [[Edda]] (lie)\n> seen_by::\n> They say so.\n\nx:: y";
        assert_eq!(
            fields_in_words(md),
            "> [!claim] The gate was rotten ^rot\n> Truth: false · Told by: [[Edda]] (lie)\n>\n> They say so.\n\nx:: y"
        );
        // Under the callout's text, and in a callout inside another.
        assert_eq!(
            fields_in_words("> [!note] A\n> Words.\n> > [!claim] B\n> > truth:: open\n> about:: [[C]]"),
            "> [!note] A\n> Words.\n> > [!claim] B\n> > Truth: open\n> >\n>\n> About: [[C]]\n>"
        );
        // Code and paths in prose are left alone.
        for md in [
            "> [!tip] A\n> Vec::new makes one",
            "> [!tip] A\n> ```\n> truth:: false\n> ```",
            "> truth:: false",
        ] {
            assert_eq!(fields_in_words(md), md);
        }
    }

    #[test]
    fn draws_its_blocks_and_leaves_the_rest() {
        let renderer = |plugin, run| (plugin, Renderer::new("shouttest", "", run));
        let installed = Snapshot {
            // A language given twice keeps the first.
            renderers: vec![
                renderer("t", &shout),
                renderer("late", &|_, _| Err("never asked".into())),
            ],
            ..Default::default()
        };
        let _pinned = pin(installed.settled());
        assert!(draws("```shouttest\nhi\n```") && !draws("plain"));
        let md =
            "a\n```shouttest\nhi\nthere\n```\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen";
        assert_eq!(
            expand(md),
            "a\n**HI\nTHERE**\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen"
        );
        // Inside a callout or a list it stays there.
        let md = "> [!note]\n> ```shouttest\n> hi\n> > you\n> ```\n- a\n  ```shouttest\n  b\n    c\n  ```";
        assert_eq!(expand(md), "> [!note]\n> **HI\n> > YOU**\n- a\n  **B\n    C**");
        let open = "> ```shouttest\n> hi\n\n```";
        assert_eq!(expand(open), open);
    }
}
