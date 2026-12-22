//! The Plugins page: every plugin this vault can use, switched on or off, and more of them to browse,
//! install, update and remove. Browse shows them all as cards, Installed the ones here with their
//! switches, and Updates what is newer in the catalogue. The side says what the chosen one adds and
//! what it asks to do, which is asked again before it is installed.
//!
//! Switches are the vault's (`.lorewright/plugins.toml`). The plugins somebody installs are this
//! computer's ([`packages`]): once per user, and each vault switches them like a built-in one.
//! Installing or removing one takes effect at once, without a restart.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin::manifest::Manifest;
use lorewright_plugin_host::catalogue::{self, Entry, Index, Status};
use lorewright_plugin_ui::{Plugins, Settings, tasks};
use lorewright_registry::packages;

use crate::new_panels::Choice;
use crate::state::{Lore, LoreEvent};

mod list;

use list::{Group, Item, Place};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Browse,
    Installed,
    Updates,
}

/// Whether a plugin is on in this vault.
struct Switched {
    id: String,
    on: bool,
    /// What it needs, or waits for.
    needs: Option<String>,
}

pub struct PluginsPage {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    tab: Tab,
    search: Entity<InputState>,
    query: String,
    /// Show only this kind.
    group: Option<Group>,
    /// Every plugin here and in the catalogue, and which are on: made again when either changes,
    /// not on every draw.
    items: Vec<Item>,
    switched: Vec<Switched>,
    /// The plugin the side is about.
    chosen: Option<String>,
    /// How wide the page is, to fit the cards.
    width: Pixels,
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
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search plugins"));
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
                    this.list_again(cx);
                }
            }),
        ];
        let clashes = clashes(lore.read(cx).root().as_deref());
        let mut page = PluginsPage {
            focus_handle: cx.focus_handle(),
            lore,
            tab: Tab::Browse,
            search,
            query: String::new(),
            group: None,
            items: Vec::new(),
            switched: Vec::new(),
            chosen: None,
            width: px(900.),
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
        };
        page.list_again(cx);
        page
    }

    /// Make the list of plugins again, and look at the vault's switches.
    fn list_again(&mut self, cx: &mut Context<Self>) {
        let root = self.lore.read(cx).root();
        let settings = root.as_deref().map(crate::plugins::settings).unwrap_or_default();
        let all = crate::plugins::all();
        let installed = packages::installed();
        let (mut yours, mut own) = (Vec::new(), Vec::new());
        self.switched.clear();
        for p in all.all() {
            let info = p.info();
            let missing = all.needs_missing(&settings, info.id);
            let on = settings.is_on(&info);
            self.switched.push(Switched {
                id: info.id.into(),
                on,
                needs: if on && !missing.is_empty() {
                    Some(format!("Off until {} is on", missing.join(", ")))
                } else if !p.requires().is_empty() {
                    Some(format!("Needs {}", p.requires().join(", ")))
                } else {
                    None
                },
            });
            if let Some(p) = installed.iter().find(|p| p.manifest.id == info.id) {
                yours.push(Item::of(&p.manifest, Place::Installed));
            } else if let Some(p) = packages::running(info.id) {
                own.push(Item::of(&p.manifest, Place::Own));
            } else {
                own.push(Item::of(&Manifest::of(*p, ""), Place::Own));
            }
        }
        yours.append(&mut own);
        self.items = list::with_catalogue(yours, self.index.as_ref());
        cx.notify();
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
                        p.list_again(cx);
                    }
                    Err(e) => p.fetch_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Say what a plugin asks to do, and install it if the user agrees. An update that asks for
    /// nothing new goes straight in.
    fn ask(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        // It stays the one the side is about, wherever it is in the list once installed.
        self.chosen = Some(entry.id.clone());
        let update = matches!(packages::status(&entry), Status::UpdateAvailable { .. });
        let (title, line, asks) = if update {
            let more = self.asks_more(&entry);
            if more.is_empty() {
                return self.install(entry, cx);
            }
            (
                format!("Update {}?", entry.name),
                "The new version also asks to:",
                more,
            )
        } else {
            let item = self.items.iter().find(|i| i.id == entry.id);
            let asks = item.map(|i| i.asks.clone()).unwrap_or_default();
            (format!("Install {}?", entry.name), "This plugin asks to:", asks)
        };
        let page = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let (asks, page, entry) = (asks.clone(), page.clone(), entry.clone());
            dialog
                .title(title.clone())
                .w(px(460.))
                .content(move |content, _, cx| {
                    content
                        .gap_3()
                        .child(muted(line, cx))
                        .child(ticked(&asks, cx))
                        .child(muted(SANDBOX, cx))
                })
                .footer(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            Button::new("ask-cancel")
                                .outline()
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("ask-allow")
                                .primary()
                                .label(if update {
                                    "Allow and update"
                                } else {
                                    "Allow and install"
                                })
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let entry = entry.clone();
                                    let _ = page.update(cx, |p, cx| p.install(entry, cx));
                                }),
                        ),
                )
        });
    }

    /// What this version asks for that the one installed doesn't.
    fn asks_more(&self, entry: &Entry) -> Vec<String> {
        let now = packages::read(&entry.id).and_then(Result::ok);
        list::asks_more(now.as_ref(), entry)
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

    /// The updates that ask for nothing new, which can go in together.
    fn plain_updates(&self) -> Vec<Entry> {
        let mut all = self.updates();
        all.retain(|e| self.asks_more(e).is_empty());
        all
    }

    /// Install every update that asks for nothing new, one after another.
    fn update_all(&mut self, cx: &mut Context<Self>) {
        let mut all = self.plain_updates();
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

    fn set_switch(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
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
                .on_click(cx.listener(move |this, _, window, cx| this.ask(entry.clone(), window, cx))),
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

fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    small(text, cx).text_sm()
}

fn heading(text: &str, cx: &App) -> Div {
    div()
        .font_family(crate::look::heading_font(cx))
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_uppercase())
}

/// What a plugin asks to do, a line each.
fn ticked(lines: &[String], cx: &App) -> Div {
    v_flex().children(lines.iter().map(|line| {
        h_flex()
            .gap_2()
            .items_start()
            .py_1p5()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Icon::default()
                    .path("icons/check.svg")
                    .small()
                    .flex_none()
                    .mt_0p5()
                    .text_color(cx.theme().primary),
            )
            .child(div().flex_1().min_w_0().text_sm().child(line.clone()))
    }))
}

/// A kind's picture, on a square of its colour.
fn picture(group: Group, cx: &App) -> Div {
    let (dark, light) = group.colours();
    let hex = if crate::look::is_light() { light } else { dark };
    let colour = crate::look::parse_hex(hex).unwrap_or(cx.theme().foreground);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded(px(8.))
        .bg(colour.opacity(0.15))
        .text_color(colour)
        .child(
            Icon::default()
                .path(format!("icons/{}.svg", group.icon()))
                .size(px(22.)),
        )
}

/// A small word in a box.
fn badge(text: &'static str, colour: Hsla) -> Div {
    div()
        .flex_none()
        .px_1p5()
        .text_xs()
        .rounded(px(4.))
        .border_1()
        .border_color(colour.opacity(0.4))
        .text_color(colour)
        .child(text)
}

/// What every plugin in the catalogue can and can't do, shown before installing.
const SANDBOX: &str = "It runs in a sandbox and can do nothing more than this: no network, no other vaults, no other files. You can turn it off any time.";

/// The narrowest a card may be, the gap between cards, the space round them, and the side's width.
const CARD: f32 = 230.;
const GAP: f32 = 10.;
const PAD: f32 = 16.;
const SIDE: f32 = 320.;

impl PluginsPage {
    fn switched(&self, id: &str) -> Option<&Switched> {
        self.switched.iter().find(|s| s.id == id)
    }

    /// The plugins the search and the chosen kind leave.
    fn found(&self) -> Vec<&Item> {
        let mut items: Vec<_> = self
            .items
            .iter()
            .filter(|i| i.matches(self.group, &self.query))
            .collect();
        // What could be installed comes first when browsing.
        if self.tab == Tab::Browse {
            items.sort_by_key(|i| i.place != Place::Catalogue);
        } else {
            items.retain(|i| i.place != Place::Catalogue);
        }
        items
    }

    fn choose(&mut self, id: String, cx: &mut Context<Self>) {
        self.chosen = Some(id);
        cx.notify();
    }

    fn badges(&self, i: &Item, cx: &App) -> Div {
        let off = self.switched(&i.id).is_some_and(|s| !s.on);
        let theme = cx.theme();
        h_flex()
            .gap_1()
            .flex_wrap()
            .when(i.place != Place::Catalogue && !off, |d| {
                d.child(badge("Installed", theme.success))
            })
            .when(off, |d| d.child(badge("Off", theme.muted_foreground)))
            .when(i.experimental, |d| d.child(badge("Experimental", theme.warning)))
    }

    /// The search box and the kinds to pick from.
    fn finder(&self, cx: &mut Context<Self>) -> Div {
        let kinds = std::iter::once(None).chain(Group::ALL.map(Some));
        let chips: Vec<_> = kinds
            .map(|g| {
                let on = self.group == g;
                let theme = cx.theme();
                let name = g.map_or("All", Group::name);
                div()
                    .id(SharedString::from(format!("kind-{name}")))
                    .px_2p5()
                    .py_0p5()
                    .rounded_full()
                    .border_1()
                    .border_color(if on { theme.primary } else { theme.border })
                    .text_sm()
                    .text_color(if on {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(theme.primary))
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.group = g;
                        cx.notify();
                    }))
            })
            .collect();
        v_flex()
            .gap_2()
            .child(Input::new(&self.search).cleanable(true))
            .child(h_flex().gap_1p5().flex_wrap().children(chips))
    }

    fn card(&self, i: &Item, chosen: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let id = i.id.clone();
        v_flex()
            .id(SharedString::from(format!("card-{id}")))
            .min_w_0()
            .gap_2()
            .p_3()
            .rounded(px(8.))
            .border_1()
            .border_color(if chosen { theme.primary } else { theme.border })
            .bg(theme.secondary.opacity(0.4))
            .cursor_pointer()
            .when(!chosen, |d| d.hover(|s| s.border_color(theme.muted_foreground)))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(id.clone(), cx)))
            .child(
                h_flex().gap_3().child(picture(i.group, cx)).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_semibold().truncate().child(i.name.clone()))
                        .child(small(i.byline(), cx).truncate()),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .text_ellipsis()
                    .line_clamp(3)
                    .child(i.about.clone()),
            )
            .child(self.badges(i, cx))
    }

    fn browse_tab(&self, items: &[&Item], chosen: Option<&str>, main: f32, cx: &mut Context<Self>) -> Div {
        let columns = ((main - 2. * PAD + GAP) / (CARD + GAP)).floor().max(1.) as u16;
        let cards: Vec<_> = items
            .iter()
            .map(|i| self.card(i, chosen == Some(i.id.as_str()), cx))
            .collect();
        v_flex()
            .gap_3()
            .child(div().grid().grid_cols(columns).gap(px(GAP)).children(cards))
            .child(self.catalogue_line(cx))
    }

    /// Where the catalogue is and how reading it went, with a button to read it again.
    fn catalogue_line(&self, cx: &mut Context<Self>) -> Div {
        // Until somebody shares a plugin there is no catalogue to read, and nothing is wrong.
        let unpublished = |e: &String| self.index_src == catalogue::DEFAULT_INDEX && e.contains("404");
        let line = match &self.fetch_error {
            _ if self.fetching => small("Reading the catalogue of shared plugins…", cx),
            Some(e) if unpublished(e) => small(
                "The catalogue of shared plugins isn't open yet, so these are Lorewright's own.",
                cx,
            ),
            Some(e) => small(format!("Couldn't read the catalogue: {e}"), cx).text_color(cx.theme().danger),
            None => small(format!("Catalogue: {}", self.index_src), cx),
        };
        h_flex().gap_2().child(line.flex_1().min_w_0()).child(
            Button::new("refresh-catalogue")
                .small()
                .outline()
                .label("Refresh")
                .disabled(self.fetching)
                .on_click(cx.listener(|this, _, _, cx| this.fetch(cx))),
        )
    }

    /// A plugin across the page: its picture, `line` under its name, and `end` at the right.
    fn row(
        &self,
        i: &Item,
        chosen: bool,
        line: Div,
        end: AnyElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let id = i.id.clone();
        h_flex()
            .id(SharedString::from(format!("row-{id}")))
            .gap_3()
            .p_3()
            .rounded(px(8.))
            .border_1()
            .border_color(if chosen { theme.primary } else { theme.border })
            .bg(theme.secondary.opacity(0.4))
            .cursor_pointer()
            .when(!chosen, |d| d.hover(|s| s.border_color(theme.muted_foreground)))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(id.clone(), cx)))
            .child(picture(i.group, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().font_semibold().truncate().child(i.name.clone()))
                            .when(i.experimental, |d| {
                                d.child(badge("Experimental", cx.theme().warning))
                            }),
                    )
                    .child(line),
            )
            .child(end)
    }

    /// The switch for this vault. Its clicks don't reach the row under it.
    fn switch(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let on = self.switched(id).is_some_and(|s| s.on);
        let has_vault = self.lore.read(cx).root().is_some();
        let name = SharedString::from(format!("plugin-switch-{id}"));
        let id = id.to_string();
        div()
            .id(SharedString::from(format!("{name}-box")))
            .flex_none()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Switch::new(name)
                    .checked(on)
                    .disabled(!has_vault)
                    .on_click(cx.listener(move |this, on: &bool, _, cx| this.set_switch(&id, *on, cx))),
            )
            .into_any_element()
    }

    fn installed_tab(&self, items: &[&Item], chosen: Option<&str>, cx: &mut Context<Self>) -> Div {
        let has_vault = self.lore.read(cx).root().is_some();
        let rows: Vec<_> = items
            .iter()
            .map(|i| {
                let about = std::iter::once(i.byline()).chain(i.brings.iter().cloned());
                let line = v_flex()
                    .child(small(about.collect::<Vec<_>>().join(" · "), cx))
                    .children(self.troubles(&i.id, cx));
                let end = self.switch(&i.id, cx);
                self.row(i, chosen == Some(i.id.as_str()), line, end, cx)
            })
            .collect();
        v_flex()
            .gap_4()
            .when(!has_vault, |d| {
                d.child(small("Open a vault to switch plugins on or off: each vault keeps its own switches.", cx))
            })
            .children(self.choices(&crate::plugins::all(), cx))
            .child(v_flex().gap_2().children(rows))
            .child(small(
                "Switches are saved in this vault's .lorewright/plugins.toml; the CLI follows them. Plugins you install are there for everyone on this computer.",
                cx,
            ))
    }

    /// What a plugin waits for, and what it leaves out because another has the name.
    fn troubles(&self, id: &str, cx: &App) -> Vec<Div> {
        let needs = self.switched(id).and_then(|s| s.needs.clone());
        let clashes = self.clashes.iter().filter(|(dropped, _)| *dropped == id);
        needs
            .map(|n| small(n, cx))
            .into_iter()
            .chain(clashes.map(|(_, line)| small(line.clone(), cx).text_color(cx.theme().warning)))
            .collect()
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

    fn updates_tab(&self, updates: &[Entry], chosen: Option<&str>, cx: &mut Context<Self>) -> Div {
        if updates.is_empty() {
            return v_flex().child(muted(
                "Everything you installed is up to date. Lorewright's own plugins are updated with it.",
                cx,
            ));
        }
        let rows: Vec<_> = updates
            .iter()
            .filter_map(|e| {
                let i = self.items.iter().find(|i| i.id == e.id)?;
                let more = self.asks_more(e);
                let line = if more.is_empty() {
                    small("Asks for nothing new.", cx)
                } else {
                    small(format!("Also asks to: {}", more.join("; ")), cx).text_color(cx.theme().warning)
                };
                let end = self.update_button(&e.id, cx)?.into_any_element();
                Some(self.row(i, chosen == Some(e.id.as_str()), line, end, cx))
            })
            .collect();
        v_flex()
            .gap_3()
            .when(self.plain_updates().len() > 1, |d| {
                d.child(
                    h_flex().child(
                        Button::new("update-all")
                            .small()
                            .primary()
                            .label("Update all")
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.update_all(cx))),
                    ),
                )
            })
            .child(v_flex().gap_2().children(rows))
    }

    /// Everything about one plugin, and what can be done with it.
    fn side(&self, i: &Item, cx: &mut Context<Self>) -> Div {
        let part = |title: &'static str, cx: &App| small(title, cx).text_sm().mt_3();
        v_flex()
            .gap_2()
            .p_4()
            .child(picture(i.group, cx))
            .child(div().text_xl().font_semibold().child(i.name.clone()))
            .child(small(format!("{} · {}", i.byline(), i.group.name()), cx))
            .child(self.badges(i, cx))
            .child(div().text_sm().child(i.about.clone()))
            .children(self.troubles(&i.id, cx))
            .child(self.buttons(i, cx))
            .when(!i.adds.is_empty(), |d| {
                d.child(part("What it adds", cx)).child(
                    v_flex()
                        .gap_1()
                        .children(i.adds.iter().map(|a| div().text_sm().child(a.clone()))),
                )
            })
            .child(part(
                if i.place == Place::Own {
                    "What it can do"
                } else {
                    "It asks to"
                },
                cx,
            ))
            .child(ticked(&i.asks, cx))
            .when(i.place != Place::Own, |d| d.child(small(SANDBOX, cx)))
    }

    fn buttons(&self, i: &Item, cx: &mut Context<Self>) -> Div {
        let id = i.id.clone();
        let busy = self.busy.is_some();
        let has_vault = self.lore.read(cx).root().is_some();
        let on = self.switched(&id).is_some_and(|s| s.on);
        let to_install = i.entry.clone().filter(|_| i.place == Place::Catalogue);
        // Only a web page: the catalogue says where this is, and anybody can add to it.
        let source = Some(i.repository.clone()).filter(|r| r.starts_with("https://"));
        h_flex()
            .gap_2()
            .flex_wrap()
            .when_some(to_install, |d, entry| {
                let here = entry.runs_here();
                let label = match self.busy.as_deref() {
                    _ if !here => "Needs a newer Lorewright",
                    Some(b) if b == entry.id => "Installing…",
                    _ => "Install",
                };
                d.child(
                    Button::new("side-install")
                        .primary()
                        .label(label)
                        .disabled(busy || !here)
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.ask(entry.clone(), window, cx)),
                        ),
                )
            })
            .children(self.update_button(&id, cx))
            .when(i.place != Place::Catalogue, |d| {
                let id = id.clone();
                d.child(
                    Button::new("side-switch")
                        .small()
                        .outline()
                        .label(if on { "Turn off" } else { "Turn on" })
                        .disabled(!has_vault)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_switch(&id, !on, cx))),
                )
            })
            .when(i.place == Place::Installed, |d| {
                d.child(
                    Button::new("side-remove")
                        .small()
                        .outline()
                        .label("Remove")
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, _, cx| this.remove(id.clone(), cx))),
                )
            })
            .when_some(source, |d, url| {
                d.child(
                    Button::new("side-source")
                        .small()
                        .outline()
                        .label("Source")
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                )
            })
    }

    fn top(&self, updates: usize, cx: &mut Context<Self>) -> Div {
        let here = self.items.iter().filter(|i| i.place != Place::Catalogue).count();
        let tabs = [
            (Tab::Browse, "Browse".to_string()),
            (Tab::Installed, format!("Installed {here}")),
            (Tab::Updates, format!("Updates {updates}")),
        ];
        let tabs = tabs.map(|(tab, label)| {
            Button::new(SharedString::from(label.clone()))
                .map(|b| if self.tab == tab { b.primary() } else { b.outline() })
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
        });
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .font_family(crate::look::heading_font(cx))
                            .text_2xl()
                            .child("Plugins"),
                    )
                    .child(
                        Button::new("install-folder")
                            .small()
                            .outline()
                            .label("Install from folder…")
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.install_folder(cx))),
                    ),
            )
            .child(muted(
                "Add panels, rules, world packs and exporters to this vault. The ones you install run in a sandbox and say what they ask to do first.",
                cx,
            ))
            .child(h_flex().gap_1p5().flex_wrap().children(tabs))
            .when_some(self.note.clone(), |d, (text, bad)| {
                let theme = cx.theme();
                let colour = if bad { theme.danger } else { theme.success };
                d.child(div().text_sm().text_color(colour).child(text))
            })
    }
}

impl Render for PluginsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Read the catalogue the first time the page is drawn, so updates show without asking.
        if !self.fetched_once {
            self.fetch(cx);
        }
        let updates = self.updates();
        let found = self.found();
        // The side is about the one clicked, or the first in the list.
        let listed = |id: &str| match self.tab {
            Tab::Updates => updates.iter().any(|e| e.id == id),
            _ => found.iter().any(|i| i.id == id),
        };
        let first = match self.tab {
            Tab::Updates => updates.first().map(|e| e.id.clone()),
            _ => found.first().map(|i| i.id.clone()),
        };
        let chosen = self.chosen.clone().filter(|id| listed(id)).or(first);
        let item = self.items.iter().find(|i| Some(&i.id) == chosen.as_ref());

        // The side goes under the list where there isn't room beside it.
        let width = f32::from(self.width);
        let beside = width >= SIDE + CARD + 2. * PAD;
        let main = if beside && item.is_some() {
            width - SIDE
        } else {
            width
        };
        let list = match self.tab {
            Tab::Updates => self.updates_tab(&updates, chosen.as_deref(), cx),
            _ => v_flex()
                .gap_4()
                .child(self.finder(cx))
                .when(found.is_empty(), |d| d.child(muted("No plugins match.", cx)))
                .child(match self.tab {
                    Tab::Browse => self.browse_tab(&found, chosen.as_deref(), main, cx),
                    _ => self.installed_tab(&found, chosen.as_deref(), cx),
                }),
        };
        let side = item.map(|i| {
            div()
                .id("plugins-side")
                .overflow_y_scroll()
                .flex_none()
                .border_color(cx.theme().border)
                .map(|d| match beside {
                    true => d.w(px(SIDE)).h_full().border_l_1(),
                    false => d.w_full().h(relative(0.45)).border_t_1(),
                })
                .child(self.side(i, cx))
        });
        let page = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                let _ = page.update(cx, |p, cx| {
                    if p.width != bounds.size.width {
                        p.width = bounds.size.width;
                        cx.notify();
                    }
                });
            },
            |_, _, _, _| {},
        );
        div()
            .relative()
            .flex()
            .when(!beside, |d| d.flex_col())
            .size_full()
            .track_focus(&self.focus_handle)
            .child(measure.absolute().size_full())
            .child(
                v_flex()
                    .id("plugins-page")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(PAD))
                    .gap_4()
                    .child(self.top(updates.len(), cx))
                    .child(list),
            )
            .children(side)
    }
}
