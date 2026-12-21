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

use std::sync::RwLock;

/// One code-block language a plugin draws.
#[derive(Clone, Copy)]
pub struct Renderer {
    /// The word after the opening fence: `dice`, `chart`.
    pub lang: &'static str,
    /// One line for `lorewright plugins`.
    pub about: &'static str,
    /// The block's text (without the fences) to Markdown.
    pub run: fn(lang: &str, code: &str) -> Result<String, String>,
}

static RENDERERS: RwLock<Vec<(&'static str, Renderer)>> = RwLock::new(Vec::new());

static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A number that moves on whenever [`prepare`] may answer differently for the same text: the
/// renderers, the hooks or a plugin's settings changed. A view that keeps what it drew checks it.
pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Move [`generation`] on.
pub fn changed() {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Whether any plugin may change what [`prepare`] is given (so it isn't just a copy).
pub fn draws(md: &str) -> bool {
    crate::hook::listening(crate::hook::RENDER_BODY)
        || ((md.contains("```") || md.contains("~~~"))
            && !RENDERERS.read().unwrap_or_else(|e| e.into_inner()).is_empty())
}

/// Make these the renderers, with the plugin each came from. A language given twice keeps the
/// first.
pub fn set_renderers(list: Vec<(&'static str, Renderer)>) {
    let mut keep: Vec<(&'static str, Renderer)> = Vec::new();
    for (p, r) in list {
        if !keep.iter().any(|(_, k)| k.lang.eq_ignore_ascii_case(r.lang)) {
            keep.push((p, r));
        }
    }
    *RENDERERS.write().unwrap_or_else(|e| e.into_inner()) = keep;
    changed();
}

/// The installed renderers, with the plugin each came from.
pub fn renderers() -> Vec<(&'static str, Renderer)> {
    RENDERERS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The Markdown with every code block that has a renderer drawn by it.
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
        let trimmed = line.trim_start();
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
        let Some(end) = (i + 1..lines.len()).find(|&j| {
            let t = lines[j].trim();
            t.starts_with(&fence) && t.chars().all(|c| c == fence.chars().next().unwrap_or('`'))
        }) else {
            out.push(line.to_string());
            i += 1;
            continue;
        };
        let code = lines[i + 1..end].join("\n");
        let drawn = crate::crash::catch(|| (r.run)(lang, &code));
        match drawn {
            Ok(Ok(text)) => out.push(text),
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
    expand(&piped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shout(_: &str, code: &str) -> Result<String, String> {
        if code.contains("bad") {
            return Err("can't".into());
        }
        Ok(format!("**{}**", code.to_uppercase()))
    }

    #[test]
    fn draws_its_blocks_and_leaves_the_rest() {
        set_renderers(vec![(
            "t",
            Renderer {
                lang: "shouttest",
                about: "",
                run: shout,
            },
        )]);
        let before = generation();
        changed();
        assert_ne!(generation(), before);
        assert!(draws("```shouttest\nhi\n```") && !draws("plain"));
        let md =
            "a\n```shouttest\nhi\nthere\n```\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen";
        assert_eq!(
            expand(md),
            "a\n**HI\nTHERE**\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen"
        );
        set_renderers(Vec::new());
    }
}
