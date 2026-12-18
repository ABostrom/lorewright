//! The core in the browser. The app hands over every note's frontmatter once (`load`), then asks
//! for query results and rendered previews by index and text.

use std::cell::RefCell;
use std::collections::HashMap;

use lorewright_core::note::Note;
use lorewright_core::query;
use wasm_bindgen::prelude::*;

#[derive(Default)]
struct State {
    notes: Vec<Note>,
    /// Lowercase name or alias -> the note's name.
    names: HashMap<String, String>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// `notes`: JSON `[[path, frontmatter], ...]`. `names`: JSON `{lowercase name or alias: name}`.
#[wasm_bindgen]
pub fn load(notes: &str, names: &str) -> Result<(), JsError> {
    let list: Vec<(String, String)> = serde_json::from_str(notes)?;
    let names: HashMap<String, String> = serde_json::from_str(names)?;
    let notes = list
        .into_iter()
        .map(|(rel, fm)| Note::parse(rel, &format!("---\n{fm}\n---\n")))
        .collect();
    STATE.with(|s| *s.borrow_mut() = State { notes, names });
    Ok(())
}

/// Indices of the notes a query matches.
#[wasm_bindgen]
pub fn query(q: &str) -> Result<Vec<u32>, JsError> {
    let e = query::parse(q).map_err(|e| JsError::new(&e))?;
    Ok(STATE.with(|s| {
        s.borrow()
            .notes
            .iter()
            .enumerate()
            .filter(|(_, n)| query::matches(&e, n, None))
            .map(|(i, _)| i as u32)
            .collect()
    }))
}

struct Names<'a>(&'a HashMap<String, String>);

impl lorewright_site::Resolver for Names<'_> {
    fn note(&self, target: &str) -> Option<String> {
        self.0.get(&target.trim().to_lowercase()).cloned()
    }
    fn file(&self, target: &str) -> Option<String> {
        let name = target.rsplit('/').next().unwrap_or(target);
        Some(format!("files/{}", lorewright_site::encode(name)))
    }
}

/// A note body as HTML, the same way the site renders it.
#[wasm_bindgen]
pub fn render(body: &str) -> String {
    STATE.with(|s| lorewright_site::to_html(body, &Names(&s.borrow().names)))
}
