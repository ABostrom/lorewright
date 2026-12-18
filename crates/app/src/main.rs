//! Lorewright: a desktop app for typed, linked markdown vaults.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod browser;
mod complete;
mod config;
mod crashlog;
mod details;
mod editor;
mod gen_view;
mod graph_view;
mod look;
mod map_view;
mod outliner;
mod settings_view;
mod state;
mod switcher;
mod sync_view;
mod timeline_view;
mod update;
mod watch;
mod wikilinks;

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{DockArea, DockLayout, DockPlacement, DockSkin, panel_handle};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::editor::NoteEditor;
use crate::state::{Lore, LoreEvent};

actions!(
    lorewright,
    [
        OpenSwitcher,
        OpenVault,
        Save,
        CycleMode,
        Back,
        Forward,
        UndoChange,
        Quit
    ]
);

/// The views beside the editor: they open as tabs in the middle.
struct Views {
    map: Entity<map_view::MapView>,
    graph: Entity<graph_view::GraphView>,
    timeline: Entity<timeline_view::TimelineView>,
    settings: Entity<settings_view::SettingsView>,
    sync: Entity<sync_view::SyncView>,
    generate: Entity<gen_view::GenView>,
}

#[derive(Clone, Copy)]
enum ViewKind {
    Map,
    Graph,
    Timeline,
    Settings,
    Sync,
    Generate,
}

pub struct Workspace {
    lore: Entity<Lore>,
    dock_area: Entity<DockArea>,
    _skin: Rc<DockSkin>,
    editor: Entity<NoteEditor>,
    views: Views,
    focus_handle: FocusHandle,
    /// A downloaded update waiting for a restart.
    update_ready: Option<String>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    fn new(start: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lore = cx.new(|_| Lore::new());
        let (dock_area, skin) = DockSkin::dock_area("lorewright-dock", Some(1), window, cx);

        let outliner = cx.new(|cx| outliner::Outliner::new(lore.clone(), window, cx));
        let editor = cx.new(|cx| NoteEditor::new(lore.clone(), window, cx));
        let details = cx.new(|cx| details::Details::new(lore.clone(), cx));
        let browser = cx.new(|cx| browser::ContentBrowser::new(lore.clone(), window, cx));
        let views = Views {
            map: cx.new(|cx| map_view::MapView::new(lore.clone(), cx)),
            graph: cx.new(|cx| graph_view::GraphView::new(lore.clone(), cx)),
            timeline: cx.new(|cx| timeline_view::TimelineView::new(lore.clone(), cx)),
            settings: cx.new(|cx| settings_view::SettingsView::new(lore.clone(), window, cx)),
            sync: cx.new(|cx| sync_view::SyncView::new(lore.clone(), window, cx)),
            generate: cx.new(|cx| gen_view::GenView::new(lore.clone(), window, cx)),
        };

        // Panels are made once; a saved layout just says where each one sits.
        for (name, handle) in [
            ("NoteEditor", panel_handle(editor.clone())),
            ("Outliner", panel_handle(outliner.clone())),
            ("Details", panel_handle(details.clone())),
            ("ContentBrowser", panel_handle(browser.clone())),
            ("MapView", panel_handle(views.map.clone())),
            ("GraphView", panel_handle(views.graph.clone())),
            ("TimelineView", panel_handle(views.timeline.clone())),
            ("SettingsView", panel_handle(views.settings.clone())),
            ("SyncView", panel_handle(views.sync.clone())),
            ("GenView", panel_handle(views.generate.clone())),
        ] {
            gpui_kit::component::dock::register_panel(cx, name, move |_, _, _| handle.clone());
        }

        let center = DockLayout::v_split().child(
            DockLayout::tabs().panel_view(panel_handle(editor.clone()), cx),
            None,
        );
        let left = DockLayout::v_split().child(
            DockLayout::tabs().panel_view(panel_handle(outliner.clone()), cx),
            None,
        );
        let right = DockLayout::v_split().child(
            DockLayout::tabs().panel_view(panel_handle(details.clone()), cx),
            None,
        );
        let bottom = DockLayout::v_split().child(
            DockLayout::tabs().panel_view(panel_handle(browser.clone()), cx),
            None,
        );
        dock_area.update(cx, |area, cx| {
            area.set_center(center, window, cx);
            for (placement, layout, size) in [
                (DockPlacement::Left, left, px(280.)),
                (DockPlacement::Right, right, px(320.)),
                (DockPlacement::Bottom, bottom, px(240.)),
            ] {
                area.set_dock(placement, layout, window, cx);
                area.set_dock_size(placement, size, window, cx);
            }
        });

        if let Some(state) = config::load_layout() {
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
        subs.push(cx.observe(&views.sync, |_, _, cx| cx.notify()));
        subs.extend([
            cx.subscribe_in(&lore, window, |this: &mut Self, _, ev: &LoreEvent, window, cx| {
                // A saved query shows its results in the content browser, so make sure it's open.
                if matches!(ev, LoreEvent::QueryChosen(_)) {
                    this.dock_area.update(cx, |area, cx| {
                        if !area.is_dock_open(DockPlacement::Bottom) {
                            area.toggle_dock(DockPlacement::Bottom, window, cx);
                        }
                    });
                }
                cx.notify()
            }),
        ]);

        if let Some(root) = start.or_else(config::last_vault) {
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
            }
        })
        .detach();

        // Look for an update in the background (installed copies only).
        cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async { update::fetch() }).await;
            if let Some(v) = found {
                let _ = this.update(cx, |w: &mut Workspace, cx| {
                    w.update_ready = Some(v);
                    cx.notify();
                });
            }
        })
        .detach();

        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Workspace {
            lore,
            dock_area,
            _skin: skin,
            editor,
            views,
            focus_handle,
            update_ready: None,
            _subs: subs,
        }
    }

    /// Open a view as a tab in the middle, or bring it to the front if it is open.
    fn show_view(&mut self, kind: ViewKind, window: &mut Window, cx: &mut Context<Self>) {
        let handle = match kind {
            ViewKind::Map => panel_handle(self.views.map.clone()),
            ViewKind::Graph => panel_handle(self.views.graph.clone()),
            ViewKind::Timeline => panel_handle(self.views.timeline.clone()),
            ViewKind::Settings => panel_handle(self.views.settings.clone()),
            ViewKind::Sync => panel_handle(self.views.sync.clone()),
            ViewKind::Generate => panel_handle(self.views.generate.clone()),
        };
        self.dock_area.update(cx, |area, cx| {
            area.add_panel_view(handle, DockPlacement::Center, None, window, cx)
        });
    }

    fn open_vault_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open vault".into()),
        });
        let lore = self.lore.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                lore.update(cx, |l, cx| l.open_vault(&p, cx));
            }
        })
        .detach();
    }

    /// Undo the last saved change to the vault (from the journal, so it survives restarts).
    fn undo_change(&mut self, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| e.save_now(cx));
        let result = self.lore.update(cx, |l, cx| l.undo(cx));
        let msg = match result {
            Ok(label) => format!("Undid: {label}"),
            Err(e) => format!("Nothing undone: {e}"),
        };
        self.editor.update(cx, |e, cx| e.set_status(msg, cx));
    }

    fn toggle_dock_button(
        id: &'static str,
        icon: IconName,
        tip: &'static str,
        place: DockPlacement,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(icon)
            .tooltip(tip)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.dock_area
                    .update(cx, |area, cx| area.toggle_dock(place, window, cx));
            }))
    }
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lore = self.lore.read(cx);
        let vault_name = lore
            .root()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "No vault open".into());
        let notes = lore.vault.as_ref().map_or(0, |v| v.notes.len());
        let problems = lore.problem_count;
        let error = lore.error.clone();
        let has_vault = lore.vault.is_some();
        let theme = cx.theme();

        let top =
            h_flex()
                .px_2()
                .py_1()
                .gap_2()
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.title_bar)
                .child(
                    div()
                        .font_family(look::heading_font(cx))
                        .font_semibold()
                        .text_color(theme.primary)
                        .child("Lorewright"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(vault_name),
                )
                .child(
                    Button::new("open-vault")
                        .ghost()
                        .xsmall()
                        .icon(IconName::FolderOpen)
                        .label("Open vault…")
                        .on_click(cx.listener(|this, _, _, cx| this.open_vault_dialog(cx))),
                )
                .child(div().flex_1())
                .when_some(self.update_ready.clone(), |d, v| {
                    d.child(
                        Button::new("restart-update")
                            .primary()
                            .xsmall()
                            .label(format!("Restart to update ({v})"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.editor.update(cx, |e, cx| e.save_now(cx));
                                update::restart();
                            })),
                    )
                })
                .when_some(self.views.sync.read(cx).summary(), |d, (files, ahead, behind)| {
                    let mut label = String::from("Publish");
                    if files + ahead > 0 {
                        label = format!("Publish ({})", files.max(ahead));
                    }
                    if behind > 0 {
                        label.push_str(&format!(" · {behind} to pull"));
                    }
                    d.child(
                        Button::new("sync")
                            .xsmall()
                            .map(|b| if behind > 0 { b.outline() } else { b.ghost() })
                            .icon(IconName::Github)
                            .label(label)
                            .tooltip("Publish your changes to GitHub, or pull in changes made elsewhere")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_view(ViewKind::Sync, window, cx)),
                            ),
                    )
                })
                .child(
                    Button::new("settings")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Settings)
                        .label(format!(
                            "v{} · {}",
                            env!("CARGO_PKG_VERSION"),
                            config::channel().name()
                        ))
                        .tooltip("Settings: theme, fonts, colours and updates")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.show_view(ViewKind::Settings, window, cx)),
                        ),
                )
                .children(
                    [
                        ("view-map", "Map", ViewKind::Map),
                        ("view-graph", "Graph", ViewKind::Graph),
                        ("view-timeline", "Timeline", ViewKind::Timeline),
                        ("view-generate", "Generate", ViewKind::Generate),
                    ]
                    .map(|(id, label, kind)| {
                        Button::new(id).ghost().xsmall().label(label).on_click(
                            cx.listener(move |this, _, window, cx| this.show_view(kind, window, cx)),
                        )
                    }),
                )
                .child(
                    Button::new("undo-change")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Undo2)
                        .label("Undo last change")
                        .tooltip("Undo the last saved change (Ctrl Alt Z)")
                        .on_click(cx.listener(|this, _, _, cx| this.undo_change(cx))),
                )
                .child(
                    Button::new("goto")
                        .outline()
                        .xsmall()
                        .icon(IconName::Search)
                        .label("Go to note…   Ctrl K")
                        .on_click(
                            cx.listener(|this, _, window, cx| switcher::open(this.lore.clone(), window, cx)),
                        ),
                );

        let main: AnyElement = if has_vault {
            self.dock_area.clone().into_any_element()
        } else {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_xl().font_semibold().child("Open your vault to begin"))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Pick the repo folder (the one holding docs/ and .types/), or any folder of markdown notes."),
                )
                .when_some(error, |d, e| d.child(div().text_sm().text_color(theme.danger).child(e)))
                .child(
                    Button::new("welcome-open")
                        .primary()
                        .icon(IconName::FolderOpen)
                        .label("Open vault…")
                        .on_click(cx.listener(|this, _, _, cx| this.open_vault_dialog(cx))),
                )
                .into_any_element()
        };

        let status = StatusBar::new()
            .left(Self::toggle_dock_button(
                "t-left",
                IconName::PanelLeft,
                "Outliner",
                DockPlacement::Left,
                cx,
            ))
            .left(Self::toggle_dock_button(
                "t-bottom",
                IconName::PanelBottom,
                "Content Browser",
                DockPlacement::Bottom,
                cx,
            ))
            .left(div().text_xs().child(format!("{notes} notes")))
            .left(div().text_xs().child(if problems == 0 {
                "No problems".to_string()
            } else {
                format!("{problems} problems")
            }))
            .child(Self::toggle_dock_button(
                "t-right",
                IconName::PanelRight,
                "Details",
                DockPlacement::Right,
                cx,
            ));

        v_flex()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(
                cx.listener(|this, _: &OpenSwitcher, window, cx| {
                    switcher::open(this.lore.clone(), window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &OpenVault, _, cx| this.open_vault_dialog(cx)))
            .on_action(cx.listener(|this, _: &Save, _, cx| this.editor.update(cx, |e, cx| e.save_now(cx))))
            .on_action(cx.listener(|this, _: &CycleMode, window, cx| {
                this.editor.update(cx, |e, cx| e.cycle_mode(window, cx))
            }))
            .on_action(cx.listener(|this, _: &UndoChange, _, cx| this.undo_change(cx)))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.lore.update(cx, |l, cx| l.back(cx))))
            .on_action(cx.listener(|this, _: &Forward, _, cx| this.lore.update(cx, |l, cx| l.forward(cx))))
            .child(top)
            .child(div().flex_1().min_h_0().child(main))
            .child(status)
    }
}

fn main() {
    // Must run first: Velopack's install/update hooks call the exe and expect it to exit quickly.
    velopack::VelopackApp::build().run();
    crashlog::init();
    let start = std::env::args().nth(1).map(PathBuf::from).filter(|p| p.is_dir());
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            look::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-k", OpenSwitcher, None),
                KeyBinding::new("cmd-k", OpenSwitcher, None),
                KeyBinding::new("ctrl-p", OpenSwitcher, None),
                KeyBinding::new("ctrl-o", OpenVault, None),
                KeyBinding::new("ctrl-s", Save, None),
                KeyBinding::new("cmd-s", Save, None),
                KeyBinding::new("ctrl-e", CycleMode, None),
                KeyBinding::new("ctrl-alt-z", UndoChange, None),
                KeyBinding::new("alt-left", Back, None),
                KeyBinding::new("alt-right", Forward, None),
                KeyBinding::new("ctrl-q", Quit, None),
            ]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1500.), px(950.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(500.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Lorewright".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Workspace::new(start, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
