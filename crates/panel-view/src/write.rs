//! Writing what a panel or its job changes. A change that would leave the vault with new problems
//! waits for the user, who sees them first: a plugin can't say it is fine by itself.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::ops::{Change, Ops};
use lorewright_core::{Schema, Vault, check};
use lorewright_plugin_ui::{self as ui, HostRef};

/// Told how it went, once.
pub(crate) type Then = Box<dyn FnOnce(Result<String, String>, &mut Window, &mut App)>;

/// Write `change` as the app writes its own, asking first if the checker finds new errors in it.
pub(crate) fn write(
    host: &HostRef,
    from: &'static str,
    change: Change,
    then: Then,
    window: &mut Window,
    cx: &mut App,
) {
    let refused = match host.run(&change.label, stage(&change), cx) {
        Ok(line) => return then(Ok(line), window, cx),
        Err(why) => why,
    };
    let worse = match host.shared_vault(cx) {
        Some((vault, Some(schema))) => new_errors(&vault, &schema, &change),
        _ => Vec::new(),
    };
    if worse.is_empty() {
        return then(Err(refused), window, cx);
    }
    ask(host.clone(), from, change, worse, then, window, cx);
}

/// Write a change the user has already agreed to, new errors and all.
pub(crate) fn write_warned(host: &HostRef, change: &Change, cx: &mut App) -> Result<String, String> {
    host.run_warned(&change.label, stage(change), cx)
}

fn stage(change: &Change) -> ui::Change<'static> {
    let change = change.clone();
    Box::new(move |ops| ops.stage(change))
}

/// What the checker would find after `change` that it doesn't find now: the note and what is wrong.
fn new_errors(vault: &Vault, schema: &Schema, change: &Change) -> Vec<String> {
    let mut ops = Ops::new(vault, Some(schema), change.label.clone());
    if ops.stage(change.clone()).is_err() {
        return Vec::new();
    }
    let errors = |vault: &Vault| -> Vec<String> {
        let found = check::check(vault, schema);
        let errors = found.into_values().flatten().filter(|f| !f.warning);
        errors
            .map(|f| match f.rel.rsplit('/').next() {
                Some(name) if !name.is_empty() => {
                    format!("{}: {}", name.trim_end_matches(".md"), f.message)
                }
                _ => f.message,
            })
            .collect()
    };
    let before: HashSet<String> = errors(vault).into_iter().collect();
    let mut after = errors(&ops.so_far());
    after.retain(|e| !before.contains(e));
    after
}

/// The most problems listed one by one.
const LISTED: usize = 8;

fn ask(
    host: HostRef,
    from: &'static str,
    change: Change,
    worse: Vec<String>,
    then: Then,
    window: &mut Window,
    cx: &mut App,
) {
    let then = Rc::new(Cell::new(Some(then)));
    let go = {
        let then = then.clone();
        Rc::new(move |window: &mut Window, cx: &mut App| {
            // Taken first: closing the dialog says no for whoever is still waiting.
            let Some(then) = then.take() else { return };
            window.close_dialog(cx);
            let result = write_warned(&host, &change, cx);
            then(result, window, cx);
        })
    };
    let title = match worse.len() {
        1 => "This adds a problem to your notes".to_string(),
        n => format!("This adds {n} problems to your notes"),
    };
    let more = worse.len().saturating_sub(LISTED);
    window.open_dialog(cx, move |dialog, _, cx| {
        let muted = cx.theme().muted_foreground;
        let (go, then) = (go.clone(), then.clone());
        let lines = worse.iter().take(LISTED).cloned();
        dialog
            .title(title.clone())
            .w(px(480.))
            .child(
                v_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(muted).child(format!(
                        "{from} wants to make a change that the checker objects to:"
                    )))
                    .children(lines.map(|l| div().child(format!("• {l}"))))
                    .when(more > 0, |d| {
                        d.child(div().text_color(muted).child(format!("and {more} more")))
                    }),
            )
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("leave")
                            .small()
                            .label("Don't change it")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("anyway")
                            .debug_selector(|| "anyway".into())
                            .small()
                            .danger()
                            .label("Change it anyway")
                            .on_click(move |_, window, cx| go(window, cx)),
                    ),
            )
            .on_close(move |_, window, cx| {
                if let Some(then) = then.take() {
                    then(Err("Nothing was changed".into()), window, cx);
                }
            })
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use lorewright_core::Note;

    use super::*;

    #[test]
    fn only_new_errors_are_shown() {
        use check::{Cx, Finding, Rule};
        /// Finds every note that says "bad".
        struct Bad;
        impl Rule for Bad {
            fn kind(&self) -> &'static str {
                "bad"
            }
            fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
                let bad = cx.vault.notes.iter().filter(|n| n.body.contains("bad"));
                out.extend(bad.map(|n| Finding::new(&n.rel, "it is bad".into())));
            }
        }
        let notes = ["A", "B"].map(|n| Note::parse(format!("{n}.md"), if n == "A" { "bad" } else { "good" }));
        let vault = Vault::assemble("".into(), "docs".into(), notes.into(), Vec::new());
        let schema = Schema::default();
        let snap = lorewright_core::snapshot::Snapshot {
            rules: vec![&Bad],
            ..Default::default()
        };
        lorewright_core::snapshot::with(std::sync::Arc::new(snap), || {
            let mut ops = Ops::new(&vault, Some(&schema), "spoil");
            ops.tx_mut().write("B.md", "bad too");
            assert_eq!(new_errors(&vault, &schema, &ops.into_change()), ["B: it is bad"]);
        });
    }
}
