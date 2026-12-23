//! The vaults opened on this computer, to swap between: under the vault's name in the top bar, in the
//! ☰ menu, on the welcome screen and in the command palette. The list is the app's own
//! ([`config::vaults`]); taking a vault off it never touches the vault's folder.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::config;

/// Swap to a vault opened here before.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = lorewright, no_json)]
pub struct SwitchVault {
    pub root: PathBuf,
}

/// Swaps to the vault in a folder.
pub type Swap = Rc<dyn Fn(&Path, &mut Window, &mut App)>;

/// What a vault is called: its folder's name.
pub fn name(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Where a vault is, for telling two of one name apart: the folder it sits in, with the home folder
/// as `~`.
fn place(root: &Path, home: Option<&Path>) -> String {
    let within = root.parent().unwrap_or(root);
    match home.and_then(|h| within.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => within.display().to_string(),
    }
}

/// Every known vault as a menu item, the last used first and the open one ticked. Each but the open
/// one has an × that takes it off the list. `swap` is what choosing one does.
pub fn items(mut menu: PopupMenu, open: Option<&Path>, swap: &Swap) -> PopupMenu {
    let home = dirs::home_dir();
    for root in config::vaults() {
        let here = open.is_some_and(|o| config::same_vault(o, &root));
        let called = name(&root);
        let (label, at) = (called.clone(), place(&root, home.as_deref()));
        // The × is in the row, so a click on it reaches the row next, which closes the menu.
        let off = Rc::new(Cell::new(false));
        let (press, swap) = (off.clone(), swap.clone());
        menu = menu.item(
            PopupMenuItem::element(move |_, cx| {
                let press = press.clone();
                h_flex()
                    .w_full()
                    .gap_4()
                    .justify_between()
                    .child(
                        v_flex().py_1().child(label.clone()).child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(at.clone()),
                        ),
                    )
                    .when(!here, |row| {
                        row.child(
                            Button::new("forget")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip("Take it off this list. The folder and its notes stay")
                                .on_click(move |_, _, _| press.set(true)),
                        )
                    })
            })
            .accessibility_label(called)
            .checked(here)
            .on_click(move |_, window, cx| {
                if off.take() {
                    forget(&root, window, cx)
                } else {
                    swap(&root, window, cx)
                }
            }),
        );
    }
    menu
}

fn forget(root: &Path, window: &mut Window, cx: &mut App) {
    config::forget_vault(root);
    crate::mac::menus(cx);
    window.push_notification(
        format!("{} is off the list. Its folder is as it was.", name(root)),
        cx,
    );
    window.refresh();
}

/// The vault's folder isn't there: it was moved or deleted, or its drive isn't plugged in.
pub fn offer_forget(root: &Path, window: &mut Window, cx: &mut App) {
    let root: Rc<Path> = root.into();
    window.open_dialog(cx, move |dialog, _, _| {
        let (at, gone) = (root.display().to_string(), root.clone());
        dialog
            .title(format!("{} isn't there", name(&root)))
            .w(px(460.))
            .content(move |content, _, cx| {
                content.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "There is no folder at {at} now. If it moved, open it from its new place with \
                             Open vault. If it is on another drive, plug that in and try again."
                        )),
                )
            })
            .footer(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("vault-keep")
                            .ghost()
                            .label("Keep it on the list")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("vault-forget")
                            .primary()
                            .label("Take it off the list")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                forget(&gone, window, cx);
                            }),
                    ),
            )
    });
}

/// The welcome screen's list, for when the last vault couldn't be opened again.
pub fn welcome(swap: &Swap, cx: &App) -> Option<impl IntoElement + use<>> {
    /// As many as fit under the buttons; the rest are in the menu.
    const SHOWN: usize = 6;
    let known = config::vaults();
    if known.is_empty() {
        return None;
    }
    let home = dirs::home_dir();
    let quiet = cx.theme().muted_foreground;
    Some(
        v_flex()
            .pt_4()
            .gap_1()
            .items_center()
            .child(div().text_sm().text_color(quiet).child("Opened before"))
            .children(known.into_iter().take(SHOWN).enumerate().map(|(k, root)| {
                let swap = swap.clone();
                let at = place(&root, home.as_deref());
                Button::new(("welcome-vault", k))
                    .ghost()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(name(&root))
                            .child(div().text_xs().text_color(quiet).child(at)),
                    )
                    .on_click(move |_, window, cx| swap(&root, window, cx))
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::{name, place};
    use std::path::Path;

    #[test]
    fn a_vault_is_named_by_its_folder_and_placed_by_the_one_around_it() {
        let home = Path::new("/home/wren");
        let at = |p: &str| place(Path::new(p), Some(home)).replace('\\', "/");
        assert_eq!(name(Path::new("/home/wren/Worlds/Millford")), "Millford");
        assert_eq!(at("/home/wren/Worlds/Millford"), "~/Worlds");
        assert_eq!(at("/home/wren/Millford"), "~");
        assert_eq!(at("/mnt/usb/Millford"), "/mnt/usb");
        assert_eq!(place(Path::new("/mnt/Millford"), None), "/mnt");
    }
}
