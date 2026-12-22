//! Ctrl K: jump to any note by name, alias or trait. When nothing has the name typed, it offers to
//! make the note (as Obsidian and Notion do); Ctrl N opens it ready to make one.

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::*;

use crate::state::{Change, Lore};

const LIMIT: usize = 60;

pub struct Switcher {
    pub state: Entity<CommandState>,
    lore: Entity<Lore>,
    pub results: Vec<usize>,
    /// Notes it offers to make from what was typed: (traits, name).
    pub create: Vec<(Vec<String>, String)>,
    /// Ctrl N: the offers to make a note come first.
    new_first: bool,
    /// The folder a note made here goes in (under docs/); empty for the vault's top.
    folder: String,
    /// Picking for selected text: the note chosen or made is handed here instead of opened.
    on_pick: Option<OnPick>,
    /// Text that becomes the body of a note made here (the selection being moved out).
    body: Option<String>,
}

/// Called with the name of the note picked or made, when the switcher works for the editor.
pub type OnPick = std::rc::Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// What to offer to make from the query: `settlement: Ashford` makes a settlement; a bare name is
/// offered as the vault's three most used kinds (its first few when none is used yet), and as a
/// plain note where the vault has those. Nothing when the name is taken or no kind fits.
pub fn create_options(lore: &Lore, query: &str) -> Vec<(Vec<String>, String)> {
    let Some(vault) = lore.vault.as_ref() else {
        return Vec::new();
    };
    let kinds: Vec<&String> = lore.schema.iter().flat_map(|s| s.traits.keys()).collect();
    let mut asked = Vec::new();
    let mut words = Vec::new();
    for tok in query.split_whitespace() {
        match tok.strip_prefix("trait:").or_else(|| tok.strip_suffix(':')) {
            Some(t) if !t.is_empty() => asked.push(t.to_lowercase()),
            Some(_) => {}
            None => words.push(tok),
        }
    }
    let name = words.join(" ");
    let name = name.trim().trim_end_matches(".md");
    if name.is_empty() || name.contains(['/', '\\', '[', ']', '|', '#', '^']) || vault.resolve(name).is_some()
    {
        return Vec::new();
    }
    if !asked.is_empty() {
        let mut traits = Vec::new();
        for a in &asked {
            let hit = if kinds.contains(&a) {
                Some(a.clone())
            } else {
                let mut starts = kinds.iter().filter(|k| k.starts_with(a.as_str()));
                match (starts.next(), starts.next()) {
                    (Some(k), None) => Some(k.to_string()),
                    _ => None,
                }
            };
            match hit {
                Some(t) => traits.push(t),
                None => return Vec::new(),
            }
        }
        return vec![(traits, name.to_string())];
    }
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for n in &vault.notes {
        if let Some(c) = n.traits.first()
            && kinds.contains(&c)
        {
            *counts.entry(c.as_str()).or_default() += 1;
        }
    }
    let mut used: Vec<(&str, usize)> = counts.into_iter().collect();
    used.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut out: Vec<Vec<String>> = if used.is_empty() {
        let mut first = kinds.clone();
        first.sort_by_cached_key(|k| !crate::new_note::is_own(lore, k));
        first.iter().take(5).map(|k| vec![k.to_string()]).collect()
    } else {
        used.iter().take(3).map(|(k, _)| vec![k.to_string()]).collect()
    };
    if kinds.is_empty() || vault.notes.iter().any(|n| n.traits.is_empty()) {
        out.push(Vec::new());
    }
    out.into_iter().map(|t| (t, name.to_string())).collect()
}

/// Lower is better; None means no match.
fn score(name: &str, q: &str) -> Option<u32> {
    let n = name.to_lowercase();
    if n == q {
        return Some(0);
    }
    if n.starts_with(q) {
        return Some(1);
    }
    if n.split([' ', '-', '\'', '(']).any(|w| w.starts_with(q)) {
        return Some(2);
    }
    if n.contains(q) {
        return Some(3);
    }
    // Initials and letters in order, from a word start: "lres" finds "Lion's Rest".
    let first = q.chars().next()?;
    if !n.split([' ', '-', '(']).any(|w| w.starts_with(first)) || q.len() < 3 {
        return None;
    }
    let mut it = n.chars();
    q.chars().all(|c| it.any(|x| x == c)).then_some(4)
}

pub fn rank(lore: &Lore, query: &str) -> Vec<usize> {
    let Some(vault) = lore.vault.as_ref() else {
        return Vec::new();
    };
    let mut traits = Vec::new();
    let mut words = Vec::new();
    for tok in query.split_whitespace() {
        if let Some(t) = tok.strip_prefix("trait:").or_else(|| tok.strip_suffix(':')) {
            if !t.is_empty() {
                traits.push(t.to_lowercase());
            }
        } else {
            words.push(tok.to_lowercase());
        }
    }
    let q = words.join(" ");
    let mut hits: Vec<(u32, usize, usize)> = Vec::new();
    for (i, n) in vault.notes.iter().enumerate() {
        if !traits
            .iter()
            .all(|t| n.traits.iter().any(|c| c.to_lowercase().starts_with(t.as_str())))
        {
            continue;
        }
        let best = if q.is_empty() {
            Some(5)
        } else {
            let mut best = score(&n.stem, &q);
            if let Some(aliases) = n.field("aliases") {
                for a in aliases.lines() {
                    let a = a
                        .trim()
                        .trim_start_matches("- ")
                        .trim_matches(|c| c == '"' || c == '\'');
                    if !a.is_empty()
                        && let Some(s) = score(a, &q)
                    {
                        best = Some(best.map_or(s + 1, |b| b.min(s + 1)));
                    }
                }
            }
            best
        };
        if let Some(s) = best {
            hits.push((s, n.stem.len(), i));
        }
    }
    hits.sort();
    hits.into_iter().take(LIMIT).map(|(_, _, i)| i).collect()
}

impl Switcher {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| CommandState::new(window, cx));
        let results = rank(lore.read(cx), "");
        Switcher {
            state,
            lore,
            results,
            create: Vec::new(),
            new_first: false,
            folder: String::new(),
            on_pick: None,
            body: None,
        }
    }

    pub fn requery(&mut self, q: &str, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        self.results = rank(lore, q);
        self.create = create_options(lore, q);
        cx.notify();
    }

    /// What row `row` of the list is.
    fn row(&self, row: usize) -> Row {
        let (r, c) = (self.results.len(), self.create.len());
        if self.new_first {
            if row < c {
                Row::Create(row)
            } else if row - c < r {
                Row::Note(self.results[row - c])
            } else {
                Row::None
            }
        } else if row < r {
            Row::Note(self.results[row])
        } else if row - r < c {
            Row::Create(row - r)
        } else {
            Row::None
        }
    }
}

enum Row {
    Note(usize),
    Create(usize),
    None,
}

/// Make the note offered as `create[k]`, from its traits' templates, and open it when `open`.
/// With `body`, that text goes in below the note's title. Calls `then` once the note is made.
#[allow(clippy::too_many_arguments)]
fn make(
    lore: &Entity<Lore>,
    traits: Vec<String>,
    name: String,
    folder: String,
    body: Option<String>,
    open: bool,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let body = body.filter(|b| !b.trim().is_empty());
    let change = Change {
        go_to_new: open,
        ..Change::new(format!("new {name}"))
    };
    let called = name.clone();
    let f = move |ops: &mut lorewright_core::ops::Ops| {
        let rel = ops.create_from(&traits, &name, &folder, vec![], None)?;
        if let Some(text) = &body {
            let note = ops.note(&rel)?;
            ops.set_body(&name, &with_text(&note.body, text))?;
        }
        Ok(())
    };
    let l = lore.clone();
    crate::note_actions::make(
        lore,
        change,
        f,
        window,
        cx,
        move |result, window, cx| match result {
            Ok(made) => {
                if let Some(i) = made.opened {
                    l.update(cx, |l, cx| l.edit_note(i, cx));
                }
                window.push_notification(made.summary, cx);
                then(window, cx);
            }
            Err(e) => window.push_notification(format!("Couldn't make {called}: {e}"), cx),
        },
    );
}

/// A template's body with `text` put in under its `# Title` line (or at the top when it has none).
fn with_text(skeleton: &str, text: &str) -> String {
    let text = text.trim_matches('\n');
    let lead = skeleton.len() - skeleton.trim_start_matches('\n').len();
    let rest = &skeleton[lead..];
    if rest.starts_with("# ") {
        let (title, after) = rest.split_once('\n').unwrap_or((rest, ""));
        format!(
            "{}{title}\n\n{text}\n\n{}",
            &skeleton[..lead],
            after.trim_start_matches('\n')
        )
    } else {
        format!("{}{text}\n\n{rest}", &skeleton[..lead])
    }
    .trim_end_matches('\n')
    .to_string()
        + "\n"
}

/// Open the switcher over the window.
pub fn open(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    open_with(lore, false, "", "", window, cx);
}

/// Ctrl N: the switcher, ready to make a note. Type its name (and `trait:` to choose its kind).
pub fn open_new(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    open_with(lore, true, "", "", window, cx);
}

/// A link to a note not written yet was followed: offer to create it, as Obsidian does on click.
pub fn open_new_named(lore: Entity<Lore>, name: &str, window: &mut Window, cx: &mut App) {
    open_with(lore, true, name, "", window, cx);
}

/// "New note here…" on a folder in the Outliner: the note is made in that folder.
pub fn open_new_in(lore: Entity<Lore>, folder: &str, window: &mut Window, cx: &mut App) {
    open_with(lore, true, "", folder, window, cx);
}

/// Selected text in the editor: pick a note to link it to, or make one. `name` starts the search;
/// `body`, when set, is moved into a note made here. `on_pick` gets the chosen note's name.
pub fn open_for_selection(
    lore: Entity<Lore>,
    name: &str,
    body: Option<String>,
    on_pick: OnPick,
    window: &mut Window,
    cx: &mut App,
) {
    open_full(lore, true, name, "", Some(on_pick), body, window, cx);
}

fn open_with(
    lore: Entity<Lore>,
    new_first: bool,
    query: &str,
    folder: &str,
    window: &mut Window,
    cx: &mut App,
) {
    open_full(lore, new_first, query, folder, None, None, window, cx);
}

#[allow(clippy::too_many_arguments)]
fn open_full(
    lore: Entity<Lore>,
    new_first: bool,
    query: &str,
    folder: &str,
    on_pick: Option<OnPick>,
    body: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    if lore.read(cx).vault.is_none() {
        return;
    }
    let sw = cx.new(|cx| {
        let mut s = Switcher::new(lore.clone(), window, cx);
        s.new_first = new_first;
        s.folder = folder.to_string();
        s.on_pick = on_pick;
        s.body = body;
        if new_first {
            s.results.clear();
        }
        if !query.is_empty() {
            s.requery(query, cx);
        }
        s
    });
    let state = sw.read(cx).state.clone();
    let focus_state = state.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let sw = sw.clone();
        let state = state.clone();
        let lore = lore.clone();
        dialog
            .close_button(false)
            .p_0()
            .w(px(640.))
            .content(move |content, _, cx| {
                let results = sw.read(cx).results.clone();
                let create = sw.read(cx).create.clone();
                let new_first = sw.read(cx).new_first;
                let l = lore.read(cx);
                let vault = l.vault.as_ref();
                let create_items: Vec<CommandItem> = create
                    .iter()
                    .map(|(traits, name)| {
                        let label = format!("Create “{name}”");
                        let kind = traits.join(", ");
                        CommandItem::new().label(label.clone()).child(move |_, cx| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(cx.theme().primary)
                                        .child(label.clone()),
                                )
                                .child(div().text_xs().text_color(cx.theme().primary).child(kind.clone()))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_right()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("new note"),
                                )
                        })
                    })
                    .collect();
                let note_items: Vec<CommandItem> = results
                    .iter()
                    .map(|&i| {
                        let (stem, traits, folder) = vault
                            .map(|v| {
                                let n = &v.notes[i];
                                let folder = n
                                    .rel
                                    .rsplit_once('/')
                                    .map(|(d, _)| d.to_string())
                                    .unwrap_or_default();
                                (n.stem.clone(), n.traits.join(", "), folder)
                            })
                            .unwrap_or_default();
                        CommandItem::new().label(stem.clone()).child(move |_, cx| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .child(div().flex_shrink_0().child(stem.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().primary)
                                        .child(traits.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .truncate()
                                        .text_right()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder.clone()),
                                )
                        })
                    })
                    .collect();
                let items: Vec<CommandItem> = if new_first {
                    create_items.into_iter().chain(note_items).collect()
                } else {
                    note_items.into_iter().chain(create_items).collect()
                };
                let picking = sw.read(cx).on_pick.is_some();
                let placeholder = if picking {
                    "Link the selection to a note, or make one (character: Tessa Orien)"
                } else if new_first {
                    "New note: its name, and its kind first if you like (character: Tessa Orien)"
                } else {
                    "Go to a note…  (type trait: to filter, e.g. settlement: rest)"
                };
                let sw_q = sw.clone();
                let sw_c = sw.clone();
                let lore_c = lore.clone();
                content.child(
                    Command::new(&state)
                        .bordered(false)
                        .filterable(false)
                        .placeholder(placeholder)
                        .items(items)
                        .max_h(px(460.))
                        .on_query(move |q, _, cx| {
                            let q = q.to_string();
                            sw_q.update(cx, |s, cx| s.requery(&q, cx));
                        })
                        .on_confirm(move |ix, window, cx| {
                            let row = sw_c.read(cx).row(ix.row);
                            let (on_pick, body) = {
                                let s = sw_c.read(cx);
                                (s.on_pick.clone(), s.body.clone())
                            };
                            window.close_dialog(cx);
                            match row {
                                Row::Note(i) => match &on_pick {
                                    Some(pick) => {
                                        let stem = lore_c
                                            .read(cx)
                                            .vault
                                            .as_ref()
                                            .and_then(|v| v.notes.get(i))
                                            .map(|n| n.stem.clone());
                                        if let Some(stem) = stem {
                                            pick(&stem, window, cx);
                                        }
                                    }
                                    None => lore_c.update(cx, |l, cx| l.show_note(i, cx)),
                                },
                                Row::Create(k) => {
                                    let made = sw_c.read(cx).create.get(k).cloned();
                                    let folder = sw_c.read(cx).folder.clone();
                                    if let Some((traits, name)) = made {
                                        // Picking for the editor, the note is made but not opened:
                                        // the editor the text came from stays in front.
                                        let open = on_pick.is_none();
                                        let made = name.clone();
                                        make(
                                            &lore_c,
                                            traits,
                                            name,
                                            folder,
                                            body,
                                            open,
                                            window,
                                            cx,
                                            move |window, cx| {
                                                if let Some(pick) = &on_pick {
                                                    pick(&made, window, cx);
                                                }
                                            },
                                        );
                                    }
                                }
                                Row::None => {}
                            }
                        }),
                )
            })
    });
    let query = query.to_string();
    focus_state.update(cx, |s, cx| {
        if !query.is_empty() {
            s.set_query(query, window, cx);
        }
        s.focus(window, cx);
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use lorewright_core::ops::Ops;
    use lorewright_core::{Schema, Vault};

    use super::create_options;
    use crate::state::Lore;

    /// In a folder with no traits a plain note is offered, and can be made. Once it has traits, its
    /// own come before a plugin's.
    #[test]
    fn a_first_note_can_always_be_made() {
        let root = std::env::temp_dir().join(format!("lw-first-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut l = Lore::new();
        l.vault = Some(Arc::new(Vault::open(&root).unwrap()));
        assert_eq!(
            create_options(&l, "Mira Vane"),
            [(vec![], "Mira Vane".to_string())]
        );
        let vault = l.vault.clone().unwrap();
        let mut ops = Ops::new(&vault, None, "new note");
        ops.create_from(&[], "Mira Vane", "", vec![], None).unwrap();

        std::fs::create_dir(root.join(".types")).unwrap();
        std::fs::write(root.join(".types/town.toml"), "name = \"town\"\n").unwrap();
        // What a plugin brings isn't in the folder any more than this is.
        std::fs::write(root.join(".types/claim.toml"), "name = \"claim\"\n").unwrap();
        let schema = Schema::load(&root.join(".types")).unwrap();
        std::fs::remove_file(root.join(".types/claim.toml")).unwrap();
        l.schema = Some(Arc::new(schema));
        let kinds: Vec<_> = (create_options(&l, "Mira Vane").into_iter())
            .map(|(t, _)| t)
            .collect();
        assert_eq!(kinds, [["town"], ["claim"]]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
