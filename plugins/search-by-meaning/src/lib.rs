//! A Lorewright plugin that finds notes by what they mean rather than the words in them: "the guard who
//! sold out the king" finds a note that only says "the regent's treachery". The model is inside the
//! package, so nothing is downloaded and no text leaves the computer.

pub mod index;
pub mod model;
mod panel;

use std::sync::LazyLock;
use std::time::Duration;

use lorewright_plugin_kit::panel::PanelSpec;
use lorewright_plugin_kit::plugin::{Command, CommandCx, Info, Kind, Plugin};
use serde_json::json;

use index::Index;
use model::Model;

lorewright_plugin_kit::export!(SEARCH_BY_MEANING);
pub static SEARCH_BY_MEANING: SearchByMeaning = SearchByMeaning;

static MODEL: LazyLock<Model<'static>> =
    LazyLock::new(|| Model::read(include_bytes!("../model.bin")).expect("the package's own model"));

/// The model that comes with the plugin.
pub fn model() -> &'static Model<'static> {
    &MODEL
}

pub struct SearchByMeaning;

impl Plugin for SearchByMeaning {
    fn info(&self) -> Info {
        Info::new(
            "search-by-meaning",
            "Search by meaning",
            "Finds the note you half remember, asked for in your own words",
            Kind::Tool,
        )
        .experimental()
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new(
                "recall",
                "<what you remember> [--most n]: the notes nearest in meaning, best first",
                &recall,
            )
            .help(
                "Arguments:\n  <what you remember>   in your own words; the notes needn't use them\n  \
                 --most n              how many notes to give (10)\n\
                 The best guesses, not an exact answer: for every line with a word in it, use `find`.\n\
                 Examples:\n  lorewright recall \"the guard who sold out the king\"\n  \
                 lorewright recall holy blacksmiths --most 3 --json",
            ),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }
}

fn recall(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let (mut said, mut most) = (Vec::new(), 10);
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--most" {
            let n = args.next().and_then(|n| n.parse().ok());
            most = n.ok_or("--most needs a number")?;
        } else {
            said.push(a.as_str());
        }
    }
    let said = said.join(" ");
    if said.trim().is_empty() {
        return Err("say what you remember: lorewright recall \"the guard who sold out the king\"".into());
    }
    let mut index = Index::default();
    index.update(model(), cx.vault, Duration::MAX);
    let hits = index.search(model(), cx.vault, &said, most);
    if cx.json {
        let hits: Vec<_> = (hits.iter())
            .map(|h| {
                let score = (h.score as f64 * 100.).round() / 100.;
                json!({ "note": h.name, "path": h.path, "heading": h.heading, "text": cut(&h.text), "score": score })
            })
            .collect();
        return Ok(json!({ "hits": hits }).to_string());
    }
    if hits.is_empty() {
        cx.exit.set(1);
        return Ok("No note comes close.".into());
    }
    let lines = hits.iter().map(|h| match h.heading.as_str() {
        "" => format!("{}\n    {}", h.name, cut(&h.text)),
        heading => format!("{} > {heading}\n    {}", h.name, cut(&h.text)),
    });
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

/// About a line of it.
fn cut(text: &str) -> String {
    match text.char_indices().nth(160) {
        Some((i, _)) => format!("{}…", text[..i].trim_end()),
        None => text.into(),
    }
}
