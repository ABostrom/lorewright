//! The browser's own Details column: the picked note's picture, opening lines, fields and "more
//! like this".

use lorewright_core::browse::{self, Kind, State};
use lorewright_panel::*;

use super::{Browser, ctx};

impl Browser {
    /// The note in Details, as an index into the vault's notes.
    pub(super) fn at_index(&self, cx: &Cx) -> Option<usize> {
        cx.vault.index_of(self.at.as_deref()?)
    }

    pub(super) fn details(&mut self, cx: &Cx) -> Option<Node> {
        let i = self.at_index(cx)?;
        let n = &cx.vault.notes[i];
        let small = |t: String| text(t).style("small");
        let mut all = Vec::new();
        if self.picked.len() > 1 {
            let many = format!(
                "{} notes picked: right-click one for what to do with them. Esc lets them go.",
                self.picked.len()
            );
            all.push(small(many).colour("accent"));
        }
        if let Some(p) = self.picture(i, cx) {
            let picture = Node::new("image").prop("path", p).prop("fit", "cover");
            all.push(picture.height(140.).prop("rounded", true));
        }
        all.push(heading(3, n.stem.clone()));
        let traits: Vec<String> = n.components.iter().map(|c| browse::label(c)).collect();
        all.push(small(traits.join(", ")).colour("accent"));
        for c in &self.out.columns {
            let values = browse::cell_values(n, &c.field);
            if values.is_empty() {
                continue;
            }
            let mut line = vec![small(format!("{}:", c.label)).muted()];
            // A value that can be picked narrows to it.
            let picks = matches!(c.kind, Kind::Link | Kind::Enum);
            let mut seen = std::collections::BTreeSet::new();
            for v in values.into_iter().filter(|v| seen.insert(v.clone())) {
                line.push(if picks {
                    button(format!("value:{}:{v}", c.field), v).style("link").small()
                } else {
                    small(v)
                });
            }
            all.push(row(line).prop("wrap", true).gap(4.));
        }
        let opening = crate::notes::opening(&n.body);
        if !opening.is_empty() {
            all.push(text(opening));
        }
        all.push(row([button("open-note", "Open note").small()]));
        self.like_this(i, cx, &mut all);
        Some(scroll("details", all).width(260.).pad(8.).gap(4.))
    }

    fn like_this(&self, i: usize, cx: &Cx, all: &mut Vec<Node>) {
        let like = browse::more_like(&ctx(cx, &self.config), i, 8);
        if like.is_empty() {
            return;
        }
        all.push(text("MORE LIKE THIS").style("small").muted());
        for (j, shared) in like {
            let other = &cx.vault.notes[j];
            let why = shared
                .iter()
                .map(|s| format!("same {}", browse::label(s).to_lowercase()))
                .collect::<Vec<_>>()
                .join(", ");
            all.push(
                column([
                    text(other.stem.clone()).prop("lines", 1),
                    text(why).style("small").muted().prop("lines", 1),
                ])
                .key(format!("like:{}", other.rel))
                .prop("clicks", true)
                .prop("pad-x", 4)
                .prop("pad-y", 2)
                .prop("rounded", true),
            );
        }
        let narrow = button("narrow-like", "Show everything like this");
        all.push(row([narrow.style("ghost").small()]));
    }

    /// Narrow to the note's trait and its links.
    pub(super) fn narrow_like(&mut self, cx: &Cx) {
        let Some(i) = self.at_index(cx) else { return };
        let n = &cx.vault.notes[i];
        let mut state = State {
            traits: n.components.first().cloned().into_iter().collect(),
            mode: self.state.mode,
            ..State::default()
        };
        for c in self.out.columns.iter().filter(|c| c.kind == Kind::Link) {
            for v in browse::cell_values(n, &c.field) {
                state.add(&c.field, &v);
            }
        }
        self.set_state(state, cx);
    }

    /// A click in "more like this" picks as one in the results does, though the note may not be
    /// among them.
    pub(super) fn pick(&mut self, rel: &str, c: &Click, cx: &mut Cx) {
        // The first click of two already changed the list, so the second lands on another note.
        if c.count > 1 {
            return cx.same();
        }
        let rel = rel.to_string();
        if c.middle {
            if let Some(i) = cx.vault.index_of(&rel) {
                cx.open_as(i, true, false);
            }
            return;
        }
        if c.mods.shift {
            let run = self.run_to(&rel, cx);
            if !c.mods.ctrl {
                self.picked.clear();
            }
            self.picked.retain(|r| !run.contains(r));
            self.picked.extend(run);
        } else if c.mods.ctrl {
            if self.picked.contains(&rel) {
                self.picked.retain(|r| *r != rel);
            } else {
                self.picked.push(rel.clone());
            }
        } else {
            self.picked = vec![rel.clone()];
        }
        self.at = Some(rel);
    }

    /// The results from the note in Details to `rel`, whichever comes first.
    fn run_to(&self, rel: &str, cx: &Cx) -> Vec<String> {
        let shown: Vec<&String> = (self.out.results.iter())
            .map(|&i| &cx.vault.notes[i].rel)
            .collect();
        let place = |r: &str| shown.iter().position(|s| *s == r);
        match (self.at.as_deref().and_then(place), place(rel)) {
            (Some(a), Some(b)) => {
                let mut run: Vec<String> = shown[a.min(b)..=a.max(b)].iter().map(|s| s.to_string()).collect();
                if b < a {
                    run.reverse();
                }
                run
            }
            _ => vec![rel.to_string()],
        }
    }
}
