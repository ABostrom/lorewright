//! Everything above the results: the toolbar, the naming and query rows, the sentence, the open
//! field's options and the chips.

use lorewright_core::browse::{self, Kind, Mode};
use lorewright_panel::*;

use super::Browser;

/// Most options an open field shows; Search finds the rest.
const MAX_OPTIONS: usize = 60;

fn caption(t: impl Into<String>) -> Node {
    text(t).style("small").prop("lines", 1).muted()
}

/// Children side by side, onto more lines when they don't fit.
fn strip(children: Vec<Node>) -> Node {
    row(children)
        .prop("wrap", true)
        .gap(4.)
        .prop("pad-x", 8)
        .prop("pad-y", 2)
        .align("center")
}

impl Browser {
    /// One line in all but the narrowest panel: the results need the height.
    pub(super) fn toolbar(&self, cx: &Cx) -> Node {
        let mode = match self.state.mode {
            Mode::Grid => "Table",
            Mode::Table => "Grid",
        };
        let mut all = vec![
            input("search", self.state.search.clone())
                .prop("placeholder", "Search names…")
                .prop("live", true)
                .prop("clear", true)
                .width(160.)
                .prop("max-width", 280)
                .grow(),
            button("view-mode", mode).style("ghost"),
            button("save-view", "Save view").style("ghost"),
        ];
        // Each other panel that takes a query: the timeline, the graph...
        let takers = cx.takers().iter();
        let others: Vec<_> = takers
            .map(|t| option(t.role.clone(), t.label(0)).tip(t.takes.about.clone()))
            .collect();
        if !others.is_empty() {
            let about = "Show these notes in another panel";
            all.push(menu("show-in", "Show in", others).style("ghost").tip(about));
        }
        row(all).prop("wrap", true).gap(8.).pad(4.).align("center")
    }

    /// The name box, while a view is being renamed.
    pub(super) fn naming_row(&self) -> Option<Node> {
        let (_, name) = self.naming.as_ref()?;
        Some(strip(vec![
            input("name", name.clone())
                .prop("placeholder", "Name this view")
                .prop("focus", true)
                .width(360.),
            button("name-ok", "Rename").prop("enter", true),
            button("name-cancel", "Cancel").style("ghost"),
        ]))
    }

    /// The query bar: the whole state as a query. Typing there narrows the controls to match; a
    /// query that can't run says why, and the results stay those of the last one that did.
    pub(super) fn query_row(&self) -> Node {
        let error = self.bar_error.as_ref().or_else(|| self.out.errors.get("query"));
        let text_in = self.bar.clone().unwrap_or_else(|| self.query.clone());
        let bar = input("query", text_in)
            .prop(
                "placeholder",
                "Query: Character && house == [[House Medani]] && age > 16",
            )
            .prop("live", true)
            .prop("clear", true)
            .prop("mono", true)
            .maybe("error", error.cloned())
            .grow();
        let mut all = vec![row([caption("QUERY"), bar]).gap(8.).align("center")];
        if let Some(e) = error {
            let why = format!("{e}. Showing the last query that ran.");
            all.push(text(why).style("small").colour("danger"));
        }
        column(all).gap(2.).prop("pad-x", 8).prop("pad-y", 2)
    }

    /// The filters read as a sentence; each field in it opens its options.
    pub(super) fn sentence(&self) -> Node {
        let mut all = Vec::new();
        for (k, part) in self.out.sentence.iter().enumerate() {
            all.push(match part.field.as_deref() {
                None | Some("search" | "query") => text(part.text.replace(' ', "\u{a0}")),
                Some(_) => button(format!("part:{k}"), part.text.clone()).style("link"),
            });
        }
        let more = button("add-filter", "+ narrow by…").style("ghost").small();
        let count = caption(match self.out.results.len() {
            1 => "1 note".to_string(),
            n => format!("{n} notes"),
        });
        strip(vec![row(all).prop("wrap", true).gap(0.), count, more])
    }

    /// The open field's options: the dropdown the sentence, the chips and the table share.
    pub(super) fn option_strip(&self, cx: &Cx) -> Option<Node> {
        let f = self.open.as_deref()?;
        if f == "+fields" {
            let fields = (self.out.columns.iter())
                .map(|c| button(format!("narrow:{}", c.field), c.label.clone()).small());
            return Some(strip([caption("Narrow by")].into_iter().chain(fields).collect()));
        }
        let traits = f == "traits";
        let mut all = vec![caption(if traits {
            "Showing".into()
        } else {
            browse::label(f)
        })];
        if !traits && self.is_typed(f, cx) {
            all.push(self.filter_box("openbox", f, cx).width(220.));
            all.push(caption(if self.kind(f, cx) == Kind::Number {
                ">25 · <25 · 20-30 · >20 <30 · commas mean any of"
            } else {
                "commas mean any of"
            }));
        } else {
            let on = if traits {
                self.state.traits.clone()
            } else {
                let values = self.state.values(f);
                values.iter().map(|v| browse::display(v)).collect()
            };
            all.extend(self.options.iter().take(MAX_OPTIONS).map(|v| {
                let label = if traits { browse::label(v) } else { v.clone() };
                button(format!("opt:{v}"), label)
                    .small()
                    .selected(on.iter().any(|x| x.eq_ignore_ascii_case(v)))
            }));
            if self.options.len() > MAX_OPTIONS {
                all.push(caption("…type in Search to find more"));
            }
        }
        all.push(button("opt-done", "Done").style("ghost").small());
        if !traits {
            all.push(button("opt-clear", "Clear").style("ghost").small());
        }
        Some(strip(all))
    }

    /// The range or contains box of a number or text field.
    pub(super) fn filter_box(&self, key: &str, field: &str, cx: &Cx) -> Node {
        let value = self.box_text(field);
        let hint = match self.kind(field, cx) {
            Kind::Number => ">25, 20-30",
            _ => "contains…",
        };
        input(format!("{key}:{field}"), value.clone())
            .prop("placeholder", hint)
            .prop("live", true)
            .prop("clear", true)
            .maybe("error", self.box_error(field, &value, cx))
            .small()
    }

    /// Chips: what's on (× to remove), then a few values worth narrowing by. None when there are
    /// neither.
    pub(super) fn chips(&self, cx: &Cx) -> Option<Node> {
        let mut all = Vec::new();
        for f in &self.state.filters {
            let label = browse::label(&f.field);
            let on = |v: &str| {
                button(
                    format!("on:{}:{v}", f.field),
                    format!("{label}: {}  ×", browse::display(v)),
                )
                .small()
                .selected(true)
            };
            // A number or text filter is one typed value, so it is one chip.
            if self.is_typed(&f.field, cx) {
                all.push(on(&f.values.join(", ")));
            } else {
                all.extend(f.values.iter().map(|v| on(v)));
            }
        }
        for (field, values) in &self.out.chips {
            all.push(caption(browse::label(field)));
            all.extend((values.iter()).map(|v| button(format!("try:{field}:{v}"), v.clone()).small()));
        }
        (!all.is_empty()).then(|| strip(all))
    }
}
