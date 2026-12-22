//! The Plugins page: every plugin this vault can use, switched on or off, and more of them to browse,
//! install, update and remove.
//!
//! Switches are the vault's (`.lorewright/plugins.toml`). The plugins somebody installs are this
//! computer's ([`packages`]): once per user, and each vault switches them like a built-in one.
//! Installing or removing one takes effect at once, without a restart.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_host::catalogue::{self, Entry, Index, Status};
use lorewright_plugin_ui::{Info, Plugins, Settings, tasks};
use lorewright_registry::packages;

use crate::new_panels::Choice;
use crate::state::{Lore, LoreEvent};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Installed,
    Browse,
}

pub struct PluginsPage {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    tab: Tab,
    search: Entity<InputState>,
    query: String,
    /// The catalogue as last read (the cached copy until a fresh one arrives).
    index: Option<Index>,
    index_src: String,
    fetching: bool,
    fetch_error: Option<String>,
    /// The plugin being installed, updated or removed.
    busy: Option<String>,
    /// Updates waiting their turn after "Update all".
    queue: Vec<Entry>,
    /// How the last action went: text, and whether it failed.
    note: Option<(String, bool)>,
    fetched_once: bool,
    /// What each plugin leaves out because another has its name: the plugin's id, and a line
    /// saying so. Worked out when the vault or its plugins change, not on every draw.
    clashes: Vec<(&'static str, String)>,
    _subs: Vec<Subscription>,
}

impl PluginsPage {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the catalogue"));
        let subs = vec![
            cx.subscribe(&search, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.query = s.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe(&lore, |this: &mut Self, lore, ev: &LoreEvent, cx| {
                if matches!(ev, LoreEvent::VaultOpened | LoreEvent::PluginsChanged) {
                    this.clashes = clashes(lore.read(cx).root().as_deref());
                    cx.notify();
                }
            }),
        ];
        let clashes = clashes(lore.read(cx).root().as_deref());
        PluginsPage {
            focus_handle: cx.focus_handle(),
            lore,
            tab: Tab::Installed,
            search,
            query: String::new(),
            index: catalogue::cached(),
            index_src: catalogue::index_source(),
            fetching: false,
            fetch_error: None,
            busy: None,
            queue: Vec::new(),
            note: None,
            fetched_once: false,
            clashes,
            _subs: subs,
        }
    }

    /// Read the catalogue's index again, in the background.
    fn fetch(&mut self, cx: &mut Context<Self>) {
        if self.fetching {
            return;
        }
        self.fetching = true;
        self.fetched_once = true;
        let src = self.index_src.clone();
        cx.spawn(async move |this, cx| {
            let r = cx.background_spawn(async move { catalogue::fetch(&src) }).await;
            let _ = this.update(cx, |p: &mut Self, cx| {
                p.fetching = false;
                match r {
                    Ok(i) => {
                        p.index = Some(i);
                        p.fetch_error = None;
                    }
                    Err(e) => p.fetch_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Install or update a plugin from the catalogue, in the background, shown in the
    /// bottom bar's tasks too.
    fn install(&mut self, entry: Entry, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let what = match packages::status(&entry) {
            Status::UpdateAvailable { .. } => "Updating",
            _ => "Installing",
        };
        self.busy = Some(entry.id.clone());
        self.note = None;
        let label = format!("{what} {}", entry.name);
        let task = tasks::start(&label, format!("{} {}", entry.id, entry.version), cx);
        let src = self.index_src.clone();
        cx.spawn(async move |this, cx| {
            let r = cx
                .background_spawn(async move {
                    packages::get(&entry, &src).map(|m| format!("{} {} is installed", m.name, m.version))
                })
                .await;
            let _ = this.update(cx, |p: &mut Self, cx| {
                p.busy = None;
                if r.is_ok() {
                    p.installed_changed(cx);
                }
                p.note = Some(match &r {
                    Ok(t) => (t.clone(), false),
                    Err(e) => (e.clone(), true),
                });
                tasks::finish(task, r, cx);
                if !p.queue.is_empty() {
                    let next = p.queue.remove(0);
                    p.install(next, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Install every update, one after another.
    fn update_all(&mut self, cx: &mut Context<Self>) {
        let mut all = self.updates();
        if all.is_empty() || self.busy.is_some() {
            return;
        }
        let first = all.remove(0);
        self.queue = all;
        self.install(first, cx);
    }

    fn remove(&mut self, id: String, cx: &mut Context<Self>) {
        let gone = packages::uninstall(&id).map(|_| format!("{id} is removed"));
        self.note = Some(match gone {
            Ok(t) => (t, false),
            Err(e) => (e, true),
        });
        self.installed_changed(cx);
        cx.notify();
    }

    /// Run what is installed now.
    fn installed_changed(&self, cx: &mut Context<Self>) {
        crate::new_panels::packages_changed();
        self.lore.update(cx, |l, cx| l.plugins_changed(cx));
    }

    /// Pick a package's folder, or its crate's, which is built first.
    fn install_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Install plugin from folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |p: &mut Self, cx| {
                p.busy = Some(dir.display().to_string());
                p.note = None;
                cx.notify();
            });
            let task = cx.update(|cx| tasks::start("Installing a plugin", dir.display().to_string(), cx));
            let r = cx
                .background_spawn(async move {
                    packages::install(&dir).map(|m| format!("{} {} is installed", m.name, m.version))
                })
                .await;
            let _ = this.update(cx, |p: &mut Self, cx| {
                p.busy = None;
                if r.is_ok() {
                    p.installed_changed(cx);
                }
                p.note = Some(match &r {
                    Ok(t) => (t.clone(), false),
                    Err(e) => (e.clone(), true),
                });
                tasks::finish(task, r, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn set_switch(&mut self, id: &'static str, on: bool, cx: &mut Context<Self>) {
        if let Err(e) = self.lore.update(cx, |l, cx| l.set_plugin(id, on, cx)) {
            self.note = Some((e, true));
        }
        cx.notify();
    }

    /// Show this plugin's panel for the role, in this vault.
    fn pick(&mut self, choice: &Choice, plugin: &str, cx: &mut Context<Self>) {
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let saved = Settings::load(&root).and_then(|mut s| {
            if choice.plugins.first() == Some(&plugin) {
                s.panels.remove(choice.role);
            } else {
                s.panels.insert(choice.role.into(), plugin.into());
            }
            s.save(&root)
        });
        match saved {
            Ok(()) => self.lore.update(cx, |_, cx| cx.emit(LoreEvent::PluginsChanged)),
            Err(e) => self.note = Some((e, true)),
        }
        cx.notify();
    }

    /// Everything in the catalogue, by id.
    fn offers(&self) -> Vec<Entry> {
        let mut all = self.index.as_ref().map_or_else(Vec::new, |i| i.packages.clone());
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    }

    fn updates(&self) -> Vec<Entry> {
        let all = self.index.as_ref().map(packages::updates).unwrap_or_default();
        all.into_iter().cloned().collect()
    }

    /// The button that brings a plugin from the catalogue up to date, if there is something newer.
    fn update_button(&self, id: &str, cx: &mut Context<Self>) -> Option<Button> {
        let entry = self.updates().into_iter().find(|e| e.id == id)?;
        let Status::UpdateAvailable { installed } = packages::status(&entry) else {
            return None;
        };
        Some(
            Button::new(SharedString::from(format!("update-{id}")))
                .small()
                .primary()
                .label(format!("Update {installed} → {}", entry.version))
                .disabled(self.busy.is_some())
                .on_click(cx.listener(move |this, _, _, cx| this.install(entry.clone(), cx))),
        )
    }
}

impl EventEmitter<PanelEvent> for PluginsPage {}

impl Focusable for PluginsPage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for PluginsPage {
    fn panel_name(&self) -> &'static str {
        "PluginsPage"
    }
}

impl Panel for PluginsPage {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Plugins"
    }
}

/// The name clashes between the plugins on in the vault at `root`, each under the plugin that
/// lost its name.
fn clashes(root: Option<&std::path::Path>) -> Vec<(&'static str, String)> {
    let settings = root.map(crate::plugins::settings).unwrap_or_default();
    let all = crate::plugins::all();
    let clashes = all.installed(&settings, None).clashes;
    clashes
        .into_iter()
        .map(|c| {
            let kept = all.get(c.kept).map_or(c.kept, |p| p.info().name);
            let line = format!("Its {} '{}' is left out: {kept} has that name", c.what, c.name);
            (c.dropped, line)
        })
        .collect()
}

fn small(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A rounded box round one plugin.
fn card(cx: &App) -> Div {
    let theme = cx.theme();
    h_flex()
        .gap_3()
        .items_start()
        .p_3()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
}

/// What every plugin in the catalogue can and can't do, shown before installing.
const SANDBOX: &str = "These run in a sandbox. They work on this vault's notes, and can't reach the network, other vaults or the rest of your computer; anything more is listed on each as \"Also\".";

/// Which copy of one of Lorewright's own plugins runs.
fn copy(id: &str) -> String {
    match packages::running(id) {
        Some(p) => format!("runs as a package, v{}", p.manifest.version),
        None => "built in".into(),
    }
}

impl PluginsPage {
    /// A plugin's row on the Installed tab: its switch for this vault, and for an installed one,
    /// its version, an update if there is one, and Remove.
    fn plugin_row(
        &self,
        info: &Info,
        on: bool,
        has_vault: bool,
        needs: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = info.id;
        let package = packages::installed().into_iter().find(|p| p.manifest.id == id);
        let mut text = v_flex()
            .flex_1()
            .gap_0p5()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().text_sm().child(info.name))
                    .child(small(info.kind.name(), cx))
                    .when(info.experimental, |d| d.child(small("experimental", cx)))
                    .when_some(package, |d, p| {
                        d.child(small(format!("v{}", p.manifest.version), cx))
                    })
                    .when(package.is_none(), |d| d.child(small(copy(id), cx))),
            )
            .child(small(info.about, cx))
            .when_some(needs, |d, n| d.child(small(n, cx)))
            .children(
                self.clashes
                    .iter()
                    .filter(|(dropped, _)| *dropped == id)
                    .map(|(_, line)| small(line.clone(), cx).text_color(cx.theme().warning)),
            );
        let mut buttons = h_flex().gap_2();
        if let Some(p) = package {
            let writes = &p.manifest.needs.write;
            if !writes.is_empty() {
                text = text.child(small(format!("Also: writes files in {}", writes.join(", ")), cx));
            }
            buttons = buttons
                .children(self.update_button(id, cx))
                .child(self.remove_button(id, cx));
        }
        card(cx)
            .child(
                Switch::new(SharedString::from(format!("plugin-switch-{id}")))
                    .checked(on)
                    .disabled(!has_vault)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| this.set_switch(id, *on, cx))),
            )
            .child(text)
            .child(buttons)
    }

    /// The panels more than one plugin could show, each with a button for each plugin.
    fn choices(&self, all: &Plugins, cx: &mut Context<Self>) -> Option<Div> {
        let root = self.lore.read(cx).root()?;
        let choices = crate::plugins::seating(Some(&root)).choices();
        if choices.is_empty() {
            return None;
        }
        let rows = choices.into_iter().map(|c| {
            let c = std::rc::Rc::new(c);
            let buttons = c.plugins.iter().map(|&id| {
                let choice = c.clone();
                Button::new(SharedString::from(format!("pick-{}-{id}", c.role)))
                    .small()
                    .map(|b| if id == c.now { b.primary() } else { b.outline() })
                    .label(all.get(id).map_or(id, |p| p.info().name))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(&choice, id, cx)))
            });
            h_flex()
                .gap_2()
                .child(div().w(px(140.)).text_sm().child(c.title))
                .children(buttons.collect::<Vec<_>>())
        });
        let rows: Vec<_> = rows.collect();
        Some(
            v_flex()
                .gap_2()
                .child(heading("Panels more than one plugin has", cx))
                .children(rows),
        )
    }

    fn remove_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(SharedString::from(format!("remove-{id}")))
            .small()
            .outline()
            .label("Remove")
            .disabled(self.busy.is_some())
            .on_click(cx.listener(move |this, _, _, cx| this.remove(id.into(), cx)))
    }

    fn installed_tab(&self, cx: &mut Context<Self>) -> Div {
        let root = self.lore.read(cx).root();
        let settings = root.as_deref().map(crate::plugins::settings).unwrap_or_default();
        let all = crate::plugins::all();
        let yours = packages::installed();
        let (mut builtin, mut exts) = (v_flex().gap_2(), v_flex().gap_2());
        let mut n_ext = 0;
        for p in all.all() {
            let info = p.info();
            let missing = all.needs_missing(&settings, info.id);
            let needs = if settings.is_on(&info) && !missing.is_empty() {
                Some(format!("Off until {} is on", missing.join(", ")))
            } else if !p.requires().is_empty() {
                Some(format!("Needs {}", p.requires().join(", ")))
            } else {
                None
            };
            let row = self.plugin_row(&info, settings.is_on(&info), root.is_some(), needs, cx);
            if yours.iter().any(|p| p.manifest.id == info.id) {
                exts = exts.child(row);
                n_ext += 1;
            } else {
                builtin = builtin.child(row);
            }
        }
        let updates = self.updates();
        v_flex()
            .gap_4()
            .when(root.is_none(), |d| {
                d.child(small("Open a vault to switch plugins on or off: each vault keeps its own switches.", cx))
            })
            .when(!updates.is_empty(), |d| {
                let busy = self.busy.is_some();
                d.child(
                    h_flex()
                        .gap_3()
                        .child(div().text_sm().child(format!(
                            "{} update{} ready",
                            updates.len(),
                            if updates.len() == 1 { "" } else { "s" }
                        )))
                        .child(
                            Button::new("update-all")
                                .small()
                                .primary()
                                .label("Update all")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.update_all(cx))),
                        ),
                )
            })
            .children(self.choices(&all, cx))
            .child(heading("Installed by you", cx))
            .child(if n_ext == 0 {
                v_flex().child(small(
                    "None installed yet. Browse the catalogue, or install one from a folder.",
                    cx,
                ))
            } else {
                exts
            })
            .child(heading("Built in", cx))
            .child(builtin)
            .child(small(
                "Switches are saved in this vault's .lorewright/plugins.toml; the CLI follows them. Plugins you install are there for everyone on this computer.",
                cx,
            ))
    }

    fn browse_tab(&self, cx: &mut Context<Self>) -> Div {
        let q = self.query.to_lowercase();
        let mut list = v_flex().gap_2();
        let mut shown = 0;
        for e in self.offers() {
            let hay = format!("{} {} {} {}", e.id, e.name, e.description, e.authors.join(" ")).to_lowercase();
            if !q.is_empty() && !hay.contains(&q) {
                continue;
            }
            shown += 1;
            list = list.child(self.catalogue_row(&e, cx));
        }
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.search).small()))
                    .child(
                        Button::new("refresh-catalogue")
                            .small()
                            .outline()
                            .label(if self.fetching { "Reading…" } else { "Refresh" })
                            .disabled(self.fetching)
                            .on_click(cx.listener(|this, _, _, cx| this.fetch(cx))),
                    ),
            )
            .when_some(self.fetch_error.clone(), |d, e| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(format!("Couldn't read the catalogue: {e}")),
                )
            })
            .child(if shown > 0 {
                list
            } else if self.index.is_none() && self.fetching {
                v_flex().child(small("Reading the catalogue…", cx))
            } else if self.index.is_none() {
                v_flex().child(small("The catalogue hasn't been read yet.", cx))
            } else if q.is_empty() {
                v_flex().child(small("The catalogue has no plugins yet.", cx))
            } else {
                v_flex().child(small(
                    format!("Nothing in the catalogue matches '{}'.", self.query),
                    cx,
                ))
            })
            .child(small(SANDBOX, cx))
            .child(small(format!("Catalogue: {}", self.index_src), cx))
    }

    fn catalogue_row(&self, e: &Entry, cx: &mut Context<Self>) -> Div {
        let status = packages::status(e);
        let busy = self.busy.is_some();
        let this_busy = self.busy.as_deref() == Some(e.id.as_str());
        let id = SharedString::from(format!("get-{}", e.id));
        let again = e.clone();
        let button = match (&status, e.runs_here()) {
            (_, false) => Button::new(id)
                .small()
                .outline()
                .label("Needs a newer Lorewright")
                .disabled(true),
            (Status::NotInstalled, _) => Button::new(id)
                .small()
                .primary()
                .label(if this_busy { "Installing…" } else { "Install" })
                .disabled(busy)
                .on_click(cx.listener(move |this, _, _, cx| this.install(again.clone(), cx))),
            (Status::UpdateAvailable { installed }, _) => Button::new(id)
                .small()
                .primary()
                .label(if this_busy {
                    "Updating…".to_string()
                } else {
                    format!("Update {installed} → {}", e.version)
                })
                .disabled(busy)
                .on_click(cx.listener(move |this, _, _, cx| this.install(again.clone(), cx))),
            (Status::Installed, _) => Button::new(id)
                .small()
                .outline()
                .label("Installed")
                .disabled(true),
        };
        let mut bits = e.provides.clone();
        if !e.authors.is_empty() {
            bits.push(format!("by {}", e.authors.join(", ")));
        }
        card(cx)
            .child(
                v_flex()
                    .flex_1()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().text_sm().child(e.name.clone()))
                            .child(small(format!("v{}", e.version), cx))
                            .when_some(e.kind.clone(), |d, k| d.child(small(k, cx))),
                    )
                    .child(small(e.description.clone(), cx))
                    .when(!bits.is_empty(), |d| d.child(small(bits.join(" · "), cx)))
                    .children(e.capabilities.iter().map(|c| small(format!("Also: {c}"), cx)))
                    .when(!e.repository.is_empty(), |d| {
                        d.child(small(e.repository.clone(), cx))
                    }),
            )
            .child(button)
    }
}

fn heading(text: &str, cx: &App) -> Div {
    div()
        .font_family(crate::look::heading_font(cx))
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_uppercase())
}

impl Render for PluginsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Read the catalogue the first time the page is drawn, so updates show without asking.
        if !self.fetched_once {
            self.fetch(cx);
        }
        let n_updates = self.updates().len();
        let tab_button = |t: Tab, label: String, cx: &mut Context<Self>| {
            Button::new(SharedString::from(label.clone()))
                .small()
                .map(|b| if self.tab == t { b.primary() } else { b.ghost() })
                .label("Remove")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = t;
                    cx.notify();
                }))
        };
        let installed_label = if n_updates > 0 {
            format!(
                "Installed ({n_updates} update{})",
                if n_updates == 1 { "" } else { "s" }
            )
        } else {
            "Installed".to_string()
        };
        let body = match self.tab {
            Tab::Installed => self.installed_tab(cx),
            Tab::Browse => self.browse_tab(cx),
        };
        let theme = cx.theme();
        v_flex()
            .id("plugins-page")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus_handle)
            .p_4()
            .gap_4()
            .child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .child(
                        div()
                            .font_family(crate::look::heading_font(cx))
                            .text_2xl()
                            .text_color(theme.foreground)
                            .child("Plugins"),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("install-folder")
                            .small()
                            .outline()
                            .label("Install from folder…")
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.install_folder(cx))),
                    ),
            )
            .child(small(
                "Panels, checker rules, world packs, commands and export formats. The ones you install run in a sandbox.",
                cx,
            ))
            .child(
                h_flex()
                    .gap_1()
                    .child(tab_button(Tab::Installed, installed_label, cx))
                    .child(tab_button(Tab::Browse, "Browse".to_string(), cx)),
            )
            .when_some(self.note.clone(), |d, (text, bad)| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(if bad {
                            cx.theme().danger
                        } else {
                            cx.theme().success
                        })
                        .child(text),
                )
            })
            .child(body)
    }
}
