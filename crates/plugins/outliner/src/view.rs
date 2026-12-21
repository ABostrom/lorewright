//! Left panel: the vault's folders and notes, with a filter box.

use std::collections::{BTreeMap, HashSet};

use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::tree::{TreeEntry, TreeItem, TreeState, tree};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::component::WindowExt as _;

use lorewright_plugin_ui::{Ask, HostEvent, HostRef, MadeView};

actions!(outliner, [OpenSelected]);

/// Make the panel, once, when the app starts.
pub fn make(host: HostRef, window: &mut Window, cx: &mut App) -> MadeView {
    // Space in the list opens what's selected, as Enter does (the list's arrows come with it).
    cx.bind_keys([KeyBinding::new("space", OpenSelected, Some("Tree"))]);
    MadeView::new(cx.new(|cx| Outliner::new(host, window, cx)))
}

pub struct Outliner {
    focus_handle: FocusHandle,
    host: HostRef,
    tree: Entity<TreeState>,
    filter: Entity<InputState>,
    /// The folders the user had open, kept when the tree is rebuilt (after any edit or reload).
    opened: Option<HashSet<SharedString>>,
    /// The vault just opened: leave the tree at its top rather than scroll to the start note.
    quiet: bool,
    _subs: Vec<Subscription>,
}

#[derive(Default)]
struct Dir {
    dirs: BTreeMap<String, Dir>,
    notes: Vec<(String, usize)>,
}

/// `open`: the folders to show open, by id; `None` (the first build) opens the top level only.
fn build(dir: &Dir, path: &str, depth: usize, open: Option<&HashSet<SharedString>>) -> Vec<TreeItem> {
    let mut out = Vec::new();
    for (name, sub) in &dir.dirs {
        let p = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        let id: SharedString = format!("d:{p}").into();
        let expanded = open.map_or(depth == 0, |o| o.contains(&id));
        out.push(TreeItem::new(id, name.clone()).expanded(expanded).children(build(
            sub,
            &p,
            depth + 1,
            open,
        )));
    }
    let mut notes = dir.notes.clone();
    notes.sort_by_key(|(s, _)| s.to_lowercase());
    for (stem, i) in notes {
        out.push(TreeItem::new(format!("n:{i}"), stem));
    }
    out
}

impl Outliner {
    pub fn new(host: HostRef, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter notes…"));
        let focus_handle = cx.focus_handle();
        let me = cx.weak_entity();
        let subs = vec![
            host.subscribe(
                cx,
                Box::new(move |ev, cx| {
                    let _ = me.update(cx, |this: &mut Self, cx| match ev {
                        HostEvent::VaultOpened => {
                            this.opened = None;
                            this.quiet = true;
                            this.rebuild(cx)
                        }
                        HostEvent::Reloaded => this.rebuild(cx),
                        HostEvent::NoteOpened => this.reveal_current(true, cx),
                        HostEvent::ViewsChanged => cx.notify(),
                        _ => {}
                    });
                }),
            ),
            // Coming to the panel from the keyboard (F6) goes on into the list.
            cx.on_focus(&focus_handle, window, |this: &mut Self, window, cx| {
                this.focus_list(window, cx)
            }),
            cx.subscribe(&filter, |this: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.rebuild(cx);
                }
            }),
        ];
        let mut this = Outliner {
            focus_handle,
            host,
            tree,
            filter,
            opened: None,
            quiet: true,
            _subs: subs,
        };
        this.rebuild(cx);
        this
    }

    /// Coming to the panel from the keyboard (F6): into the list, on the open note, so the
    /// arrows work straight away.
    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.update(cx, |t, cx| t.focus(window, cx));
        if self.tree.read(cx).selected_index().is_none() {
            self.reveal_current(true, cx);
        }
    }

    /// Enter (or Space) on a row: open the note, or open or close the folder.
    fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tree.read(cx).selected_item().map(|i| i.id.clone()) else {
            return;
        };
        if let Some(i) = id.strip_prefix("n:").and_then(|s| s.parse::<usize>().ok()) {
            self.host.open_note(i, cx);
        } else {
            window.dispatch_action(
                Box::new(gpui_kit::base::actions::Confirm { secondary: false }),
                cx,
            );
        }
    }

    /// Remember which folders are open now, unless the list shows filter hits rather than folders.
    fn note_open_folders(&mut self, cx: &App) {
        let t = self.tree.read(cx);
        let mut open = HashSet::new();
        let mut any_folder = false;
        let mut ix = 0;
        while let Some(e) = t.entry(ix) {
            if e.is_folder() {
                any_folder = true;
                if e.is_expanded() {
                    open.insert(e.item().id.clone());
                }
            }
            ix += 1;
        }
        if any_folder {
            self.opened = Some(open);
        }
    }

    /// Open the folders down to the current note, select it and scroll it into view, as VS Code does.
    /// With `scroll` false (a rebuild) it only marks the note, leaving the folders and scroll alone.
    fn reveal_current(&mut self, scroll: bool, cx: &mut Context<Self>) {
        let Some(i) = self.host.current(cx) else {
            return;
        };
        let id: SharedString = format!("n:{i}").into();
        let scroll = scroll && !std::mem::take(&mut self.quiet);
        self.tree.update(cx, |t, cx| {
            if scroll {
                t.reveal_item(&id, ScrollStrategy::Nearest, cx);
            }
            if let Some(ix) = t.index_of(&id) {
                t.set_selected_index(Some(ix), cx);
            }
        });
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.note_open_folders(cx);
        let query = self.filter.read(cx).value().to_lowercase();
        let items = match self.host.vault(cx) {
            None => Vec::new(),
            Some(v) if !query.trim().is_empty() => {
                let q = query.trim();
                let mut hits: Vec<(String, usize)> = v
                    .notes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| n.stem.to_lowercase().contains(q))
                    .map(|(i, n)| (n.stem.clone(), i))
                    .collect();
                hits.sort_by_key(|(s, _)| (!s.to_lowercase().starts_with(q), s.to_lowercase()));
                hits.into_iter()
                    .map(|(s, i)| TreeItem::new(format!("n:{i}"), s))
                    .collect()
            }
            Some(v) => {
                let mut root = Dir::default();
                for (i, n) in v.notes.iter().enumerate() {
                    let mut d = &mut root;
                    let parts: Vec<&str> = n.rel.split('/').collect();
                    for part in &parts[..parts.len() - 1] {
                        d = d.dirs.entry(part.to_string()).or_default();
                    }
                    d.notes.push((n.stem.clone(), i));
                }
                build(&root, "", 0, self.opened.as_ref())
            }
        };
        self.tree.update(cx, |t, cx| t.set_items(items, cx));
        self.reveal_current(false, cx);
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for Outliner {}

impl Focusable for Outliner {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for Outliner {
    fn panel_name(&self) -> &'static str {
        "Outliner"
    }
}

impl Panel for Outliner {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Outliner"
    }
}

impl Render for Outliner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = self.host.clone();
        let host_menu = self.host.clone();
        let current = self.host.current(cx);
        let (queries, loaded) = self
            .host
            .saved_views(cx)
            .map(|s| (s.list.clone(), s.loaded()))
            .unwrap_or_default();
        let mut saved = v_flex();
        if !queries.is_empty() {
            saved = saved.child(
                div()
                    .px_1()
                    .pt_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("SAVED VIEWS"),
            );
        }
        for (k, view) in queries.into_iter().enumerate() {
            let name = view.name;
            let (host_a, host_b) = (self.host.clone(), self.host.clone());
            saved = saved.child(
                h_flex()
                    .id(("query", k))
                    .gap_1p5()
                    .px_1()
                    .py_0p5()
                    .text_sm()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(cx.theme().secondary_hover))
                    .when(loaded == Some(k), |d| d.bg(cx.theme().secondary_active))
                    .child(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(div().flex_1().truncate().child(name))
                    .child(
                        div()
                            .id(("unsave", k))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .hover(|d| d.text_color(cx.theme().danger))
                            .child("×")
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                // Undo sits in the content browser's Saved views.
                                host_b.edit_views(Box::new(|s| s.delete(k)), cx);
                            }),
                    )
                    .on_click(move |_, _, cx| {
                        host_a.choose_view(k, cx);
                    }),
            );
        }
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenSelected, window, cx| this.open_selected(window, cx)))
            .gap_1()
            .p_1()
            .child(saved)
            .child(Input::new(&self.filter).small().cleanable(true))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    // Enter on a note picked with the arrow keys opens it (the tree only folds
                    // folders on Enter), as in any file explorer.
                    .on_key_down({
                        let (tree_s, host) = (self.tree.clone(), self.host.clone());
                        move |ev, _, cx| {
                            if ev.keystroke.key != "enter" || ev.keystroke.modifiers.modified() {
                                return;
                            }
                            let note = tree_s
                                .read(cx)
                                .selected_entry()
                                .and_then(|e| e.item().id.strip_prefix("n:")?.parse::<usize>().ok());
                            if let Some(i) = note {
                                host.open_note(i, cx);
                            }
                        }
                    })
                    .child(
                        tree(&self.tree, move |ix, entry, selected, _, cx| {
                            let item = entry.item();
                            let id = item.id.clone();
                            let is_dir = entry.is_folder();
                            let icon = if is_dir {
                                if entry.is_expanded() {
                                    IconName::FolderOpen
                                } else {
                                    IconName::Folder
                                }
                            } else {
                                IconName::File
                            };
                            let note = id.strip_prefix("n:").and_then(|s| s.parse::<usize>().ok());
                            let is_current = note.is_some() && note == current;
                            let host = host.clone();
                            let mut row = ListItem::new(ix)
                                .selected(selected || is_current)
                                .py_0p5()
                                .pl(px(12.) * entry.depth() + px(6.))
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .text_sm()
                                        .child(
                                            Icon::new(icon).small().text_color(cx.theme().muted_foreground),
                                        )
                                        .child(item.label.clone()),
                                );
                            // Drag a note or folder onto a folder (or onto a note, for that note's folder) to
                            // move it there. Links don't change: notes link by name.
                            let dragged = match note {
                                Some(i) => host
                                    .vault(cx)
                                    .and_then(|v| v.notes.get(i))
                                    .map(|n| Dragged::Note(n.rel.clone())),
                                None => id.strip_prefix("d:").map(|f| Dragged::Folder(f.to_string())),
                            };
                            let into = match &dragged {
                                Some(Dragged::Folder(f)) => Some(f.clone()),
                                Some(Dragged::Note(rel)) => Some(
                                    rel.rsplit_once('/')
                                        .map(|(f, _)| f.to_string())
                                        .unwrap_or_default(),
                                ),
                                None => None,
                            };
                            if let Some(d) = dragged {
                                row = row.on_drag(d, |d, _, _, cx| cx.new(|_| d.clone()));
                            }
                            if let Some(into) = into {
                                let (host, hover) = (host.clone(), cx.theme().drop_target);
                                row = row.drag_over::<Dragged>(move |s, _, _, _| s.bg(hover)).on_drop(
                                    move |d: &Dragged, window, cx| drop_into(&host, d, &into, window, cx),
                                );
                            }
                            if let Some(i) = note {
                                // Ctrl click (Cmd on a Mac) opens it in a new tab, as in a browser.
                                row = row.on_click(move |ev, _, cx| {
                                    if ev.modifiers().secondary(cx) {
                                        host.open_in_tab(i, cx);
                                    } else {
                                        host.open_note(i, cx);
                                    }
                                });
                            }
                            row
                        })
                        .context_menu(move |_, entry, menu, _, _| row_menu(&host_menu, entry, menu)),
                    ),
            )
    }
}

/// A row being dragged.
#[derive(Clone)]
enum Dragged {
    Note(String),
    Folder(String),
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (icon, path) = match self {
            Dragged::Note(rel) => (IconName::File, rel.trim_end_matches(".md")),
            Dragged::Folder(f) => (IconName::Folder, f.as_str()),
        };
        let name = path.rsplit('/').next().unwrap_or(path).to_string();
        h_flex()
            .gap_1p5()
            .px_2()
            .py_1()
            .text_sm()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .shadow_md()
            .child(Icon::new(icon).small())
            .child(name)
    }
}

/// Move what was dropped into folder `into` ("" is the top of the vault).
fn drop_into(host: &HostRef, d: &Dragged, into: &str, window: &mut Window, cx: &mut App) {
    let result = match d {
        Dragged::Note(rel) => {
            let here = rel.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
            if here == into {
                return;
            }
            let rel = rel.clone();
            let to = into.to_string();
            host.run(
                &format!("move to {to}"),
                Box::new(|ops| ops.move_to(&rel, &to)),
                cx,
            )
        }
        Dragged::Folder(from) => {
            let name = from.rsplit('/').next().unwrap_or(from);
            let to = if into.is_empty() {
                name.to_string()
            } else {
                format!("{into}/{name}")
            };
            // Into itself, or where it already is.
            if to == *from || into == from.as_str() || into.starts_with(&format!("{from}/")) {
                return;
            }
            let from = from.clone();
            host.run(
                &format!("move {from} to {to}"),
                Box::new(|ops| ops.move_folder(&from, &to)),
                cx,
            )
        }
    };
    match result {
        Ok(msg) => window.push_notification(msg, cx),
        Err(e) => window.push_notification(format!("Not moved: {e}"), cx),
    }
}

/// Right-click on a row: what any file tree offers. A note: open, rename, delete, copy its link.
/// A folder: make a note in it.
fn row_menu(host: &HostRef, entry: &TreeEntry, menu: PopupMenu) -> PopupMenu {
    let id = entry.item().id.clone();
    if let Some(folder) = id.strip_prefix("d:") {
        let (h1, h2) = (host.clone(), host.clone());
        let (f1, f2) = (folder.to_string(), folder.to_string());
        return menu
            .item(
                PopupMenuItem::new("New note here…")
                    .on_click(move |_, window, cx| h1.ask(Ask::NewIn(f1.clone()), window, cx)),
            )
            .item(
                PopupMenuItem::new("Rename folder…")
                    .on_click(move |_, window, cx| h2.ask(Ask::MoveFolder(f2.clone()), window, cx)),
            );
    }
    let Some(i) = id.strip_prefix("n:").and_then(|s| s.parse::<usize>().ok()) else {
        return menu;
    };
    let (h1, h2, h3, h4, h5, h6) = (
        host.clone(),
        host.clone(),
        host.clone(),
        host.clone(),
        host.clone(),
        host.clone(),
    );
    menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| h1.show_note(i, cx)))
        .item(PopupMenuItem::new("Open in new tab").on_click(move |_, _, cx| h6.open_in_tab(i, cx)))
        .item(PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
            h2.show_note(i, cx);
            h2.ask(Ask::Rename(i), window, cx);
        }))
        .item(
            PopupMenuItem::new("Move to folder…")
                .on_click(move |_, window, cx| h5.ask(Ask::Move(i), window, cx)),
        )
        .item(PopupMenuItem::new("Copy link").on_click(move |_, _, cx| {
            let stem = h3.vault(cx).and_then(|v| v.notes.get(i)).map(|n| n.stem.clone());
            if let Some(stem) = stem {
                cx.write_to_clipboard(ClipboardItem::new_string(format!("[[{stem}]]")));
            }
        }))
        .separator()
        .item(PopupMenuItem::new("Delete…").on_click(move |_, window, cx| {
            h4.show_note(i, cx);
            h4.ask(Ask::Delete(i), window, cx);
        }))
}
