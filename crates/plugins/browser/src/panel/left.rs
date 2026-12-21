//! The left column: ways in (one per trait), the saved views, and the tags.

use lorewright_core::browse;
use lorewright_panel::*;

use super::Browser;

/// A line of the column that takes clicks, lit when it is `on`.
fn way(key: String, label: String, count: Option<usize>, on: bool) -> Node {
    let count = count.map(|n| text(n.to_string()).style("small").muted());
    let label = text(label).prop("lines", 1).grow();
    row([label].into_iter().chain(count))
        .key(key)
        .prop("clicks", true)
        .prop("pad-x", 8)
        .prop("pad-y", 2)
        .gap(4.)
        .align("center")
        .prop("rounded", true)
        .when(on, |r| r.background("accent"))
}

impl Browser {
    /// A section's heading, which folds it away: the tag list can run to hundreds.
    fn section(&self, title: &str) -> Node {
        let arrow = if self.is_folded(title) { "▸" } else { "▾" };
        row([text(format!("{arrow} {title}")).style("small").muted()])
            .key(format!("fold:{title}"))
            .prop("clicks", true)
            .prop("pad-x", 8)
            .prop("pad-y", 4)
    }

    fn is_folded(&self, title: &str) -> bool {
        self.folded.contains(title)
    }

    pub(super) fn left(&self, cx: &Cx) -> Node {
        let mut all = vec![self.section("TRAITS")];
        if !self.is_folded("TRAITS") {
            let on = &self.state.traits;
            let count = Some(cx.vault.notes.len());
            all.push(way("way-all".into(), "All notes".into(), count, on.is_empty()));
            all.extend(self.traits.iter().map(|(t, n)| {
                let lit = matches!(on.as_slice(), [one] if one.eq_ignore_ascii_case(t));
                way(format!("way:{t}"), browse::label(t), Some(*n), lit)
            }));
        }
        all.push(self.section("SAVED VIEWS"));
        if !self.is_folded("SAVED VIEWS") {
            self.views(cx, &mut all);
        }
        // Every tag among what the other filters leave; a click narrows to it, and several are "any
        // of". Nested tags read in full: `place/ruin`.
        if !self.tags.is_empty() {
            all.push(self.section("TAGS"));
            let active = self.state.values("tags");
            for t in &self.tags {
                let on = active.iter().any(|a| a.eq_ignore_ascii_case(t));
                // Folded, the tags in use stay in reach.
                if on || !self.is_folded("TAGS") {
                    all.push(way(format!("tag:{t}"), format!("#{t}"), None, on));
                }
            }
        }
        scroll("ways-in", all).width(190.).pad(4.).gap(2.)
    }

    fn views(&self, cx: &Cx, all: &mut Vec<Node>) {
        let views = cx.saved_views();
        if views.list.is_empty() {
            let hint = text("None yet. Narrow, then Save view.").style("small");
            all.push(hint.muted().prop("pad-x", 8));
        }
        for (k, v) in views.list.iter().enumerate() {
            let on = views.loaded() == Some(k);
            // A loaded view the browser has moved away from reads "Name •", and Update lights up.
            let changed = on && self.view_changed(v);
            let name = v.name.clone() + if changed { " •" } else { "" };
            all.push(way(format!("view:{k}"), name, None, on));
            if !on {
                continue;
            }
            let act = |id: &str, label: &str| button(format!("{id}:{k}"), label).style("ghost").small();
            let update = act("v-upd", "Update")
                .style(if changed { "primary" } else { "ghost" })
                .tip("Write the current view over this one");
            let rest = [
                act("v-ren", "Rename"),
                act("v-cln", "Clone"),
                act("v-del", "Delete"),
            ];
            all.push(
                row([update].into_iter().chain(rest))
                    .prop("wrap", true)
                    .gap(2.)
                    .prop("pad-x", 8),
            );
        }
        if let Some((_, v)) = &views.deleted {
            let undo = format!("Undo delete of “{}”", v.name);
            all.push(button("undo-delete", undo).style("ghost").small());
        }
    }
}
