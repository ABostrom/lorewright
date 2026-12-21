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
    schema: Option<lorewright_core::Schema>,
    browse: lorewright_core::browse::Config,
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
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.notes = notes;
        s.names = names;
    });
    Ok(())
}

/// The content browser's settings (`browse`, JSON) and the trait schemas (`types`, JSON list of
/// TOML texts) from vault.json.
#[wasm_bindgen]
pub fn setup(browse: &str, types: &str) -> Result<(), JsError> {
    let config: lorewright_core::browse::Config = serde_json::from_str(browse).unwrap_or_default();
    let texts: Vec<String> = serde_json::from_str(types).unwrap_or_default();
    let schema = if texts.is_empty() {
        None
    } else {
        lorewright_core::Schema::from_texts(texts.iter().map(|t| t.as_str())).ok()
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.browse = config;
        s.schema = schema;
    });
    Ok(())
}

fn with_ctx<T>(f: impl FnOnce(&lorewright_core::browse::Ctx) -> T) -> T {
    STATE.with(|s| {
        let s = s.borrow();
        let ctx = lorewright_core::browse::Ctx::new(&s.notes, s.schema.as_ref(), &s.browse);
        f(&ctx)
    })
}

/// Run the content browser for a state (JSON). Returns JSON: results, columns, chips, sentence,
/// errors, sort and the state as a query.
#[wasm_bindgen]
pub fn browse(state: &str) -> Result<String, JsError> {
    use lorewright_core::browse;
    let state: browse::State = serde_json::from_str(state)?;
    Ok(with_ctx(|ctx| {
        let out = browse::run(ctx, &state);
        let cells: Vec<Vec<String>> = out
            .results
            .iter()
            .take(2000)
            .map(|&i| {
                out.columns
                    .iter()
                    .map(|c| browse::cell(&ctx.notes[i], &c.field))
                    .collect()
            })
            .collect();
        serde_json::json!({
            "results": out.results,
            "cells": cells,
            "columns": out.columns,
            "chips": out.chips,
            "sentence": out.sentence,
            "errors": out.errors,
            "sort": out.sort,
            "query": browse::to_query(ctx, &state),
        })
        .to_string()
    }))
}

/// A field's options for a state (JSON list): values that keep at least one result.
#[wasm_bindgen]
pub fn options(state: &str, field: &str) -> Result<String, JsError> {
    use lorewright_core::browse;
    let state: browse::State = serde_json::from_str(state)?;
    Ok(with_ctx(|ctx| {
        serde_json::to_string(&browse::options(ctx, &state, field)).unwrap_or_default()
    }))
}

/// A field's kind for a state: link, enum, number or text.
#[wasm_bindgen]
pub fn kind(state: &str, field: &str) -> Result<String, JsError> {
    use lorewright_core::browse;
    let state: browse::State = serde_json::from_str(state)?;
    Ok(with_ctx(|ctx| {
        serde_json::to_string(&ctx.kind(&state, field)).unwrap_or_default()
    }))
}

/// Notes like note `i`: JSON `[[index, [shared fields]], ...]`.
#[wasm_bindgen]
pub fn more_like(i: u32) -> String {
    with_ctx(|ctx| {
        if (i as usize) >= ctx.notes.len() {
            return "[]".into();
        }
        serde_json::to_string(&lorewright_core::browse::more_like(ctx, i as usize, 8)).unwrap_or_default()
    })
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

/// The whole timeline (ages, axis, marks, undated notes) as JSON, laid out the same way the app
/// does. `calendar` is the vault's calendar file (TOML text), or empty.
#[wasm_bindgen]
pub fn timeline(calendar: &str) -> Result<String, JsError> {
    use lorewright_calendar_model::{Calendar, Timeline};
    let cal = if calendar.trim().is_empty() {
        Calendar::default()
    } else {
        Calendar::from_text(calendar).map_err(|e| JsError::new(&e))?
    };
    STATE.with(|s| {
        let tl = Timeline::build(&s.borrow().notes, &cal);
        serde_json::to_string(&tl).map_err(|e| JsError::new(&e.to_string()))
    })
}

/// The calendar page's data as JSON. `calendar` is the vault's calendar file (TOML text). With
/// `whole_year`, the year's months; else one month. Without `year`, the page opens where the
/// calendar starts (the present day, else the first dated day). `null` when the calendar has no
/// months.
#[wasm_bindgen]
pub fn calendar(
    calendar: &str,
    year: Option<f64>,
    month: Option<u32>,
    whole_year: bool,
) -> Result<String, JsError> {
    use lorewright_calendar_model::Calendar;
    let cal = Calendar::from_text(calendar).map_err(|e| JsError::new(&e))?;
    if cal.months.is_empty() {
        return Ok("null".into());
    }
    STATE.with(|s| {
        let s = s.borrow();
        let w = lorewright_calendar_model::World::new(cal, &s.notes);
        let days = w.days(&s.notes).map_err(|e| JsError::new(&e))?;
        let start = w.start(&days);
        let (y, m) = match year {
            Some(y) => (y as i64, month.map(|m| m as usize).unwrap_or(start.1)),
            None => start,
        };
        let mut out = if whole_year {
            w.year_json(&days, y)
        } else {
            w.month_json(&days, y, m)
        };
        out["start"] = serde_json::json!([start.0, start.1]);
        if !whole_year {
            out["months"] =
                serde_json::json!(w.cal.months.iter().map(|m| m.name.clone()).collect::<Vec<_>>());
        }
        Ok(out.to_string())
    })
}

/// The day a note is dated to, as `[year, month]` for the calendar page, when it has one.
#[wasm_bindgen]
pub fn calendar_day_of(calendar: &str, note: u32) -> Option<Vec<f64>> {
    let cal = lorewright_calendar_model::Calendar::from_text(calendar).ok()?;
    if cal.months.is_empty() {
        return None;
    }
    STATE.with(|s| {
        let s = s.borrow();
        let w = lorewright_calendar_model::World::new(cal, &s.notes);
        let days = w.days(&s.notes).ok()?;
        let (d, _) = w
            .on_days(&days)
            .into_iter()
            .find(|(_, m)| m.note == note as usize)?;
        Some(vec![d.year as f64, d.month as f64, d.day as f64])
    })
}
