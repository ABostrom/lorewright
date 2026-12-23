//! Every named command in the app, in one table: its id (kept in the config), what the palette
//! calls it, and its default keys. The palette lists them, the keymap is built from them, and the
//! Settings page rebinds them. A user's keys are kept in the app's config file, not the vault.

use std::collections::BTreeMap;

use gpui_kit::{Action, App, KeyBinding, NoAction};

use crate::editor::{GoToHeading, NoteFromSelection};
use crate::{
    Back, CheckForUpdates, CloseTab, CommandPalette, CycleMode, DeleteNote, ExampleVault, Forward,
    ImportNotes, NewNote, NewTab, NewVault, NextPanel, OpenPlugins, OpenProblems, OpenSettings, OpenSwitcher,
    OpenVault, PreviousPanel, QuickNewNote, Quit, RenameNote, Save, SearchNotes, SetUpVault, ToggleTopBar,
    UndoChange, ZoomIn, ZoomOut, ZoomReset,
};

pub struct Cmd {
    /// Stable name, as kept in the config: `note.new`.
    pub id: &'static str,
    pub label: &'static str,
    /// Default keys, in GPUI's spelling. `secondary` is Ctrl, or Cmd on a Mac.
    pub keys: &'static [&'static str],
    pub action: fn() -> Box<dyn Action>,
}

/// Option and an arrow move by a word on a Mac, where Back and Forward are Cmd [ and Cmd ].
const BACK: &str = if cfg!(target_os = "macos") {
    "secondary-["
} else {
    "alt-left"
};
const FORWARD: &str = if cfg!(target_os = "macos") {
    "secondary-]"
} else {
    "alt-right"
};

macro_rules! cmd {
    ($id:literal, $label:literal, [$($k:expr),*], $a:expr) => {
        Cmd { id: $id, label: $label, keys: &[$($k),*], action: || Box::new($a) }
    };
}

pub const COMMANDS: &[Cmd] = &[
    cmd!(
        "note.go",
        "Go to note",
        ["secondary-k", "secondary-p"],
        OpenSwitcher
    ),
    cmd!(
        "note.search",
        "Search inside notes",
        ["secondary-shift-f"],
        SearchNotes
    ),
    cmd!("note.new", "New note", ["secondary-n"], NewNote),
    cmd!("note.quick", "Quick new note (type kind: name)", [], QuickNewNote),
    cmd!("note.rename", "Rename this note", ["f2"], RenameNote),
    cmd!("note.delete", "Delete this note", [], DeleteNote),
    cmd!("note.save", "Save", ["secondary-s"], Save),
    cmd!(
        "note.mode",
        "Preview, Live, Split or Markdown",
        ["secondary-e"],
        CycleMode
    ),
    cmd!(
        "note.heading",
        "Go to a heading",
        ["secondary-shift-o"],
        GoToHeading
    ),
    cmd!(
        "note.from_selection",
        "Turn selected text into a note",
        ["secondary-shift-n"],
        NoteFromSelection
    ),
    cmd!("tab.new", "Open this note in a new tab", ["secondary-t"], NewTab),
    cmd!("tab.close", "Close this note tab", ["secondary-w"], CloseTab),
    cmd!("focus.next", "Move to the next panel", ["f6"], NextPanel),
    cmd!(
        "focus.previous",
        "Move to the previous panel",
        ["shift-f6"],
        PreviousPanel
    ),
    cmd!("history.back", "Back", [BACK], Back),
    cmd!("history.forward", "Forward", [FORWARD], Forward),
    cmd!("change.undo", "Undo last change", ["secondary-alt-z"], UndoChange),
    cmd!(
        "app.palette",
        "Command palette",
        ["secondary-shift-p"],
        CommandPalette
    ),
    cmd!("app.settings", "Settings", ["secondary-,"], OpenSettings),
    cmd!("app.problems", "Problems", ["secondary-shift-m"], OpenProblems),
    cmd!("app.plugins", "Plugins", ["secondary-shift-x"], OpenPlugins),
    cmd!(
        "view.bigger",
        "Bigger text",
        ["secondary-=", "secondary-+"],
        ZoomIn
    ),
    cmd!("view.smaller", "Smaller text", ["secondary--"], ZoomOut),
    cmd!("view.reset", "Text size as set", ["secondary-0"], ZoomReset),
    cmd!(
        "view.top_bar",
        "Show or hide the top bar",
        ["secondary-shift-b"],
        ToggleTopBar
    ),
    cmd!("app.check_updates", "Check for updates", [], CheckForUpdates),
    cmd!("vault.open", "Open vault", ["secondary-o"], OpenVault),
    cmd!("vault.new", "New vault", [], NewVault),
    cmd!("vault.example", "Try the example world", [], ExampleVault),
    cmd!("vault.setup", "Set up this vault", [], SetUpVault),
    cmd!("vault.import", "Import from another program", [], ImportNotes),
    cmd!("app.quit", "Quit", ["secondary-q"], Quit),
];

/// The keys a command has now: the user's, or the defaults.
pub fn keys_of(cmd: &Cmd, user: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    match user.get(cmd.id) {
        Some(k) => k.clone(),
        None => cmd.keys.iter().map(|k| k.to_string()).collect(),
    }
}

/// `secondary-shift-p` as people write it: `Ctrl Shift P` (`Cmd Shift P` on a Mac).
pub fn shown(keys: &str) -> String {
    let mac = cfg!(target_os = "macos");
    keys.split(' ')
        .map(|stroke| {
            // A lone `-` (or a trailing one, as in `ctrl--`) is the key itself.
            let mut parts: Vec<&str> = Vec::new();
            let mut rest = stroke;
            while let Some((head, tail)) = rest.split_once('-') {
                if tail.is_empty() {
                    break;
                }
                parts.push(head);
                rest = tail;
            }
            parts.push(rest);
            parts
                .into_iter()
                .map(|p| match p {
                    "secondary" if mac => "Cmd".to_string(),
                    "secondary" | "ctrl" => "Ctrl".to_string(),
                    "cmd" => "Cmd".to_string(),
                    "alt" if mac => "Option".to_string(),
                    "alt" => "Alt".to_string(),
                    "shift" => "Shift".to_string(),
                    k if k.chars().count() == 1 => k.to_uppercase(),
                    k => {
                        let mut c = k.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" then ")
}

/// A command's default keys, as people write them, for a button's or a message's words.
pub fn usual(id: &str) -> String {
    let cmd = COMMANDS.iter().find(|c| c.id == id);
    let keys = cmd.and_then(|c| c.keys.first());
    keys.map(|k| shown(k)).unwrap_or_default()
}

/// Turn what someone typed in Settings (`Ctrl Shift K`, `ctrl-shift-k`, `Alt+Left`) into GPUI's
/// spelling, or say why not.
pub fn parse(typed: &str) -> Result<String, String> {
    let strokes = typed
        .split(" then ")
        .map(parse_stroke)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(strokes.join(" "))
}

/// Several keys for one command, as typed in Settings: `Ctrl K or Ctrl P`. Empty means none.
pub fn parse_list(typed: &str) -> Result<Vec<String>, String> {
    typed
        .split(" or ")
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(parse)
        .collect()
}

/// A command's keys as Settings shows them.
pub fn shown_list(keys: &[String]) -> String {
    keys.iter().map(|k| shown(k)).collect::<Vec<_>>().join(" or ")
}

fn parse_stroke(typed: &str) -> Result<String, String> {
    let t = typed.trim();
    if t.is_empty() {
        return Err("Type keys, like Ctrl Shift K".into());
    }
    // The minus key itself, last (`Ctrl -`, `ctrl--`): split it off before splitting on `-`.
    let (body, minus) = match t.strip_suffix('-') {
        Some(b) if !b.is_empty() => (b.trim_end_matches(['+', ' ', '-']), true),
        _ => (t, false),
    };
    let mut words: Vec<String> = body
        .split(|c: char| c == '+' || c.is_whitespace() || c == '-')
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect();
    if minus {
        words.push("-".into());
    }
    let mut mods = Vec::new();
    let mut key = None;
    for w in words {
        let m = match w.as_str() {
            "ctrl" | "control" => Some("ctrl"),
            "cmd" | "command" | "super" | "win" => Some("cmd"),
            "alt" | "option" | "opt" => Some("alt"),
            "shift" => Some("shift"),
            "mod" | "secondary" => Some("secondary"),
            _ => None,
        };
        match m {
            Some(m) if !mods.contains(&m) => mods.push(m),
            Some(_) => {}
            None if key.is_none() => key = Some(w),
            None => return Err("Only one key besides Ctrl, Alt, Shift or Cmd".into()),
        }
    }
    let Some(key) = key else {
        return Err("Add a key, not just Ctrl, Alt or Shift".into());
    };
    let key = match key.as_str() {
        "esc" => "escape".to_string(),
        "del" => "delete".to_string(),
        "return" => "enter".to_string(),
        _ => key,
    };
    mods.push(key.as_str());
    Ok(mods.join("-"))
}

/// Bind every command to its keys (the user's where set). Default keys a user moved off a
/// command are switched off.
pub fn bind(user: &BTreeMap<String, Vec<String>>, cx: &mut App) {
    let mut bindings = Vec::new();
    for cmd in COMMANDS {
        if user.contains_key(cmd.id) {
            bindings.extend(switched_off(cmd.keys.iter().copied(), cx));
        }
        bindings.extend(bound(cmd, &keys_of(cmd, user), cx));
    }
    cx.bind_keys(bindings);
}

/// Change one command's keys while the app runs: the old ones stop working straight away.
/// Later bindings win in GPUI's keymap, so the old keys are bound to nothing, then the new ones.
pub fn rebind(cmd: &Cmd, old: &[String], new: &[String], cx: &mut App) {
    let mut bindings: Vec<KeyBinding> = switched_off(old.iter().map(String::as_str), cx).collect();
    bindings.extend(bound(cmd, new, cx));
    cx.bind_keys(bindings);
    crate::mac::menus(cx);
}

fn switched_off<'a>(keys: impl Iterator<Item = &'a str>, cx: &App) -> impl Iterator<Item = KeyBinding> {
    keys.filter_map(|k| KeyBinding::load(k, Box::new(NoAction), None, false, None, cx).ok())
        .collect::<Vec<_>>()
        .into_iter()
}

fn bound(cmd: &Cmd, keys: &[String], cx: &App) -> Vec<KeyBinding> {
    keys.iter()
        .filter_map(
            |k| match KeyBinding::load(k, (cmd.action)(), None, false, None, cx) {
                Ok(b) => Some(b),
                Err(e) => {
                    log::warn!("keys {k} for {} not used: {e}", cmd.id);
                    None
                }
            },
        )
        .collect()
}

/// Which command already has these keys, if any (to warn about a clash).
pub fn taken_by(keys: &str, except: &str, user: &BTreeMap<String, Vec<String>>) -> Option<&'static Cmd> {
    COMMANDS
        .iter()
        .filter(|c| c.id != except)
        .find(|c| keys_of(c, user).iter().any(|k| k == keys))
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, parse, parse_list, shown};

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = COMMANDS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len());
    }

    #[test]
    fn typed_keys_are_read() {
        assert_eq!(parse("Ctrl Shift K").unwrap(), "ctrl-shift-k");
        assert_eq!(parse("alt+Left").unwrap(), "alt-left");
        assert_eq!(parse("F2").unwrap(), "f2");
        assert_eq!(parse("ctrl -").unwrap(), "ctrl--");
        assert!(parse("Ctrl Shift").is_err());
        assert!(parse("ctrl a b").is_err());
        assert_eq!(parse("Ctrl ,").unwrap(), "ctrl-,");
        assert_eq!(parse("Ctrl K then Ctrl S").unwrap(), "ctrl-k ctrl-s");
        assert_eq!(parse_list("Ctrl K or Ctrl P").unwrap(), ["ctrl-k", "ctrl-p"]);
        assert!(parse_list(" ").unwrap().is_empty());
    }

    #[test]
    fn keys_are_shown_as_people_write_them() {
        if !cfg!(target_os = "macos") {
            assert_eq!(shown("secondary-shift-p"), "Ctrl Shift P");
            assert_eq!(shown("ctrl--"), "Ctrl -");
            assert_eq!(shown("alt-left"), "Alt Left");
        }
        assert_eq!(shown("f2"), "F2");
        let main = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        assert_eq!(super::usual("note.go"), format!("{main} K"));
    }
}
