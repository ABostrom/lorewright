//! Lorewright: a desktop app for typed, linked markdown vaults.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod background;
mod blocks;
mod commands;
mod complete;
mod config;
mod crashlog;
mod dock_skin;
mod editor;
mod highlight;
mod hover;
mod import;
mod look;
mod mac;
mod new_note;
mod note_actions;
mod panels;
mod pictures;
mod plugin_panels;
mod plugins;
mod plugins_page;
mod problems;
mod run_action;
mod search;
mod settings_view;
mod setup;
mod spelling;
mod state;
mod switcher;
mod sync;
mod tasks_bar;
#[cfg(test)]
mod typing_tests;
mod update;
mod vaults;
mod watch;
mod windows;
mod workspaces;

use lorewright_panel_view::wikilinks;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{DockArea, DockPlacement};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::editor::NoteEditor;
use crate::state::{Lore, LoreEvent};

/// Save is shared with plugin views (the map saves its edits with it).
pub use lorewright_plugin_ui::Save;

actions!(
    lorewright,
    [
        OpenSwitcher,
        OpenVault,
        NewVault,
        ExampleVault,
        SetUpVault,
        ImportNotes,
        NewTab,
        CloseTab,
        QuickNewNote,
        NextPanel,
        PreviousPanel,
        CycleMode,
        Back,
        Forward,
        UndoChange,
        Quit,
        NewNote,
        RenameNote,
        DeleteNote,
        CommandPalette,
        SearchNotes,
        OpenSettings,
        OpenPlugins,
        OpenProblems,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ToggleTopBar,
        CheckForUpdates
    ]
);

/// The update check's name in the background tasks.
pub const CHECK_LABEL: &str = "Checking for updates";
/// How often an open app looks for a newer version again.
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(4 * 60 * 60);

/// The views beside the editor: they open as tabs in the middle.
struct Views {
    settings: Entity<settings_view::SettingsView>,
    plugins_page: Entity<plugins_page::PluginsPage>,
    problems: Entity<problems::Problems>,
}

#[derive(Clone, Copy)]
enum ViewKind {
    Settings,
    Plugins,
    Problems,
    /// A plugin's view, by panel name.
    Plugin(&'static str),
}

pub struct Workspace {
    lore: Entity<Lore>,
    dock_area: Entity<DockArea>,
    editor: Entity<NoteEditor>,
    /// Extra note tabs, besides the main note panel.
    tabs: Rc<RefCell<Vec<WeakEntity<NoteEditor>>>>,
    panels: workspaces::Panels,
    /// The plugins' panels, made and dropped with their switches; `panels.plugins` lists the ones
    /// the vault has on.
    plugin_panels: plugin_panels::PluginPanels,
    /// Named workspaces, and the one last chosen.
    saved: workspaces::Saved,
    focus_handle: FocusHandle,
    /// A downloaded update waiting for a restart.
    update_ready: Option<String>,
    /// An update check (or its download) is running.
    checking: bool,
    /// Another program has the focus (a game, say): timed update checks wait until it's back.
    in_background: bool,
    /// A timed update check came round while in the background; it runs on coming back.
    check_waiting: bool,
    /// The top bar is hidden; its menu sits in the bottom bar.
    top_bar_hidden: bool,
    /// Keeps the vault in step with git for the panels.
    _sync: Entity<sync::Keeper>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    fn new(start: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lore = cx.new(|_| Lore::new());
        let dock_area = dock_skin::dock_area("lorewright-dock", Some(1), window, cx);

        spelling::start(&lore, cx);
        let editor = cx.new(|cx| NoteEditor::new(lore.clone(), window, cx));
        let views = Views {
            settings: cx.new(|cx| settings_view::SettingsView::new(lore.clone(), window, cx)),
            plugins_page: cx.new(|cx| plugins_page::PluginsPage::new(lore.clone(), window, cx)),
            problems: cx.new(|cx| problems::Problems::new(lore.clone(), cx)),
        };

        // Every panel can be closed from its tab, the middle's last one too; ☰, Panels brings it back.
        dock_area.update(cx, |area, cx| area.set_center_emptiable(true, window, cx));

        use DockPlacement::Center;
        use workspaces::PanelSlot;
        // A plugin view with a status button redraws the bars when it changes.
        let me = cx.weak_entity();
        let redraw = Rc::new(move |cx: &mut App| {
            let _ = me.update(cx, |_, cx| cx.notify());
        });
        let host = Rc::new(plugins::LoreHost::new(lore.clone()));
        let mut plugin_panels = plugin_panels::PluginPanels::new(host, redraw, cx);
        // The panels of the plugins on in the vault about to open; with none, the defaults.
        let root = start.or_else(config::last_vault);
        let seating = plugins::seating(root.as_deref());
        plugin_panels.follow(&seating, false, &dock_area, window, cx);
        let panels = workspaces::Panels {
            editor: PanelSlot::new(editor.clone(), "Note", Center),
            settings: PanelSlot::new(views.settings.clone(), "Settings", Center),
            plugins_page: PanelSlot::new(views.plugins_page.clone(), "Plugins", Center),
            problems: PanelSlot::new(views.problems.clone(), "Problems", DockPlacement::Right),
            plugins: plugin_panels.on(),
        };

        // The app's own panels are made once; a saved layout just says where each one sits. The
        // plugins' panels are already known to the dock.
        for slot in [
            &panels.editor,
            &panels.settings,
            &panels.plugins_page,
            &panels.problems,
        ] {
            let handle = slot.view.clone();
            let name = handle.panel_name(cx);
            debug_assert!(plugin_panels::APPS_OWN.contains(&name), "{name} isn't listed");
            gpui_kit::component::dock::register_panel(cx, name, move |_, _, _| handle.clone());
        }
        // Extra note tabs come back from a saved layout on the note they showed.
        let tabs: Rc<RefCell<Vec<WeakEntity<NoteEditor>>>> = Default::default();
        {
            let (lore, tabs) = (lore.clone(), tabs.clone());
            gpui_kit::component::dock::register_panel(cx, editor::TAB_PANEL, move |b, window, cx| {
                let rel = editor::tab_note(&b.state().info);
                let tab = cx.new(|cx| NoteEditor::restored_tab(lore.clone(), rel, window, cx));
                tabs.borrow_mut().push(tab.downgrade());
                gpui_kit::component::dock::panel_handle(tab)
            });
        }

        dock_area.update(cx, |area, cx| {
            workspaces::apply_built_in("Writing", &plugin_panels.for_layout(&panels), area, window, cx);
        });
        // Then the arrangement the user left last time, if there is one.
        if let Some(state) = config::load_layout() {
            plugin_panels.keep_places(&state, cx);
            dock_area.update(cx, |area, cx| {
                if let Err(e) = area.load(state, window, cx) {
                    log::warn!("saved layout not used: {e}");
                }
            });
        }

        use gpui_kit::component::dock::{DockEvent, DockToggleEvent};
        let mut subs = vec![
            cx.subscribe(&dock_area, |_: &mut Self, area, ev: &DockEvent, cx| {
                if matches!(ev, DockEvent::LayoutChanged) {
                    config::save_layout(&area.read(cx).dump(cx));
                }
            }),
            cx.subscribe(&dock_area, |_: &mut Self, area, _: &DockToggleEvent, cx| {
                config::save_layout(&area.read(cx).dump(cx));
            }),
        ];
        subs.extend([
            cx.subscribe_in(&lore, window, |this: &mut Self, _, ev: &LoreEvent, window, cx| {
                // The Mac's menu bar lists the vaults opened here.
                if matches!(ev, LoreEvent::VaultOpened) {
                    mac::menus(cx);
                }
                // A saved query shows its results in the content browser, so make sure it's open,
                // and opening a note brings the note panel back if it was closed.
                if matches!(ev, LoreEvent::VaultOpened | LoreEvent::PluginsChanged) {
                    this.use_plugin_settings(matches!(ev, LoreEvent::VaultOpened), window, cx);
                }
                if let LoreEvent::OpenTab(i) = ev {
                    this.open_tab(*i, window, cx);
                }
                if let LoreEvent::ShowNote { edit, line } = ev {
                    this.show_note_panel(window, cx);
                    // A new note opens ready to type in, as in any notes app.
                    if *edit {
                        this.note_panel(cx)
                            .update(cx, |e, cx| e.ready_to_type(window, cx));
                    }
                    if let Some(line) = *line {
                        this.note_panel(cx)
                            .update(cx, |e, cx| e.show_line(line, window, cx));
                    }
                }
                if let LoreEvent::Mend(_) = ev {
                    this.show_view(ViewKind::Problems, window, cx);
                }
                if let LoreEvent::ShowDraft(_) = ev {
                    this.show_note_panel(window, cx);
                }
                if let LoreEvent::QueryHandedTo(panel) = ev
                    && let Some(slot) = this.panels.plugin(panel).cloned()
                {
                    this.dock_area.update(cx, |area, cx| slot.show(area, window, cx));
                }
                let slot = match ev {
                    LoreEvent::QueryChosen(_) => this.panels.plugin(workspaces::BROWSER).cloned(),
                    LoreEvent::NoteOpened if this.lore.read(cx).active_editor.is_none() => {
                        Some(this.panels.editor.clone())
                    }
                    _ => None,
                };
                if let Some(slot) = slot {
                    this.dock_area.update(cx, |area, cx| {
                        if !slot.is_shown(area, cx) {
                            slot.show(area, window, cx);
                        }
                    });
                }
                cx.notify()
            }),
        ]);

        let sync = cx.new(|cx| sync::Keeper::new(lore.clone(), cx));

        // However the app closes, what was typed goes in first.
        let closing = lore.clone();
        cx.on_app_quit(move |_, cx| {
            closing.update(cx, |l, cx| l.close(cx));
            async {}
        })
        .detach();

        if let Some(root) = root {
            lore.update(cx, |l, cx| l.open_vault(&root, cx));
        }

        // Pick up changes other programs make to the vault.
        let poll = lore.downgrade();
        cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(700))
                    .await;
                if poll.update(cx, |l, cx| l.poll_outside_changes(cx)).is_err() {
                    break;
                }
                cx.update(spelling::look);
            }
        })
        .detach();

        // Look for an update now and every few hours (installed copies only). Each check shows in
        // the bottom bar's background tasks.
        cx.spawn(async move |this, cx| {
            while !update::from_store() {
                // A download and unpack while a game runs costs it frames: wait for the focus.
                let checked = this.update(cx, |w: &mut Workspace, cx| {
                    if w.in_background {
                        w.check_waiting = true;
                    } else {
                        w.check_for_updates(cx);
                    }
                });
                if checked.is_err() {
                    break;
                }
                cx.background_executor().timer(CHECK_EVERY).await;
            }
        })
        .detach();
        // Tasks starting and ending redraw the bottom bar.
        subs.push(cx.observe_global::<lorewright_plugin_ui::tasks::Tasks>(|_, cx| cx.notify()));
        windows::look_after(window, cx.theme().is_dark());
        subs.push(
            cx.observe_global_in::<gpui_kit::component::Theme>(window, |_, window, cx| {
                windows::title_bar(window, cx.theme().is_dark());
            }),
        );
        // Step aside while another program (a game) has the focus.
        subs.push(
            cx.observe_window_activation(window, |this: &mut Workspace, window, cx| {
                this.in_background = !window.is_window_active();
                background::set_backgrounded(this.in_background);
                if !this.in_background && std::mem::take(&mut this.check_waiting) {
                    this.check_for_updates(cx);
                }
            }),
        );

        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        // What had the keyboard left the screen (another tab covers the note, a panel closed): take
        // the keyboard back, or no shortcut would reach the workspace until the next click.
        subs.push(cx.on_focus_lost(window, |this: &mut Workspace, window, cx| {
            window.focus(&this.focus_handle, cx);
        }));
        Workspace {
            lore,
            dock_area,
            editor,
            tabs,
            panels,
            plugin_panels,
            saved: workspaces::load(),
            focus_handle,
            update_ready: None,
            checking: false,
            in_background: !window.is_window_active(),
            check_waiting: false,
            top_bar_hidden: config::top_bar_hidden(),
            _sync: sync,
            _subs: subs,
        }
    }

    /// Ask GitHub for a newer version, and download it if there is one, as a background task the
    /// bottom bar shows. Does nothing while a check is running or an update is waiting.
    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        use lorewright_plugin_ui::tasks;
        use std::sync::atomic::{AtomicI16, Ordering};
        if self.checking {
            return;
        }
        if let Some(v) = &self.update_ready {
            let id = tasks::start(CHECK_LABEL, "", cx);
            tasks::done(id, format!("{v} is ready: restart to update"), cx);
            return;
        }
        self.checking = true;
        let channel = config::channel().name();
        let id = tasks::start(CHECK_LABEL, format!("Checking GitHub ({channel} channel)"), cx);
        cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async { update::check() }).await;
            let outcome: Result<String, String> = match found {
                update::Check::Store => Ok("The Microsoft Store keeps this copy up to date".into()),
                update::Check::NotInstalled => Ok("Updates are only for installed copies".into()),
                update::Check::UpToDate(v) => Ok(format!("Up to date ({v}, {channel})")),
                update::Check::Failed(e) => Err(format!("Couldn't reach GitHub: {e}")),
                update::Check::Available(um, info) => {
                    let v = update::version_of(&info);
                    cx.update(|cx| tasks::progress(id, format!("Downloading {v}"), Some(0.), cx));
                    let pct = std::sync::Arc::new(AtomicI16::new(0));
                    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let job = {
                        let (pct, done) = (pct.clone(), done.clone());
                        cx.background_spawn(async move {
                            let r = update::download(&um, &info, pct);
                            done.store(true, Ordering::Relaxed);
                            r
                        })
                    };
                    // Show how far the download has got while it runs.
                    while !done.load(Ordering::Relaxed) {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(250))
                            .await;
                        let p = pct.load(Ordering::Relaxed).clamp(0, 100) as f32 / 100.;
                        let label = format!("Downloading {v}");
                        cx.update(|cx| tasks::progress(id, label, Some(p), cx));
                    }
                    match job.await {
                        Ok(v) => {
                            let _ = this.update(cx, |w: &mut Workspace, cx| {
                                w.update_ready = Some(v.clone());
                                cx.notify();
                            });
                            Ok(format!("{v} is ready: restart to update"))
                        }
                        Err(e) => Err(format!("Couldn't download {v}: {e}")),
                    }
                }
            };
            let _ = this.update(cx, |w: &mut Workspace, cx| {
                w.checking = false;
                tasks::finish(id, outcome, cx);
            });
        })
        .detach();
    }

    fn toggle_top_bar(&mut self, cx: &mut Context<Self>) {
        self.top_bar_hidden = !self.top_bar_hidden;
        config::set_top_bar_hidden(self.top_bar_hidden);
        cx.notify();
    }

    /// The note panel in use: the last one clicked or typed in.
    fn note_panel(&self, cx: &App) -> Entity<NoteEditor> {
        self.lore
            .read(cx)
            .active_editor
            .as_ref()
            .and_then(|e| e.upgrade())
            .unwrap_or_else(|| self.editor.clone())
    }

    /// Save typing in every note panel.
    fn save_notes(&mut self, cx: &mut Context<Self>) {
        self.lore.update(cx, |l, cx| l.save_all(cx));
    }

    /// Bring the note panel in use to the front.
    fn show_note_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.note_panel(cx);
        if panel == self.editor {
            let slot = self.panels.editor.clone();
            self.dock_area.update(cx, |area, cx| slot.show(area, window, cx));
        } else {
            let id = gpui_kit::component::dock::PanelId::from(panel.entity_id());
            self.dock_area
                .update(cx, |area, cx| area.select_panel(id, window, cx));
        }
    }

    /// F6 / Shift F6: move the keyboard to the next (or previous) panel that is showing, in
    /// reading order: Outliner, the note, Details, the content browser, then the rest.
    fn cycle_focus(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.note_panel(cx);
        let area = self.dock_area.read(cx);
        let mut handles: Vec<FocusHandle> = Vec::new();
        let mut order = self.panels.all();
        // Reading order: the Outliner on the left comes before the note.
        if let Some(outliner) = self.panels.plugin(workspaces::OUTLINER)
            && let Some(i) = order.iter().position(|s| std::ptr::eq(*s, outliner))
        {
            let o = order.remove(i);
            order.insert(0, o);
        }
        for slot in order {
            if !slot.is_shown(area, cx) {
                continue;
            }
            // Closed side docks keep their panels but don't show them.
            if slot
                .placement(area, cx)
                .is_some_and(|p| p != DockPlacement::Center && !area.is_dock_open(p))
            {
                continue;
            }
            if std::ptr::eq(slot, &self.panels.editor) {
                handles.push(note.focus_handle(cx));
            } else {
                handles.push(slot.view.focus_handle(cx));
            }
        }
        if handles.is_empty() {
            return;
        }
        let at = handles.iter().position(|h| h.contains_focused(window, cx));
        let n = handles.len() as isize;
        let next = match at {
            Some(i) => (i as isize + step).rem_euclid(n),
            None if step > 0 => 0,
            None => n - 1,
        };
        let target = handles[next as usize].clone();
        // The note's text takes the keyboard itself (the Outliner passes it on to its list).
        if target == note.focus_handle(cx) {
            note.update(cx, |e, cx| e.focus_here(window, cx));
        } else {
            window.focus(&target, cx);
        }
    }

    /// Close the note tab in use. The main note panel stays (the Window menu hides it).
    fn close_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.note_panel(cx);
        if panel != self.editor {
            self.dock_area
                .update(cx, |area, cx| area.remove_panel(panel, window, cx));
        }
    }

    /// Open note `i` in a new tab, in the same group as the note panel in use.
    fn open_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.add_tab(i, window, cx);
        self.dock_area
            .update(cx, |area, cx| area.select_panel(id, window, cx));
    }

    /// Put note `i` in a new tab just after the note panel in use.
    fn add_tab(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::component::dock::PanelId {
        use gpui_kit::component::dock::{InsertTarget, PanelId};
        let beside = PanelId::from(self.note_panel(cx).entity_id());
        let lore = self.lore.clone();
        let tab = cx.new(|cx| NoteEditor::new_tab(lore, Some(i), window, cx));
        self.tabs.borrow_mut().push(tab.downgrade());
        let id = PanelId::from(tab.entity_id());
        let view = gpui_kit::component::dock::panel_handle(tab);
        self.dock_area.update(cx, |area, cx| {
            let home = [
                DockPlacement::Center,
                DockPlacement::Left,
                DockPlacement::Right,
                DockPlacement::Bottom,
            ]
            .into_iter()
            .find_map(|p| {
                let tree = area.layout(p)?;
                let node = tree.find_panel_node(beside)?;
                let ix = tree.find_node(node).and_then(|n| match n.kind() {
                    gpui_kit::component::dock::PaneRef::Tabs { panels, .. } => {
                        panels.iter().position(|p| *p == beside)
                    }
                    _ => None,
                });
                Some((p, node, ix))
            });
            let place = home.map(|h| h.0).unwrap_or(DockPlacement::Center);
            area.add_panel_view(view, place, None, window, cx);
            if let Some((_, node, ix)) = home {
                let target = InsertTarget::Tabs {
                    node,
                    ix: ix.map(|k| k + 1),
                    activate: true,
                };
                area.move_panel(id, target, window, cx);
            }
        });
        id
    }

    /// Open a view as a tab in the middle, or bring it to the front wherever it is docked.
    fn show_view(&mut self, kind: ViewKind, window: &mut Window, cx: &mut Context<Self>) {
        let slot = match kind {
            ViewKind::Settings => &self.panels.settings,
            ViewKind::Plugins => &self.panels.plugins_page,
            ViewKind::Problems => &self.panels.problems,
            ViewKind::Plugin(name) => match self.panels.plugin(name) {
                Some(slot) => slot,
                None => return,
            },
        }
        .clone();
        self.dock_area.update(cx, |area, cx| slot.show(area, window, cx));
    }

    /// Read the open vault's `.lorewright/plugins.toml`: make the panels of plugins it has on, and
    /// drop any switched-off plugin's. `opened` says the vault was just opened.
    fn use_plugin_settings(&mut self, opened: bool, window: &mut Window, cx: &mut Context<Self>) {
        let seating = plugins::seating(self.lore.read(cx).root().as_deref());
        // Let go of the panels listed now, so a dropped one is really gone.
        self.panels.plugins.clear();
        self.plugin_panels
            .follow(&seating, opened, &self.dock_area, window, cx);
        self.panels.plugins = self.plugin_panels.on();
        cx.notify();
    }

    fn toggle_panel(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let slot = self.panels.all()[ix].clone();
        self.dock_area
            .update(cx, |area, cx| slot.toggle(area, window, cx));
        cx.notify();
    }

    /// Switch to a workspace: a built-in one, or one saved by name.
    fn use_workspace(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.saved.saved.get(name).cloned();
        if let Some(state) = &state {
            self.plugin_panels.keep_places(state, cx);
        }
        let panels = &self.plugin_panels.for_layout(&self.panels);
        let ok = self.dock_area.update(cx, |area, cx| match state {
            Some(state) => area
                .load(state, window, cx)
                .inspect_err(|e| log::warn!("workspace {name} not loaded: {e}"))
                .is_ok(),
            None => workspaces::apply_built_in(name, panels, area, window, cx),
        });
        if ok {
            self.saved.active = Some(name.to_string());
            workspaces::store(&self.saved);
            config::save_layout(&self.dock_area.read(cx).dump(cx));
        }
        cx.notify();
    }

    /// Save the panels as they are now under a name (replacing one of that name).
    fn save_workspace(&mut self, name: String, cx: &mut Context<Self>) {
        let state = self.dock_area.read(cx).dump(cx);
        self.saved.saved.insert(name.clone(), state);
        self.saved.active = Some(name);
        workspaces::store(&self.saved);
        cx.notify();
    }

    fn delete_workspace(&mut self, name: &str, cx: &mut Context<Self>) {
        self.saved.saved.remove(name);
        if self.saved.active.as_deref() == Some(name) {
            self.saved.active = None;
        }
        workspaces::store(&self.saved);
        cx.notify();
    }

    /// Ask for a name, then save the current arrangement under it.
    fn save_workspace_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::input::{Input, InputEvent, InputState};
        let suggestion = match self.saved.active.as_deref() {
            Some(n) if self.saved.saved.contains_key(n) => n.to_string(),
            _ => workspaces::fresh_name(&self.saved),
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(suggestion));
        let this = cx.entity().downgrade();
        let save = {
            let input = input.clone();
            let this = this.clone();
            move |window: &mut Window, cx: &mut App| {
                let typed = input.read(cx).value().to_string();
                if let Some(name) = workspaces::clean_name(&typed) {
                    let _ = this.update(cx, |w, cx| w.save_workspace(name, cx));
                    window.close_dialog(cx);
                }
            }
        };
        let save = Rc::new(save);
        let on_enter = save.clone();
        let sub = window.subscribe(&input, cx, move |_, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                on_enter(window, cx);
            }
        });
        let focus = input.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let _keep = &sub;
            let input = input.clone();
            let save = save.clone();
            dialog
                .title("Save workspace")
                .w(px(420.))
                .content(move |content, _, cx| {
                    content.gap_2().child(Input::new(&input)).child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("Saves the panel layout. An existing name is replaced."),
                    )
                })
                .footer({
                    let save = save.clone();
                    h_flex().gap_2().justify_end().child(
                        Button::new("ws-save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, window, cx| save(window, cx)),
                    )
                })
        });
        focus.update(cx, |s, cx| s.focus(window, cx));
    }

    /// The ☰ menu: the vault, the panels and workspaces, and the app. In the top bar, or the
    /// bottom bar while the top bar is hidden.
    fn main_menu(&self, id: &'static str, up: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity().downgrade();
        let focus = self.focus_handle.clone();
        let hidden = self.top_bar_hidden;
        let ready = self.update_ready.clone();
        let swap = self.swap(cx);
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(IconName::Menu)
            .tooltip("Menu: vault, panels, workspaces, settings and updates")
            .dropdown_menu_with_anchor(
                if up { Anchor::BottomLeft } else { Anchor::TopLeft },
                move |menu, window, cx| {
                    let Some(ws) = this.upgrade() else { return menu };
                    let w = ws.read(cx);
                    // (`has_traits` is one look at the disk, when the menu opens.)
                    let bare =
                        (w.lore.read(cx).root()).is_some_and(|root| !lorewright_starter::has_traits(&root));
                    let open = w.lore.read(cx).root();
                    let others = config::vaults()
                        .iter()
                        .any(|v| !(open.as_deref()).is_some_and(|o| config::same_vault(o, v)));
                    let area = w.dock_area.read(cx);
                    let shown: Vec<(&'static str, bool)> = w
                        .panels
                        .all()
                        .iter()
                        .map(|p| (p.title, p.is_shown(area, cx)))
                        .collect();
                    let built_in: Vec<&'static str> =
                        workspaces::built_in(&w.panels).iter().map(|w| w.name).collect();
                    let active = w.saved.active.clone();
                    let saved: Vec<String> = w.saved.saved.keys().cloned().collect();
                    let weak = ws.downgrade();

                    let menu = menu
                        .action_context(focus.clone())
                        .min_w(px(240.))
                        .menu_with_icon("Open vault…", IconName::FolderOpen, Box::new(OpenVault))
                        .when(others, |m| {
                            let (open, swap) = (open.clone(), swap.clone());
                            m.submenu("Switch vault", window, cx, move |m, _, _| {
                                vaults::items(m, open.as_deref(), &swap)
                            })
                        })
                        .menu("New vault…", Box::new(NewVault))
                        .menu("Example world", Box::new(ExampleVault))
                        .when(bare, |m| m.menu("Set up this vault…", Box::new(SetUpVault)))
                        .menu("Import from another program…", Box::new(ImportNotes))
                        .separator();
                    // Only what works before a vault is open.
                    if open.is_none() {
                        return menu
                            .menu("Check for updates", Box::new(CheckForUpdates))
                            .separator()
                            .menu("Quit", Box::new(Quit));
                    }
                    let mut menu = menu
                        .menu("Go to note…", Box::new(OpenSwitcher))
                        .menu("Search inside notes…", Box::new(SearchNotes))
                        .menu("New note…", Box::new(NewNote))
                        .menu("Undo last change", Box::new(UndoChange))
                        .separator();
                    {
                        let weak = weak.clone();
                        menu = menu.submenu_with_icon(
                            Some(IconName::LayoutDashboard.into()),
                            "Panels",
                            window,
                            cx,
                            move |mut m, _, _| {
                                for (ix, (title, on)) in shown.iter().cloned().enumerate() {
                                    let weak = weak.clone();
                                    m = m.item(PopupMenuItem::new(title).checked(on).on_click(
                                        move |_, window, cx| {
                                            let _ = weak.update(cx, |w, cx| w.toggle_panel(ix, window, cx));
                                        },
                                    ));
                                }
                                m
                            },
                        );
                    }
                    {
                        let weak = weak.clone();
                        let built_in = built_in.clone();
                        menu = menu.submenu("Workspaces", window, cx, move |mut m, _, _| {
                            for name in built_in.iter().copied() {
                                let weak = weak.clone();
                                let on = active.as_deref() == Some(name);
                                m = m.item(PopupMenuItem::new(name).checked(on).on_click(
                                    move |_, window, cx| {
                                        let _ = weak.update(cx, |w, cx| w.use_workspace(name, window, cx));
                                    },
                                ));
                            }
                            for name in &saved {
                                let weak = weak.clone();
                                let on = active.as_deref() == Some(name.as_str());
                                let n = name.clone();
                                m = m.item(PopupMenuItem::new(name.clone()).checked(on).on_click(
                                    move |_, window, cx| {
                                        let _ = weak.update(cx, |w, cx| w.use_workspace(&n, window, cx));
                                    },
                                ));
                            }
                            m = m.separator();
                            {
                                let weak = weak.clone();
                                m = m.item(PopupMenuItem::new("Save workspace as…").on_click(
                                    move |_, window, cx| {
                                        let _ = weak.update(cx, |w, cx| w.save_workspace_dialog(window, cx));
                                    },
                                ));
                            }
                            if let Some(name) = active.clone().filter(|a| saved.contains(a)) {
                                let weak = weak.clone();
                                m = m.item(PopupMenuItem::new(format!("Delete “{name}”")).danger().on_click(
                                    move |_, _, cx| {
                                        let _ = weak.update(cx, |w, cx| w.delete_workspace(&name, cx));
                                    },
                                ));
                            }
                            m
                        });
                    }
                    menu = menu
                        .menu(
                            if hidden {
                                "Show the top bar"
                            } else {
                                "Hide the top bar"
                            },
                            Box::new(ToggleTopBar),
                        )
                        .separator()
                        .menu("Command palette…", Box::new(CommandPalette))
                        .menu_with_icon("Plugins", IconName::LayoutDashboard, Box::new(OpenPlugins))
                        .menu_with_icon("Settings", IconName::Settings, Box::new(OpenSettings));
                    menu = match &ready {
                        Some(v) => {
                            let weak = weak.clone();
                            menu.item(
                                PopupMenuItem::new(format!("Restart to update ({v})"))
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        let _ =
                                            weak.update(cx, |w, cx| w.lore.update(cx, |l, cx| l.close(cx)));
                                        update::restart();
                                    }),
                            )
                        }
                        None => menu.menu_with_icon(
                            "Check for updates",
                            IconName::RefreshCw,
                            Box::new(CheckForUpdates),
                        ),
                    };
                    menu.separator().menu("Quit", Box::new(Quit))
                },
            )
    }

    /// The top bar's Views menu: every switched-on plugin's view (Map, Timeline, Generate…), one
    /// button where each used to have its own.
    fn views_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity().downgrade();
        let statuses = self.plugin_panels.statuses(cx);
        let views: Vec<(&'static str, &'static str)> = self
            .panels
            .plugins
            .iter()
            .filter(|(panel, _)| {
                // The core panels are in the Panels list instead, and views with a status button
                // (Publish) open from the bottom bar.
                !workspaces::CORE_PANELS.contains(panel) && !statuses.iter().any(|(p, _)| p == panel)
            })
            .map(|(panel, slot)| (*panel, slot.title))
            .collect();
        Button::new("views-menu")
            .ghost()
            .xsmall()
            .icon(IconName::LayoutDashboard)
            .label("Views")
            .tooltip("Open a view")
            .dropdown_menu(move |mut menu, _, _| {
                for (panel, title) in views.iter().copied() {
                    let this = this.clone();
                    menu = menu.item(PopupMenuItem::new(title).on_click(move |_, window, cx| {
                        let _ = this.update(cx, |w, cx| w.show_view(ViewKind::Plugin(panel), window, cx));
                    }));
                }
                menu
            })
    }

    /// The vault's name in the top bar: click it for the vaults opened on this computer.
    fn vault_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = self.lore.read(cx).root();
        let focus = self.focus_handle.clone();
        let label = open.as_deref().map_or("No vault open".into(), vaults::name);
        let swap = self.swap(cx);
        Button::new("vault-menu")
            .ghost()
            .xsmall()
            .label(label)
            .dropdown_caret(true)
            .tooltip("Switch to a recent vault")
            .dropdown_menu(move |menu, _, _| {
                vaults::items(
                    menu.action_context(focus.clone()).min_w(px(260.)),
                    open.as_deref(),
                    &swap,
                )
                .separator()
                .menu_with_icon("Open vault…", IconName::FolderOpen, Box::new(OpenVault))
                .menu("New vault…", Box::new(NewVault))
            })
    }

    /// [`Workspace::swap_to`], for a menu to call.
    fn swap(&self, cx: &mut Context<Self>) -> vaults::Swap {
        let this = cx.entity().downgrade();
        Rc::new(move |root, window, cx| {
            let _ = this.update(cx, |w, cx| w.swap_to(root, window, cx));
        })
    }

    /// Switch to a vault opened here before.
    fn swap_to(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.lore.read(cx).root();
        if open.is_some_and(|o| config::same_vault(&o, root)) {
            return;
        }
        if root.is_dir() {
            self.open_vault(root, window, cx)
        } else {
            vaults::offer_forget(root, window, cx)
        }
    }

    /// Open the vault at `root`. What was typed in the open one is saved first, and each vault keeps
    /// the notes it has in tabs. If the new one can't be opened, the old one stays.
    fn open_vault(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let left = self.lore.read(cx).root();
        // The same one again: it was just given its traits, say.
        let same = left.as_deref().is_some_and(|l| config::same_vault(l, root));
        if let Some(left) = left.filter(|_| !same) {
            config::remember_tabs(&left, self.close_tabs(window, cx));
        }
        self.lore.update(cx, |l, cx| l.open_vault(root, cx));
        if let Some(e) = self.lore.read(cx).error.clone() {
            window.push_notification(e, cx);
            // Still in the old vault: the main panel shows the note being read there.
            self.lore.update(cx, |_, cx| cx.emit(LoreEvent::NoteOpened));
        }
        if !same {
            // Once the note panels have heard of the vault.
            cx.defer_in(window, |this, window, cx| this.bring_back_tabs(window, cx));
        }
    }

    /// Close every extra note tab. The notes that were open, the main panel's first.
    fn close_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<String> {
        // The main panel takes over now, so none closing hands over to it later, in another vault.
        let main = self.editor.downgrade();
        self.lore.update(cx, |l, _| l.active_editor = Some(main));
        let tabs: Vec<_> = (self.tabs.borrow_mut().drain(..))
            .filter_map(|t| t.upgrade())
            .collect();
        let open = std::iter::once(&self.editor).chain(&tabs);
        let notes = open.filter_map(|e| e.read(cx).shows().cloned()).collect();
        self.dock_area.update(cx, |area, cx| {
            for tab in tabs {
                area.remove_panel(tab, window, cx);
            }
        });
        notes
    }

    /// Open the notes that were in tabs when this vault was left. The main panel is on the one last
    /// read already.
    fn bring_back_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let (Some(root), Some(vault)) = (lore.root(), lore.vault.clone()) else {
            return;
        };
        let mut notes = config::tabs(&root);
        let shown = lore.current_rel();
        if let Some(k) = notes.iter().position(|n| Some(n) == shown.as_ref()) {
            notes.remove(k);
        }
        // Each goes in just after the main panel's tab, so the last goes first.
        for i in notes.iter().rev().filter_map(|n| vault.index_of(n)) {
            self.add_tab(i, window, cx);
        }
        let slot = self.panels.editor.clone();
        self.dock_area.update(cx, |area, cx| slot.show(area, window, cx));
    }

    fn try_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match setup::example() {
            Ok(at) => {
                self.open_vault(&at, window, cx);
                window.push_notification(format!("The example world is in {}", at.display()), cx);
            }
            Err(e) => window.push_notification(format!("Couldn't make the example world: {e}"), cx),
        }
    }

    fn open_vault_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open vault".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.open_vault(&p, window, cx));
            }
        })
        .detach();
    }

    /// Pick a folder for a new vault, open it, and ask what it is for; then what is `next`.
    fn new_vault_dialog(&mut self, next: setup::Next, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Create vault here".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(root) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.open_vault(&root, window, cx);
                    if this.lore.read(cx).error.is_some() {
                        return;
                    }
                    if !lorewright_starter::has_traits(&root) {
                        setup::open(this.lore.clone(), next, window, cx);
                    } else if next == setup::Next::Import {
                        import::open(this.lore.clone(), window, cx);
                    }
                });
            }
        })
        .detach();
    }

    /// Bring notes in from another program: into the open vault, or a new one.
    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.lore.read(cx).vault.is_some() {
            self.save_notes(cx);
            import::open(self.lore.clone(), window, cx);
        } else {
            self.new_vault_dialog(setup::Next::Import, window, cx);
        }
    }

    /// The command palette's list: every workspace action with its keys, then every view.
    fn palette_entries(&self, cx: &mut Context<Self>) -> Vec<note_actions::PaletteEntry> {
        use note_actions::PaletteEntry;
        let focus = self.focus_handle.clone();
        // The palette sits outside the workspace, so an action is handed back to it.
        let act = |label: &str, keys: String, action: Box<dyn Action>| {
            let focus = focus.clone();
            PaletteEntry {
                label: label.to_string().into(),
                keys: keys.into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    window.focus(&focus, cx);
                    window.dispatch_action(action.boxed_clone(), cx);
                }),
            }
        };
        let user = config::keys();
        let mut out: Vec<PaletteEntry> = commands::COMMANDS
            .iter()
            .map(|c| {
                let keys = commands::keys_of(c, &user)
                    .first()
                    .map(|k| commands::shown(k))
                    .unwrap_or_default();
                act(c.label, keys, (c.action)())
            })
            .collect();
        let open = self.lore.read(cx).root();
        for root in config::vaults() {
            if !(open.as_deref()).is_some_and(|o| config::same_vault(o, &root)) {
                let label = format!("Switch to vault: {}", vaults::name(&root));
                out.push(act(&label, String::new(), Box::new(vaults::SwitchVault { root })));
            }
        }
        // Panels and workspaces, as in the Window menu.
        let this = cx.entity().downgrade();
        let area = self.dock_area.read(cx);
        for (ix, p) in self.panels.all().iter().enumerate() {
            // Plugin views have their own "Open" entries below; the core panels are shown and
            // hidden here, as they always were.
            if self
                .panels
                .plugins
                .iter()
                .any(|(name, s)| std::ptr::eq(s, *p) && !workspaces::CORE_PANELS.contains(name))
            {
                continue;
            }
            let this = this.clone();
            let verb = if p.is_shown(area, cx) { "Hide" } else { "Show" };
            out.push(PaletteEntry {
                label: format!("{verb} the {} panel", p.title).into(),
                keys: "".into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = this.update(cx, |w, cx| w.toggle_panel(ix, window, cx));
                }),
            });
        }
        let names: Vec<String> = workspaces::built_in(&self.panels)
            .iter()
            .map(|w| w.name.to_string())
            .chain(self.saved.saved.keys().cloned())
            .collect();
        for name in names {
            let this = this.clone();
            out.push(PaletteEntry {
                label: format!("Workspace: {name}").into(),
                keys: "".into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = this.update(cx, |w, cx| w.use_workspace(&name, window, cx));
                }),
            });
        }
        {
            let this = this.clone();
            out.push(PaletteEntry {
                label: "Save workspace as…".into(),
                keys: "".into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = this.update(cx, |w, cx| w.save_workspace_dialog(window, cx));
                }),
            });
        }
        let mut views: Vec<(String, ViewKind)> = Vec::new();
        for (panel, slot) in &self.panels.plugins {
            if workspaces::CORE_PANELS.contains(panel) {
                continue;
            }
            views.push((slot.title.to_string(), ViewKind::Plugin(panel)));
        }
        for (title, kind) in views {
            let this = this.clone();
            out.push(PaletteEntry {
                label: format!("Open {title}").into(),
                keys: "".into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let _ = this.update(cx, |w, cx| w.show_view(kind, window, cx));
                }),
            });
        }
        // The switched-on plugins' actions offered on the open note.
        let offered = {
            let l = self.lore.read(cx);
            l.vault.as_ref().map_or_else(Vec::new, |v| {
                let acx = lorewright_core::ActionCx::new(v, l.schema.as_deref(), l.current, "");
                lorewright_core::action::offered(&acx)
            })
        };
        for a in offered {
            let this = this.clone();
            out.push(PaletteEntry {
                label: a.label.clone().into(),
                keys: "".into(),
                run: Rc::new(move |window: &mut Window, cx: &mut App| {
                    let a = a.clone();
                    let _ = this.update(cx, |w, cx| {
                        let on = run_action::On {
                            rel: w.lore.read(cx).current_rel(),
                            selection: None,
                        };
                        run_action::run(w.lore.clone(), a, on, window, cx);
                    });
                }),
            });
        }
        out
    }

    /// Ctrl = / Ctrl - / Ctrl 0: text size up, down, or back to the vault's look, as in any
    /// browser or editor. For this session; the size to keep is in Settings.
    fn zoom(&mut self, step: f32, cx: &mut Context<Self>) {
        use gpui_kit::component::Theme;
        if step == 0. {
            let look = self
                .lore
                .read(cx)
                .root()
                .map(|r| look::load(&r))
                .unwrap_or_default();
            look::apply(&look, cx);
            return;
        }
        let theme = Theme::global_mut(cx);
        let size = (f32::from(theme.font_size) + step).clamp(9., 28.);
        theme.font_size = px(size);
        cx.refresh_windows();
    }

    /// Undo the last saved change to the vault (from the journal, so it survives restarts).
    fn undo_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Typing not saved yet is the newest change.
        self.lore.update(cx, |l, cx| l.finish_saves(cx));
        let label = self.lore.read(cx).newest_step();
        let result = self.lore.update(cx, |l, cx| l.undo(cx));
        let msg = match result {
            Ok(label) => format!("Undid: {label}"),
            // Edited since (in another app, or by hand): undoing would overwrite that. Offer to
            // drop the step instead, so older steps can still be undone.
            Err(lorewright_core::tx::TxError::Conflict(rel)) => {
                note_actions::offer_forget(self.lore.clone(), label.unwrap_or_default(), rel, window, cx);
                return;
            }
            Err(e) => format!("Nothing undone: {e}"),
        };
        self.note_panel(cx).update(cx, |e, cx| e.set_status(msg, cx));
    }
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu_top = self.main_menu("menu-top", false, cx);
        let menu_bottom = self.main_menu("menu-bottom", true, cx);
        let vault_menu = self.vault_menu(cx);
        let swap = self.swap(cx);
        let views_menu = self.views_menu(cx);
        let tasks = tasks_bar::indicator(cx.entity().downgrade(), cx);
        let hidden = self.top_bar_hidden;
        let lore = self.lore.read(cx);
        let notes = lore.vault.as_ref().map_or(0, |v| v.notes.len());
        let problems = lore.problem_count;
        let checking = lore.is_checking();
        let error = lore.error.clone();
        let has_vault = lore.vault.is_some();
        let theme = cx.theme();

        // The top bar: the menu, where you are, and the two things you reach for. Status lives in
        // the bottom bar, panels and the rest in the menu.
        let top = h_flex()
            .px_2()
            .py_1()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.title_bar)
            .child(menu_top)
            .child(
                div()
                    .font_family(look::heading_font(cx))
                    .font_semibold()
                    .text_color(theme.primary)
                    .child("Lorewright"),
            )
            .child(vault_menu)
            .when(has_vault, |d| d.child(views_menu))
            .child(div().flex_1())
            .when_some(self.update_ready.clone(), |d, v| {
                d.child(
                    Button::new("restart-update")
                        .primary()
                        .xsmall()
                        .label(format!("Restart to update ({v})"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.lore.update(cx, |l, cx| l.close(cx));
                            update::restart();
                        })),
                )
            })
            .when(has_vault, |d| {
                d.child(
                    Button::new("goto")
                        .outline()
                        .xsmall()
                        .icon(IconName::Search)
                        .label(format!("Go to note…   {}", commands::usual("note.go")))
                        .on_click(
                            cx.listener(|this, _, window, cx| switcher::open(this.lore.clone(), window, cx)),
                        ),
                )
            })
            .child(
                Button::new("hide-top-bar")
                    .ghost()
                    .xsmall()
                    .icon(IconName::ChevronUp)
                    .tooltip(format!("Hide the top bar ({})", commands::usual("view.top_bar")))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_top_bar(cx))),
            );

        let main: AnyElement = if has_vault {
            self.dock_area.clone().into_any_element()
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_xl().font_semibold().child("Welcome to Lorewright"))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("A vault is a folder of Markdown notes on your own computer. One from another Markdown app opens as it is."),
                )
                .when_some(error, |d, e| d.child(div().text_sm().text_color(theme.danger).child(e)))
                .child(
                    h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_2()
                        .child(
                            Button::new("welcome-new")
                                .primary()
                                .icon(IconName::Plus)
                                .label("New vault…")
                                .on_click(cx.listener(|this, _, window, cx| this.new_vault_dialog(setup::Next::NewNote, window, cx))),
                        )
                        .child(
                            Button::new("welcome-open")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("Open vault…")
                                .on_click(cx.listener(|this, _, window, cx| this.open_vault_dialog(window, cx))),
                        )
                        .child(
                            Button::new("welcome-import")
                                .outline()
                                .icon(IconName::ArrowDown)
                                .label("Import from another program…")
                                .on_click(cx.listener(|this, _, window, cx| this.import(window, cx))),
                        )
                        .child(
                            Button::new("welcome-example")
                                .outline()
                                .icon(IconName::Map)
                                .label("Try the example world")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.try_example(window, cx)
                                })),
                        ),
                )
                .children(vaults::welcome(&swap, cx))
                .into_any_element()
        };

        // Plugin views' status buttons (Publish (3) · 1 to pull), for plugins that are on.
        let plugin_status: Vec<_> = self
            .plugin_panels
            .statuses(cx)
            .into_iter()
            .map(|(panel, b)| {
                Button::new(SharedString::from(format!("status-{panel}")))
                    .xsmall()
                    .map(|x| if b.loud { x.outline() } else { x.ghost() })
                    .when_some(b.icon, |x, i| x.icon(i))
                    .label(b.label)
                    .tooltip(b.tooltip)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_view(ViewKind::Plugin(panel), window, cx)
                    }))
            })
            .collect();

        let status = StatusBar::new()
            .when(hidden, |s| {
                s.left(menu_bottom).left(
                    Button::new("show-top-bar")
                        .ghost()
                        .xsmall()
                        .icon(IconName::ChevronDown)
                        .tooltip(format!("Show the top bar ({})", commands::usual("view.top_bar")))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_top_bar(cx))),
                )
            })
            .left(div().text_xs().child(match notes {
                1 => "1 note".into(),
                n => format!("{n} notes"),
            }))
            .left(
                Button::new("problems")
                    .ghost()
                    .xsmall()
                    .label(match problems {
                        0 if checking => "Checking...".to_string(),
                        0 => "No problems".to_string(),
                        1 => "1 problem".to_string(),
                        n => format!("{n} problems"),
                    })
                    .tooltip("Problems found by the checker")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.show_view(ViewKind::Problems, window, cx)),
                    ),
            )
            .right(tasks)
            // With the top bar hidden, a waiting update still shows.
            .when_some(self.update_ready.clone().filter(|_| hidden), |s, v| {
                s.right(
                    Button::new("restart-update-bottom")
                        .primary()
                        .xsmall()
                        .label(format!("Restart to update ({v})"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.lore.update(cx, |l, cx| l.close(cx));
                            update::restart();
                        })),
                )
            });
        // A note left with a clash is out of sight otherwise.
        let status = match self.lore.read(cx).clashes().next().map(str::to_string) {
            Some(rel) => status.right(
                Button::new("settle")
                    .ghost()
                    .xsmall()
                    .icon(IconName::TriangleAlert)
                    .label(format!("{} isn't saved", state::name_of(&rel)))
                    .tooltip("Changed outside Lorewright. Click to choose a version")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lore.update(cx, |l, cx| l.show_draft(&rel, cx))
                    })),
            ),
            None => status,
        };
        let status = plugin_status.into_iter().fold(status, |s, b| s.right(b)).right(
            Button::new("settings")
                .ghost()
                .xsmall()
                .label(format!(
                    "v{} · {}",
                    env!("CARGO_PKG_VERSION"),
                    if update::from_store() {
                        "Store"
                    } else {
                        config::channel().name()
                    }
                ))
                .tooltip("Settings: theme, fonts, colours and updates")
                .on_click(cx.listener(|this, _, window, cx| this.show_view(ViewKind::Settings, window, cx))),
        );

        v_flex()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(cx.listener(|this, _: &OpenVault, window, cx| this.open_vault_dialog(window, cx)))
            .on_action(
                cx.listener(|this, to: &vaults::SwitchVault, window, cx| this.swap_to(&to.root, window, cx)),
            )
            .on_action(cx.listener(|this, _: &NewVault, window, cx| {
                this.new_vault_dialog(setup::Next::NewNote, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExampleVault, window, cx| this.try_example(window, cx)))
            .on_action(cx.listener(|this, _: &ImportNotes, window, cx| this.import(window, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(1., cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(-1., cx)))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.zoom(0., cx)))
            .on_action(cx.listener(|this, _: &ToggleTopBar, _, cx| this.toggle_top_bar(cx)))
            .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| this.check_for_updates(cx)))
            // The rest works on a vault: until one is open, there is nothing for these to show.
            .when(has_vault, |d| {
                d.on_action(cx.listener(|this, _: &OpenSwitcher, window, cx| {
                    switcher::open(this.lore.clone(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &SetUpVault, window, cx| {
                    setup::open(this.lore.clone(), setup::Next::NewNote, window, cx)
                }))
                .on_action(cx.listener(|this, _: &NewTab, window, cx| {
                    if let Some(i) = this.lore.read(cx).current {
                        this.open_tab(i, window, cx)
                    }
                }))
                .on_action(cx.listener(|this, _: &CloseTab, window, cx| this.close_tab(window, cx)))
                .on_action(cx.listener(|this, _: &NextPanel, window, cx| this.cycle_focus(1, window, cx)))
                .on_action(
                    cx.listener(|this, _: &PreviousPanel, window, cx| this.cycle_focus(-1, window, cx)),
                )
                // From the palette (focus is on the workspace): the note panel in use does it.
                .on_action(cx.listener(|this, _: &editor::GoToHeading, window, cx| {
                    this.note_panel(cx)
                        .update(cx, |e, cx| e.go_to_heading(window, cx))
                }))
                .on_action(cx.listener(|this, _: &Save, _, cx| this.save_notes(cx)))
                .on_action(cx.listener(|this, _: &CycleMode, window, cx| {
                    this.note_panel(cx).update(cx, |e, cx| e.cycle_mode(window, cx))
                }))
                .on_action(cx.listener(|this, _: &UndoChange, window, cx| this.undo_change(window, cx)))
                .on_action(cx.listener(|this, _: &Back, _, cx| this.lore.update(cx, |l, cx| l.back(cx))))
                .on_action(
                    cx.listener(|this, _: &Forward, _, cx| this.lore.update(cx, |l, cx| l.forward(cx))),
                )
                .on_action(cx.listener(|this, _: &QuickNewNote, window, cx| {
                    switcher::open_new(this.lore.clone(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &NewNote, window, cx| {
                    this.save_notes(cx);
                    new_note::open(this.lore.clone(), None, window, cx)
                }))
                .on_action(cx.listener(|this, _: &RenameNote, window, cx| {
                    this.save_notes(cx);
                    note_actions::rename(this.lore.clone(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &DeleteNote, window, cx| {
                    this.save_notes(cx);
                    note_actions::delete(this.lore.clone(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &SearchNotes, window, cx| {
                    this.save_notes(cx);
                    search::open(this.lore.clone(), window, cx)
                }))
                .on_action(cx.listener(|this, _: &CommandPalette, window, cx| {
                    let entries = this.palette_entries(cx);
                    note_actions::palette(entries, window, cx)
                }))
                .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                    this.show_view(ViewKind::Settings, window, cx)
                }))
                .on_action(cx.listener(|this, _: &OpenProblems, window, cx| {
                    this.show_view(ViewKind::Problems, window, cx)
                }))
                .on_action(cx.listener(|this, _: &OpenPlugins, window, cx| {
                    this.show_view(ViewKind::Plugins, window, cx)
                }))
            })
            .when(!hidden, |d| d.child(top))
            .children(setup::bar(&self.lore, cx))
            .child(div().flex_1().min_h_0().child(main))
            .child(status)
    }
}

fn main() {
    let began = std::time::Instant::now();
    update::start();
    crashlog::init();
    mac::find_programs();
    // So that a Dataview query's `date(today)` is today here.
    lorewright_dataview::set_zone(jiff::ZonedDateTime::now().offset().seconds());
    let start = std::env::args().nth(1).map(PathBuf::from).filter(|p| p.is_dir());
    // `lorewright .` is a vault to come back to from anywhere.
    let start = start.map(|p| std::path::absolute(&p).unwrap_or(p));
    gpui_kit::application()
        // All of them, since a plugin's panel names its icons in words.
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            look::init(cx);
            // Every command's keys, the user's own where set (Settings, Keyboard shortcuts).
            commands::bind(&config::keys(), cx);
            cx.on_action(|_: &Quit, cx| cx.quit());
            mac::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1500.), px(950.)), cx);
            let options = WindowOptions {
                // How a Linux desktop ties the window to its menu entry and icon.
                app_id: Some("Lorewright".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(500.))),
                inactive_frame_interval: Some(background::INACTIVE_FRAME),
                titlebar: Some(TitlebarOptions {
                    title: Some("Lorewright".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                // The second frame starts once the first is drawn.
                window.on_next_frame(move |window, _| {
                    window.on_next_frame(move |_, _| {
                        log::info!("first drawn after {} ms", began.elapsed().as_millis());
                    });
                });
                cx.new(|cx| Workspace::new(start, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
