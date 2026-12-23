//! What a Mac expects of an app and other systems don't: a menu bar at the top of the screen, and
//! finding programs such as git for itself. Elsewhere these do nothing.

use gpui_kit::component::input;
use gpui_kit::{Action, App, Menu, MenuItem, OsAction, SystemMenuType, actions};

use crate::commands::COMMANDS;

actions!(lorewright, [Hide, HideOthers, ShowAll]);

/// Where Homebrew, MacPorts and Cargo put programs. An app opened from the Dock or Finder gets a
/// PATH without them, so git's own helpers (gh, git-lfs) and cargo wouldn't be found.
const USUAL: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"];

/// Look for programs where a terminal would. Call it first, before anything starts a thread.
pub fn find_programs() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<_> = std::env::split_paths(&path).collect();
    let cargo = dirs::home_dir().map(|h| h.join(".cargo/bin"));
    let more = USUAL.iter().map(Into::into).chain(cargo);
    // Before the system's, as in a terminal: /usr/bin/git only offers to install Apple's developer
    // tools until they are there.
    let new: Vec<_> = more.filter(|d| d.is_dir() && !dirs.contains(d)).collect();
    dirs.splice(0..0, new);
    if let Ok(path) = std::env::join_paths(dirs) {
        // SAFETY: called from `main` while the app has only the one thread.
        unsafe { std::env::set_var("PATH", path) };
    }
}

/// The command `id` as a menu item, under its name in the palette.
fn item(id: &str) -> MenuItem {
    let cmd = COMMANDS.iter().find(|c| c.id == id).expect("a command");
    boxed(cmd.label, (cmd.action)())
}

fn boxed(name: &'static str, action: Box<dyn Action>) -> MenuItem {
    MenuItem::Action {
        name: name.into(),
        action,
        os_action: None,
        checked: false,
        disabled: false,
    }
}

/// The vaults opened on this computer, the last used first.
fn vaults() -> Vec<MenuItem> {
    (crate::config::vaults().into_iter())
        .map(|root| MenuItem::Action {
            name: crate::vaults::name(&root).into(),
            action: Box::new(crate::vaults::SwitchVault { root }),
            os_action: None,
            checked: false,
            disabled: false,
        })
        .collect()
}

fn all() -> Vec<Menu> {
    let line = MenuItem::separator;
    vec![
        Menu::new("Lorewright").items([
            item("app.settings"),
            item("app.plugins"),
            item("app.check_updates"),
            line(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            line(),
            MenuItem::action("Hide Lorewright", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            line(),
            boxed("Quit Lorewright", Box::new(crate::Quit)),
        ]),
        Menu::new("File").items([
            item("note.new"),
            item("vault.new"),
            item("vault.open"),
            MenuItem::submenu(Menu::new("Switch Vault").items(vaults())),
            line(),
            item("tab.new"),
            item("tab.close"),
            line(),
            item("note.save"),
            item("note.rename"),
            item("note.delete"),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            item("change.undo"),
            line(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            line(),
            item("note.search"),
        ]),
        Menu::new("View").items([
            item("app.palette"),
            item("note.mode"),
            item("view.top_bar"),
            line(),
            item("view.bigger"),
            item("view.smaller"),
            item("view.reset"),
        ]),
        Menu::new("Go").items([
            item("history.back"),
            item("history.forward"),
            line(),
            item("note.go"),
            item("note.heading"),
            item("focus.next"),
            item("focus.previous"),
        ]),
    ]
}

/// Put up the menu bar, with the keys each command has now.
pub fn menus(cx: &mut App) {
    if cfg!(target_os = "macos") {
        cx.set_menus(all());
    }
}

/// What the menu bar's own items do. Once, at the start.
pub fn init(cx: &mut App) {
    if !cfg!(target_os = "macos") {
        return;
    }
    cx.bind_keys([
        gpui_kit::KeyBinding::new("cmd-h", Hide, None),
        gpui_kit::KeyBinding::new("cmd-alt-h", HideOthers, None),
    ]);
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    menus(cx);
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_menu_item_is_a_command() {
        assert_eq!(super::all().len(), 5);
    }
}
