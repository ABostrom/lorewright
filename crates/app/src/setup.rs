//! Starting out: a new vault, the example world, and giving an existing folder of plain notes its
//! traits. Setting up writes `.types/` and nothing else unless folders are ticked, whose notes then
//! get a trait in one step that Undo takes back.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::Gate;
use lorewright_starter::{EXAMPLE_FOLDER, Suggestion};

use crate::state::{Change, Lore};

/// The kinds of vault offered: preset, name, and what it is for.
const KINDS: &[(&str, &str, &str)] = &[
    (
        "lore",
        "A world",
        "People, places, factions and events, with a map, a timeline and family trees.",
    ),
    (
        "wiki",
        "A wiki",
        "Pages, guides and decisions, for a team, a project or your own notes.",
    ),
];

/// Where the example world goes.
fn example_folder() -> Option<PathBuf> {
    let home = dirs::document_dir().or_else(dirs::home_dir)?;
    Some(home.join(EXAMPLE_FOLDER))
}

/// Open the example world, making it first if it isn't there. One already there is opened as the
/// user left it.
pub fn try_example(lore: &Entity<Lore>, window: &mut Window, cx: &mut App) {
    let made = example_folder()
        .ok_or_else(|| "there is no Documents folder".to_string())
        .and_then(|at| {
            if !lorewright_starter::has_traits(&at) {
                lorewright_starter::example(&at)?;
            }
            Ok(at)
        });
    match made {
        Ok(at) => {
            lore.update(cx, |l, cx| l.open_vault(&at, cx));
            window.push_notification(format!("The example world is in {}", at.display()), cx);
        }
        Err(e) => window.push_notification(format!("Couldn't make the example world: {e}"), cx),
    }
}

/// What to open once the vault is set up.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Next {
    /// The New note dialog, in a vault with no notes.
    #[default]
    NewNote,
    Import,
}

pub struct Setup {
    lore: Entity<Lore>,
    next: Next,
    preset: &'static str,
    /// The folders the preset's traits fit, and whether each is to get them.
    found: Vec<(Suggestion, bool)>,
    /// How many notes have no trait.
    plain: usize,
    error: Option<String>,
}

impl Setup {
    fn new(lore: Entity<Lore>, next: Next, cx: &App) -> Self {
        let plain = lore
            .read(cx)
            .vault
            .as_ref()
            .map_or(0, |v| v.notes.iter().filter(|n| n.traits.is_empty()).count());
        let mut this = Setup {
            lore,
            next,
            preset: KINDS[0].0,
            found: Vec::new(),
            plain,
            error: None,
        };
        this.choose(KINDS[0].0, cx);
        this
    }

    fn choose(&mut self, preset: &'static str, cx: &App) {
        self.preset = preset;
        let l = self.lore.read(cx);
        let found = l.vault.as_ref().map(|v| lorewright_starter::suggest(v, preset));
        self.found = (found.into_iter().flatten())
            .map(|s| (s.clone(), s.sure))
            .collect();
    }

    /// The ticked folders' notes, with the trait each gets.
    fn chosen(&self) -> Vec<(String, String)> {
        (self.found.iter().filter(|(_, on)| *on))
            .flat_map(|(s, _)| s.notes.iter().map(|n| (n.clone(), s.trait_.to_string())))
            .collect()
    }

    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        if let Err(e) = lorewright_starter::write(&root, self.preset, true, false) {
            self.error = Some(e);
            cx.notify();
            return;
        }
        let chosen = self.chosen();
        let lore = self.lore.clone();
        lore.update(cx, |l, cx| l.open_vault(&root, cx));
        window.close_dialog(cx);
        let empty = lore.read(cx).vault.as_ref().is_some_and(|v| v.notes.is_empty());
        // The dialog on its way out takes the focus with it.
        if self.next == Next::Import {
            let lore = lore.clone();
            window.defer(cx, move |window, cx| crate::import::open(lore, window, cx));
        } else if empty {
            window.defer(cx, move |window, cx| {
                crate::new_note::open(lore, None, window, cx)
            });
            return;
        }
        if chosen.is_empty() {
            if self.next == Next::Import {
                return;
            }
            window.push_notification("The vault is set up. Your notes are as they were.", cx);
            return;
        }
        let change = Change {
            // The notes' links may not suit their new fields yet; that is for the problems list.
            gate: Gate::Warn,
            go_to_new: false,
            ..Change::new("give notes their traits")
        };
        let count = chosen.len();
        crate::note_actions::make(
            &lore,
            change,
            move |ops| {
                for (note, trait_) in &chosen {
                    ops.retype(note, std::slice::from_ref(trait_), &[])?;
                }
                Ok(())
            },
            window,
            cx,
            move |result, window, cx| {
                let said = match result {
                    Ok(_) => format!(
                        "{} a trait. Undo last change ({}) takes that back.",
                        if count == 1 {
                            "1 note got".into()
                        } else {
                            format!("{count} notes got")
                        },
                        crate::commands::usual("change.undo")
                    ),
                    Err(e) => format!("The vault is set up, but no note was changed: {e}"),
                };
                window.push_notification(said, cx);
            },
        );
    }
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let quiet = |s: String| div().text_sm().text_color(theme.muted_foreground).child(s);
        let about = KINDS.iter().find(|k| k.0 == self.preset).map_or("", |k| k.2);
        let kinds = h_flex().gap_2().children(KINDS.iter().map(|(preset, name, _)| {
            Button::new(SharedString::from(format!("kind-{preset}")))
                .map(|b| {
                    if self.preset == *preset {
                        b.primary()
                    } else {
                        b.outline()
                    }
                })
                .label(*name)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.choose(preset, cx);
                    cx.notify();
                }))
        }));
        let traits = lorewright_starter::traits(self.preset).join(", ");
        let rows = self.found.iter().enumerate().map(|(k, (s, on))| {
            let n = s.notes.len();
            let label = format!(
                "{} ({n} {}): {}",
                s.folder,
                if n == 1 { "note" } else { "notes" },
                s.trait_
            );
            Checkbox::new(("folder", k))
                .label(label)
                .checked(*on)
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    this.found[k].1 = *on;
                    cx.notify();
                }))
        });
        v_flex()
            .gap_3()
            .child(kinds)
            .child(quiet(about.to_string()))
            .child(quiet(format!(
                "Traits say what a note is and give it fields to fill in. This starts you with: {traits}. \
                 Change or add to them any time, in the vault's .types folder."
            )))
            .when(!self.found.is_empty(), |d| {
                d.child(div().text_sm().child("Give the notes in these folders a trait:"))
                    .child(
                        v_flex()
                            .id("setup-folders")
                            .gap_1()
                            .max_h(px(220.))
                            .overflow_y_scroll()
                            .children(rows),
                    )
                    .child(quiet(
                        "It adds a few lines at the top of each note, and leaves your text alone.".into(),
                    ))
            })
            .when(self.plain > 0, |d| {
                d.child(quiet(
                    "Notes without a trait are fine, and stay as they are.".into(),
                ))
            })
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(theme.danger).child(e))
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("setup-cancel")
                            .ghost()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("setup-go")
                            .primary()
                            .label("Set up the vault")
                            .on_click(cx.listener(|this, _, window, cx| this.go(window, cx))),
                    ),
            )
    }
}

/// Offer the open vault its traits.
pub fn open(lore: Entity<Lore>, next: Next, window: &mut Window, cx: &mut App) {
    let Some(root) = lore.read(cx).root() else {
        return;
    };
    if lorewright_starter::has_traits(&root) {
        window.push_notification(
            "This vault is set up already. Its traits are in its .types folder.",
            cx,
        );
        return;
    }
    let view = cx.new(|cx| Setup::new(lore, next, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        let view = view.clone();
        dialog
            .title("What is this vault for?")
            .w(px(560.))
            .on_ok(|_, _, _| false)
            .content(move |content, _, _| content.child(view.clone()))
    });
}

/// The bar over a vault that has no traits, until it is set up or waved away.
pub fn bar(lore: &Entity<Lore>, cx: &App) -> Option<impl IntoElement + use<>> {
    let l = lore.read(cx);
    if !l.offer_setup {
        return None;
    }
    let said = if l.vault.as_ref()?.notes.is_empty() {
        "This folder has no notes yet. Say what the vault is for, then make the first one."
    } else {
        "These are plain notes, and work as they are. Say what they are (a person, a place) and they \
         get fields, a timeline and checks."
    };
    let theme = cx.theme();
    let (go, away) = (lore.clone(), lore.clone());
    Some(
        h_flex()
            .px_2()
            .py_1()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.primary.opacity(0.10))
            .child(Icon::new(IconName::Info).small().text_color(theme.primary))
            .child(div().flex_1().text_sm().child(said))
            .child(
                Button::new("setup-open")
                    .primary()
                    .xsmall()
                    .label("Set up…")
                    .on_click(move |_, window, cx| open(go.clone(), Next::NewNote, window, cx)),
            )
            .child(
                Button::new("setup-away")
                    .ghost()
                    .xsmall()
                    .label("Not now")
                    .tooltip("Leave this vault as it is. The menu still has “Set up this vault…”")
                    .on_click(move |_, _, cx| away.update(cx, |l, cx| l.wave_setup_away(cx))),
            ),
    )
}
