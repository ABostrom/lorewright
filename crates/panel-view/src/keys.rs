//! The panel's own keyboard commands ([`PanelSpec::keys`]), as key bindings that hold while the
//! panel has the keyboard.

use std::collections::BTreeSet;

use gpui_kit::*;
use lorewright_panel::{Event, PanelSpec};

use crate::canvas::Canvas;
use crate::view::PanelView;

/// Sends the panel one of its commands. `typed` is set for keys that write something, which an
/// input keeps for itself.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = lorewright_panels, no_json)]
pub(crate) struct PanelCommand {
    command: SharedString,
    typed: bool,
    /// Escape, which gives up what was typed rather than being done with it.
    escape: bool,
}

actions!(lorewright_cells, [NextCell, CellBefore]);

/// What a table one types in binds Tab in.
pub(crate) const CELLS: &str = "PanelCells";

/// The roles whose keys are bound: once each, however often their panel is made.
#[derive(Default)]
struct Bound(BTreeSet<&'static str>);
impl Global for Bound {}

/// What a role's keys are bound in.
pub(crate) fn context(role: &str) -> String {
    let role: String = role
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    format!("Panel_{role}")
}

pub(crate) fn bind(spec: &PanelSpec, cx: &mut App) {
    if !cx.default_global::<Bound>().0.insert(spec.role) {
        return;
    }
    let context = context(spec.role);
    let mut bindings = vec![
        KeyBinding::new("tab", NextCell, Some(CELLS)),
        KeyBinding::new("shift-tab", CellBefore, Some(CELLS)),
    ];
    for (keys, command) in spec.keys {
        // A panel says Ctrl for the key that is Cmd on a Mac. Kept for good, once for each role.
        let keys: &'static str = if cfg!(target_os = "macos") {
            keys.replace("ctrl-", "cmd-").leak()
        } else {
            keys
        };
        let strokes: Result<Vec<Keystroke>, _> = keys.split_whitespace().map(Keystroke::parse).collect();
        let Ok(strokes) = strokes else {
            log::warn!("the panel '{}' has a key '{keys}' that isn't one", spec.role);
            continue;
        };
        let action = PanelCommand {
            command: (*command).into(),
            typed: strokes.iter().all(writes),
            escape: strokes.iter().any(|k| k.key == "escape"),
        };
        bindings.push(KeyBinding::new(keys, action, Some(&context)));
    }
    cx.bind_keys(bindings);
}

/// The keys a panel writes on a button (`Ctrl G`), as this computer has them.
pub(crate) fn said(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Ctrl", "Cmd").replace("Alt", "Option")
    } else {
        keys.into()
    }
}

/// Whether a key does something in a text box: a letter, or one like Backspace.
fn writes(k: &Keystroke) -> bool {
    let m = &k.modifiers;
    !(m.control || m.platform || m.alt || m.function) && !is_function_key(&k.key) && k.key != "escape"
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
}

impl PanelView {
    pub(crate) fn on_command(&mut self, a: &PanelCommand, window: &mut Window, cx: &mut Context<Self>) {
        if a.typed && self.controls.typing(window, cx) {
            cx.propagate();
            return;
        }
        let (key, shape) = self.keyboard_at(window, cx);
        let name = a.command.to_string();
        if !a.escape {
            self.finish_all(None, cx);
        }
        self.send(Event::command(name, key, shape), cx);
    }

    /// The widget that has the keyboard, and on a canvas the shape.
    fn keyboard_at(&self, window: &Window, cx: &App) -> (String, String) {
        let on_canvas = |c: &Entity<Canvas>| c.focus_handle(cx).contains_focused(window, cx);
        if let Some((key, c)) = self.canvases.iter().find(|(_, c)| on_canvas(c)) {
            return (key.clone(), c.read(cx).focused().unwrap_or_default().into());
        }
        let list = self.lists.iter().find(|(_, l)| l.focus.is_focused(window));
        let key = match list {
            Some((key, _)) => Some(key.clone()),
            None => self.controls.focused(window, cx),
        };
        (key.unwrap_or_default(), String::new())
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn only_keys_that_write_are_left_to_an_input() {
        let of = |k: &'static str| writes(&Keystroke::parse(k).unwrap());
        for k in ["n", "shift-n", "delete", "backspace", "space", "left"] {
            assert!(of(k), "{k}");
        }
        for k in ["ctrl-z", "alt-left", "f2", "escape"] {
            assert!(!of(k), "{k}");
        }
    }
}
