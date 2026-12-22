//! Settings: how the app looks (theme, fonts, text size, accent) and which updates it takes.
//! The look is saved in the vault (`.lorewright/look.toml`) so the website follows it too.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::look::{self, Look};
use crate::state::{Lore, LoreEvent};

/// Accent swatches offered besides the theme's own.
const ACCENTS: &[(&str, &str)] = &[
    ("Ember", "#E2713A"),
    ("Gold", "#D9A441"),
    ("Sea glass", "#7CC9C0"),
    ("Oxblood", "#A23A2B"),
    ("Violet", "#9B7BD8"),
    ("Moss", "#7FA65A"),
];

/// Fonts offered for the editor's Markdown text; empty means the theme's own.
const EDITOR_FONTS: &[&str] = &[
    "",
    "Inter",
    "Georgia",
    "Cascadia Code",
    "Consolas",
    "JetBrains Mono",
];

/// One plugin's part of the page.
struct PluginSettings {
    info: lorewright_plugin_ui::Info,
    schema: Vec<lorewright_plugin_ui::Setting>,
    values: lorewright_plugin_ui::config::Values,
}

/// The files behind [`PluginSettings`] (the switches, and each plugin's values) and when each
/// last changed.
fn plugin_files(root: &std::path::Path) -> Vec<(std::path::PathBuf, Option<std::time::SystemTime>)> {
    let dir = root.join(".lorewright");
    let mut files: Vec<_> = std::fs::read_dir(dir.join("plugins"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    files.push(dir.join("plugins.toml"));
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let at = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            (p, at)
        })
        .collect()
}

pub struct SettingsView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    look: Look,
    font: Entity<InputState>,
    heading: Entity<InputState>,
    accent: Entity<InputState>,
    editor_font: Entity<InputState>,
    /// One hex box per highlighting colour, by role.
    colours: Vec<(&'static str, Entity<InputState>)>,
    /// One hex box per kind of note its types give a colour, by trait, made when first drawn.
    trait_inputs: std::collections::BTreeMap<String, Entity<InputState>>,
    /// One box per command for its keyboard shortcut, and what went wrong with the last change.
    keys: Vec<(&'static str, Entity<InputState>)>,
    key_note: Option<(&'static str, String)>,
    /// The switched-on plugins' settings and the vault's values, read when they change rather than
    /// each time the page draws.
    plugins: Vec<PluginSettings>,
    /// Text boxes for plugin settings, by `plugin/key`, made the first time they're drawn.
    plugin_inputs: std::collections::HashMap<String, Entity<InputState>>,
    /// What went wrong with the last plugin setting change: (plugin/key, why).
    plugin_note: Option<(String, String)>,
    _subs: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let font = cx.new(|cx| InputState::new(window, cx).placeholder("Any installed font"));
        let heading = cx.new(|cx| InputState::new(window, cx).placeholder("Any installed font"));
        let accent = cx.new(|cx| InputState::new(window, cx).placeholder("#rrggbb"));
        let editor_font = cx.new(|cx| InputState::new(window, cx).placeholder("Any installed font"));
        let colours: Vec<(&'static str, Entity<InputState>)> = look::ROLES
            .iter()
            .map(|(role, _, default, _)| {
                (
                    *role,
                    cx.new(|cx| InputState::new(window, cx).placeholder(*default)),
                )
            })
            .collect();
        let mut subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| {
                match ev {
                    LoreEvent::VaultOpened => this.reload(cx),
                    LoreEvent::PluginsChanged => {
                        this.read_plugins(cx);
                        cx.notify();
                    }
                    // The look file can change outside the app (a pull, another copy): follow it.
                    LoreEvent::Reloaded => {
                        let before = this.look.clone();
                        this.reload(cx);
                        if this.look != before {
                            look::apply(&this.look, cx);
                        }
                    }
                    _ => {}
                }
            }),
            cx.subscribe(&font, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.look.font = s.read(cx).value().to_string();
                    this.commit(cx);
                }
            }),
            cx.subscribe(&heading, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.look.heading_font = s.read(cx).value().to_string();
                    this.commit(cx);
                }
            }),
            cx.subscribe(&accent, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let v = s.read(cx).value().trim().to_string();
                    if v.is_empty() || look::parse_hex(&v).is_some() {
                        this.look.accent = v;
                        this.commit(cx);
                    }
                }
            }),
            cx.subscribe(&editor_font, |this: &mut Self, s, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.look.editor_font = s.read(cx).value().trim().to_string();
                    this.commit(cx);
                }
            }),
        ];
        for (role, input) in &colours {
            let role = *role;
            subs.push(
                cx.subscribe(input, move |this: &mut Self, s, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let v = s.read(cx).value().trim().to_string();
                        if v.is_empty() {
                            this.look.colours.remove(role);
                            this.commit(cx);
                        } else if look::parse_hex(&v).is_some() {
                            this.look.colours.insert(role.to_string(), v);
                            this.commit(cx);
                        }
                    }
                }),
            );
        }
        let keys: Vec<(&'static str, Entity<InputState>)> = crate::commands::COMMANDS
            .iter()
            .map(|c| {
                (
                    c.id,
                    cx.new(|cx| InputState::new(window, cx).placeholder("No keys")),
                )
            })
            .collect();
        for (id, input) in &keys {
            let id = *id;
            subs.push(
                cx.subscribe(input, move |this: &mut Self, s, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let typed = s.read(cx).value().to_string();
                        this.set_keys(id, &typed, cx);
                    }
                }),
            );
        }
        // Follow look.toml and the plugins' files when something else changes them (a pull, the CLI,
        // another copy of the app).
        cx.spawn(async move |this, cx| {
            // Outer None: not looked yet. Inner None: no look file.
            let mut seen: Option<Option<std::time::SystemTime>> = None;
            let mut plugins_seen = None;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let alive = this.update(cx, |v: &mut SettingsView, cx| {
                    let Some(root) = v.lore.read(cx).root() else {
                        return;
                    };
                    let now = Some(plugin_files(&root));
                    if plugins_seen != now {
                        if plugins_seen.is_some() {
                            v.read_plugins(cx);
                            cx.notify();
                        }
                        plugins_seen = now;
                    }
                    let now = std::fs::metadata(look::file(&root))
                        .and_then(|m| m.modified())
                        .ok();
                    let changed = seen.is_some_and(|s| s != now);
                    seen = Some(now);
                    if changed {
                        let on_disk = look::load(&root);
                        if on_disk != v.look {
                            v.look = on_disk;
                            look::apply(&v.look, cx);
                            cx.notify();
                        }
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut v = SettingsView {
            focus_handle: cx.focus_handle(),
            lore,
            look: Look::default(),
            font,
            heading,
            accent,
            editor_font,
            colours,
            trait_inputs: Default::default(),
            keys,
            key_note: None,
            plugins: Vec::new(),
            plugin_inputs: Default::default(),
            plugin_note: None,
            _subs: subs,
        };
        v.reload(cx);
        v
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.lore.read(cx).root() {
            self.look = look::load(&root);
        }
        self.read_plugins(cx);
        cx.notify();
    }

    /// Read which plugins are on, what they let the user tweak and what the vault has set.
    fn read_plugins(&mut self, cx: &App) {
        self.plugins.clear();
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let switches = crate::plugins::settings(&root);
        for p in crate::plugins::all().enabled(&switches) {
            let schema = p.settings();
            if schema.is_empty() {
                continue;
            }
            let info = p.info();
            let values = lorewright_plugin_ui::config::load(&root, info.id).unwrap_or_default();
            self.plugins.push(PluginSettings { info, schema, values });
        }
    }

    /// Apply the look now and save it in the vault.
    fn commit(&mut self, cx: &mut Context<Self>) {
        look::apply(&self.look, cx);
        if let Some(root) = self.lore.read(cx).root()
            && let Err(e) = look::save(&root, &self.look)
        {
            log::warn!("look not saved: {e}");
        }
        cx.notify();
    }

    /// Give command `id` the keys typed for it (`Ctrl K or Ctrl P`; empty for none). Refused, with
    /// a note, if they don't read as keys or another command has them.
    fn set_keys(&mut self, id: &'static str, typed: &str, cx: &mut Context<Self>) {
        use crate::commands;
        let Some(cmd) = commands::COMMANDS.iter().find(|c| c.id == id) else {
            return;
        };
        let user = crate::config::keys();
        let old = commands::keys_of(cmd, &user);
        let new = match commands::parse_list(typed) {
            Ok(k) => k,
            Err(e) => {
                self.key_note = Some((id, e));
                cx.notify();
                return;
            }
        };
        if commands::shown_list(&new) == commands::shown_list(&old) {
            self.key_note = None;
            cx.notify();
            return;
        }
        if let Some(other) = new.iter().find_map(|k| commands::taken_by(k, id, &user)) {
            self.key_note = Some((
                id,
                format!("Already used by “{}”: change that one first", other.label),
            ));
            cx.notify();
            return;
        }
        let default: Vec<String> = cmd.keys.iter().map(|k| k.to_string()).collect();
        let back_to_default = commands::shown_list(&new) == commands::shown_list(&default);
        crate::config::set_keys(id, (!back_to_default).then(|| new.clone()));
        commands::rebind(cmd, &old, &new, cx);
        self.key_note = None;
        cx.notify();
    }

    fn set(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Look)) {
        f(&mut self.look);
        self.commit(cx);
    }
}

impl EventEmitter<PanelEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for SettingsView {
    fn panel_name(&self) -> &'static str {
        "SettingsView"
    }
}

impl Panel for SettingsView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Settings"
    }
}

impl SettingsView {
    /// Store one plugin setting for the vault, checked against its kind.
    fn set_plugin(&mut self, plugin: &'static str, key: &'static str, value: &str, cx: &mut Context<Self>) {
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let Some(p) = self.plugins.iter().find(|p| p.info.id == plugin) else {
            return;
        };
        let id = format!("{plugin}/{key}");
        match lorewright_plugin_ui::config::set(&root, plugin, &p.schema, key, value) {
            Ok(_) => {
                if self.plugin_note.as_ref().is_some_and(|(k, _)| *k == id) {
                    self.plugin_note = None;
                }
                self.lore.update(cx, |_, cx| cx.emit(LoreEvent::PluginSettings));
            }
            Err(e) => self.plugin_note = Some((id, e)),
        }
        self.read_plugins(cx);
        cx.notify();
    }

    fn reset_plugin(&mut self, plugin: &'static str, cx: &mut Context<Self>) {
        if let Some(root) = self.lore.read(cx).root() {
            match lorewright_plugin_ui::config::reset(&root, plugin) {
                Ok(_) => self.lore.update(cx, |_, cx| cx.emit(LoreEvent::PluginSettings)),
                Err(e) => self.plugin_note = Some((format!("{plugin}/"), e)),
            }
        }
        self.read_plugins(cx);
        cx.notify();
    }

    /// One section per switched-on plugin that has settings, drawn from what it declares.
    fn plugin_sections(
        &mut self,
        heading: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        use lorewright_plugin_ui::SettingKind;
        let theme = cx.theme().clone();
        let mut out = Vec::new();
        // Taken out while the rows are built: making a text box borrows the whole page.
        let plugins = std::mem::take(&mut self.plugins);
        for PluginSettings { info, schema, values } in &plugins {
            let id = info.id;
            let mut body = v_flex().gap_3();
            for (n, s) in schema.iter().enumerate() {
                let key = s.key;
                let now = values.get(key).cloned().unwrap_or_else(|| s.default.to_string());
                let control: AnyElement = match s.kind {
                    SettingKind::Flag => h_flex()
                        .gap_2()
                        .children([("On", "true"), ("Off", "false")].into_iter().map(|(label, v)| {
                            Button::new(SharedString::from(format!("{id}-{key}-{v}")))
                                .small()
                                .map(|b| if now == v { b.primary() } else { b.outline() })
                                .label(label)
                                .on_click(cx.listener(move |this, _, _, cx| this.set_plugin(id, key, v, cx)))
                        }))
                        .into_any_element(),
                    SettingKind::Choice(list) => h_flex()
                        .gap_2()
                        .flex_wrap()
                        .children(list.iter().map(|c| {
                            let c: &'static str = c;
                            Button::new(SharedString::from(format!("{id}-{key}-{c}")))
                                .small()
                                .map(|b| if now == c { b.primary() } else { b.outline() })
                                .label(c)
                                .on_click(cx.listener(move |this, _, _, cx| this.set_plugin(id, key, c, cx)))
                        }))
                        .into_any_element(),
                    _ => {
                        let slot = format!("{id}/{key}");
                        let input = match self.plugin_inputs.get(&slot) {
                            Some(i) => i.clone(),
                            None => {
                                let default = s.default;
                                let i = cx.new(|cx| InputState::new(window, cx).placeholder(default));
                                self._subs.push(cx.subscribe(
                                    &i,
                                    move |this: &mut Self, st, ev: &InputEvent, cx| {
                                        if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                            let v = st.read(cx).value().to_string();
                                            this.set_plugin(id, key, &v, cx);
                                        }
                                    },
                                ));
                                self.plugin_inputs.insert(slot.clone(), i.clone());
                                i
                            }
                        };
                        if !input.read(cx).focus_handle(cx).is_focused(window)
                            && input.read(cx).value() != now
                        {
                            let v = now.clone();
                            input.update(cx, |st, cx| st.set_value(v, window, cx));
                        }
                        div()
                            .w(px(260.))
                            .child(Input::new(&input).small())
                            .into_any_element()
                    }
                };
                let wrong = self
                    .plugin_note
                    .as_ref()
                    .filter(|(k, _)| *k == format!("{id}/{key}"))
                    .map(|(_, e)| e.clone());
                body = body.child(
                    v_flex()
                        .id(("plugin-setting", n))
                        .gap_1()
                        .child(div().text_sm().child(s.label))
                        .child(control)
                        .when(!s.help.is_empty(), |d| {
                            d.child(div().text_xs().text_color(theme.muted_foreground).child(s.help))
                        })
                        .when_some(wrong, |d, e| {
                            d.child(div().text_xs().text_color(theme.danger).child(e))
                        }),
                );
            }
            let title = if info.experimental {
                format!("{} (experimental)", info.name)
            } else {
                info.name.to_string()
            };
            out.push(
                section(&title, heading.clone(), cx).child(body).child(
                    h_flex().child(
                        Button::new(SharedString::from(format!("{id}-reset")))
                            .small()
                            .outline()
                            .label("Reset to defaults")
                            .on_click(cx.listener(move |this, _, _, cx| this.reset_plugin(id, cx))),
                    ),
                ),
            );
        }
        self.plugins = plugins;
        out
    }
}

fn section(title: &str, heading: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex().gap_2().child(
        div()
            .font_family(heading)
            .text_sm()
            .text_color(theme.muted_foreground)
            .child(title.to_uppercase()),
    )
}

impl SettingsView {
    /// A row per kind of note whose types give it a colour (or that has one chosen here): what it
    /// wears, and a box to choose another.
    fn trait_colour_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut names: Vec<String> = self
            .lore
            .read(cx)
            .schema
            .iter()
            .flat_map(|s| s.traits.values())
            .filter(|t| t.colour.is_some())
            .map(|t| t.name.clone())
            .chain(self.look.trait_colours.keys().cloned())
            .collect();
        names.sort();
        names.dedup();
        let mut rows = v_flex().gap_1();
        for (k, name) in names.into_iter().enumerate() {
            let input = match self.trait_inputs.get(&name) {
                Some(i) => i.clone(),
                None => {
                    let i = cx.new(|cx| InputState::new(window, cx).placeholder("#rrggbb"));
                    let t = name.clone();
                    self._subs
                        .push(cx.subscribe(&i, move |this: &mut Self, s, ev: &InputEvent, cx| {
                            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                let v = s.read(cx).value().trim().to_string();
                                if v.is_empty() {
                                    this.look.trait_colours.remove(&t);
                                    this.commit(cx);
                                } else if look::parse_hex(&v).is_some() {
                                    this.look.trait_colours.insert(t.clone(), v);
                                    this.commit(cx);
                                }
                            }
                        }));
                    self.trait_inputs.insert(name.clone(), i.clone());
                    i
                }
            };
            let chosen = self.look.trait_colours.get(&name).cloned();
            let shown = chosen.clone().unwrap_or_default();
            if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value() != shown {
                input.update(cx, |s, cx| s.set_value(shown, window, cx));
            }
            let label = name.clone();
            rows = rows.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().size(px(14.)).rounded(px(3.)).bg(look::trait_colour(&name)))
                    .child(div().w(px(200.)).text_sm().child(label))
                    .child(div().w(px(110.)).child(Input::new(&input).xsmall()))
                    .when(chosen.is_some(), |d| {
                        d.child(
                            Button::new(("trait-colour-reset", k))
                                .ghost()
                                .xsmall()
                                .label("Default")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let t = name.clone();
                                    this.set(cx, |l| {
                                        l.trait_colours.remove(&t);
                                    })
                                })),
                        )
                    }),
            );
        }
        rows
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the text boxes showing what is saved, unless they are being typed in.
        for (input, value) in [
            (&self.font, self.look.font.clone()),
            (&self.heading, self.look.heading_font.clone()),
            (&self.accent, self.look.accent.clone()),
            (&self.editor_font, self.look.editor_font.clone()),
        ]
        .into_iter()
        .chain(
            self.colours
                .iter()
                .map(|(role, input)| (input, self.look.colours.get(*role).cloned().unwrap_or_default())),
        )
        .chain({
            let user = crate::config::keys();
            self.keys.iter().map(move |(id, input)| {
                let keys = crate::commands::COMMANDS
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| crate::commands::shown_list(&crate::commands::keys_of(c, &user)))
                    .unwrap_or_default();
                (input, keys)
            })
        }) {
            if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value() != value {
                input.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        }
        let theme = cx.theme().clone();
        let heading = look::heading_font(cx);
        let plugin_sections = self.plugin_sections(heading.clone(), window, cx);
        let trait_colours = self.trait_colour_rows(window, cx);
        let has_vault = self.lore.read(cx).vault.is_some();
        let look = self.look.clone();

        let themes = h_flex()
            .gap_2()
            .flex_wrap()
            .children(look::THEME_NAMES.iter().enumerate().map(|(k, name)| {
                let on = look.theme == *name;
                let n = name.to_string();
                Button::new(("theme", k))
                    .small()
                    .map(|b| if on { b.primary() } else { b.outline() })
                    .label(*name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let n = n.clone();
                        this.set(cx, |l| l.theme = n)
                    }))
            }));

        let font_row = |id: &'static str,
                        current: &str,
                        input: &Entity<InputState>,
                        heading_row: bool,
                        cx: &mut Context<Self>| {
            h_flex()
                .gap_2()
                .flex_wrap()
                .children(look::FONT_CHOICES.iter().enumerate().map(|(k, f)| {
                    let on = current == *f;
                    let f2 = f.to_string();
                    Button::new((id, k))
                        .small()
                        .map(|b| if on { b.primary() } else { b.ghost() })
                        .child(div().font_family(SharedString::from(f.to_string())).child(
                            if *f == ".SystemUIFont" {
                                "System".to_string()
                            } else {
                                f.to_string()
                            },
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let f2 = f2.clone();
                            this.set(cx, |l| {
                                if heading_row {
                                    l.heading_font = f2
                                } else {
                                    l.font = f2
                                }
                            })
                        }))
                }))
                .child(div().w(px(200.)).child(Input::new(input).small()))
        };

        let size =
            h_flex()
                .gap_2()
                .items_center()
                .child(Button::new("size-down").small().outline().label("A−").on_click(
                    cx.listener(|this, _, _, cx| this.set(cx, |l| l.size = (l.size - 1.).max(10.))),
                ))
                .child(
                    div()
                        .w(px(48.))
                        .text_center()
                        .child(format!("{:.0} px", look.size)),
                )
                .child(Button::new("size-up").small().outline().label("A+").on_click(
                    cx.listener(|this, _, _, cx| this.set(cx, |l| l.size = (l.size + 1.).min(22.))),
                ));

        let accents = h_flex()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(
                Button::new("accent-theme")
                    .small()
                    .map(|b| {
                        if look.accent.is_empty() {
                            b.primary()
                        } else {
                            b.outline()
                        }
                    })
                    .label("Theme's own")
                    .on_click(cx.listener(|this, _, _, cx| this.set(cx, |l| l.accent.clear()))),
            )
            .children(ACCENTS.iter().enumerate().map(|(k, (name, hex))| {
                let on = look.accent.eq_ignore_ascii_case(hex);
                let colour = look::parse_hex(hex).unwrap_or(theme.primary);
                let h = hex.to_string();
                Button::new(("accent", k))
                    .small()
                    .map(|b| if on { b.outline() } else { b.ghost() })
                    .tooltip(*name)
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().size(px(14.)).rounded(px(7.)).bg(colour))
                            .child(*name),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let h = h.clone();
                        this.set(cx, |l| l.accent = h)
                    }))
            }))
            .child(div().w(px(110.)).child(Input::new(&self.accent).small()));

        let editor_font = h_flex()
            .gap_2()
            .flex_wrap()
            .children(EDITOR_FONTS.iter().enumerate().map(|(k, f)| {
                let on = if f.is_empty() {
                    look.editor_font.is_empty()
                } else {
                    look.editor_font == *f
                };
                let f2 = f.to_string();
                Button::new(("editor-font", k))
                    .small()
                    .map(|b| if on { b.primary() } else { b.ghost() })
                    .when(!f.is_empty(), |b| {
                        b.child(
                            div()
                                .font_family(SharedString::from(f.to_string()))
                                .child(f.to_string()),
                        )
                    })
                    .when(f.is_empty(), |b| b.label("Theme's own"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let f2 = f2.clone();
                        this.set(cx, |l| l.editor_font = f2)
                    }))
            }))
            .child(div().w(px(200.)).child(Input::new(&self.editor_font).small()));

        let colours = v_flex()
            .gap_1()
            .children(self.colours.iter().enumerate().map(|(k, (role, input))| {
                let (_, label, ..) = look::ROLES
                    .iter()
                    .find(|(r, ..)| r == role)
                    .copied()
                    .unwrap_or(("", "", "", ""));
                let chosen = look.colours.contains_key(*role);
                let role_s = role.to_string();
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().size(px(14.)).rounded(px(3.)).bg(look::colour(role)))
                    .child(div().w(px(200.)).text_sm().child(label))
                    .child(div().w(px(110.)).child(Input::new(input).xsmall()))
                    .when(chosen, |d| {
                        d.child(
                            Button::new(("colour-reset", k))
                                .ghost()
                                .xsmall()
                                .label("Default")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let r = role_s.clone();
                                    this.set(cx, |l| {
                                        l.colours.remove(&r);
                                    })
                                })),
                        )
                    })
            }));

        // Keyboard shortcuts: one row per command. Saved for this computer, not the vault.
        let shortcuts = {
            let user = crate::config::keys();
            v_flex()
                .gap_1()
                .children(self.keys.iter().enumerate().map(|(k, (id, input))| {
                    let id = *id;
                    let cmd = crate::commands::COMMANDS.iter().find(|c| c.id == id);
                    let label = cmd.map(|c| c.label).unwrap_or(id);
                    let changed = user.contains_key(id);
                    let note = self
                        .key_note
                        .as_ref()
                        .filter(|(n, _)| *n == id)
                        .map(|(_, m)| m.clone());
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(240.)).text_sm().child(label))
                        .child(div().w(px(200.)).child(Input::new(input).xsmall()))
                        .when(changed, |d| {
                            d.child(
                                Button::new(("keys-reset", k))
                                    .ghost()
                                    .xsmall()
                                    .label("Default")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let default = crate::commands::COMMANDS
                                            .iter()
                                            .find(|c| c.id == id)
                                            .map(|c| {
                                                c.keys
                                                    .iter()
                                                    .map(|k| crate::commands::shown(k))
                                                    .collect::<Vec<_>>()
                                                    .join(" or ")
                                            })
                                            .unwrap_or_default();
                                        this.set_keys(id, &default, cx);
                                    })),
                            )
                        })
                        .when_some(note, |d, m| {
                            d.child(div().text_xs().text_color(theme.danger).child(m))
                        })
                }))
        };

        // For this computer, like the shortcuts; the words added are the vault's.
        let spelling = {
            let now = crate::spelling::choice();
            let trouble = cx.global::<crate::spelling::Spelling>().trouble.clone();
            let words = self.lore.read(cx).root().map(|r| crate::spelling::file(&r));
            v_flex()
                .gap_2()
                .child(
                    h_flex().gap_2().flex_wrap().children(
                        crate::spelling::choices()
                            .into_iter()
                            .enumerate()
                            .map(|(k, (id, label))| {
                                Button::new(("spelling", k))
                                    .small()
                                    .map(|b| if id == now { b.primary() } else { b.outline() })
                                    .label(label)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        crate::spelling::choose(&id, cx);
                                        cx.notify();
                                    }))
                            }),
                    ),
                )
                .when_some(trouble, |d, e| {
                    d.child(div().text_xs().text_color(theme.danger).child(e))
                })
                .when_some(words.filter(|p| p.is_file()), |d, path| {
                    d.child(
                        h_flex().child(
                            Button::new("spelling-words")
                                .small()
                                .outline()
                                .label("Edit the words you added")
                                .on_click(move |_, _, cx| cx.open_with_system(&path)),
                        ),
                    )
                })
        };

        // The switches, the catalogue and installing live on the Plugins page.
        let plugin_rows = h_flex().gap_3().items_center().child(
            Button::new("open-plugins")
                .small()
                .outline()
                .label("Open the Plugins page")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(crate::OpenPlugins), cx)),
        );

        let channel = if crate::update::from_store() {
            h_flex().child("The Microsoft Store keeps this copy up to date.")
        } else {
            let ch = crate::config::channel();
            h_flex().gap_2().children(
                [crate::config::Channel::Latest, crate::config::Channel::Stable]
                    .into_iter()
                    .map(|c| {
                        Button::new(c.name())
                            .small()
                            .map(|b| if c == ch { b.primary() } else { b.outline() })
                            .label(match c {
                                crate::config::Channel::Latest => "Every new build",
                                crate::config::Channel::Stable => "Tagged releases only",
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                crate::config::set_channel(c);
                                cx.notify();
                            }))
                    }),
            )
        };

        v_flex()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus_handle)
            .p_4()
            .gap_5()
            .child(
                div()
                    .font_family(heading.clone())
                    .text_2xl()
                    .text_color(theme.foreground)
                    .child("Settings"),
            )
            .when(!has_vault, |d| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Open a vault first: the look is saved with the vault."),
                )
            })
            .child(section("Theme", heading.clone(), cx).child(themes))
            .child(section("Text font", heading.clone(), cx).child(font_row(
                "font",
                &look.font,
                &self.font.clone(),
                false,
                cx,
            )))
            .child(section("Heading font", heading.clone(), cx).child(font_row(
                "heading-font",
                &look.heading_font,
                &self.heading.clone(),
                true,
                cx,
            )))
            .child(section("Text size", heading.clone(), cx).child(size))
            .child(section("Accent colour", heading.clone(), cx).child(accents))
            .child(section("Editor font", heading.clone(), cx).child(editor_font).child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("The Markdown text in Markdown and Split modes."),
            ))
            .child(section("Highlighting colours", heading.clone(), cx).child(colours).child(trait_colours).child(
                div().text_xs().text_color(theme.muted_foreground).child(
                    "Links take the colour of the kind of note they reach, which its .types file sets. Type #rrggbb and press Enter; empty means the default.",
                ),
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Saved in this vault's .lorewright/look.toml, so the website looks the same."),
            )
            .child(section("Spelling", heading.clone(), cx).child(spelling).child(
                div().text_xs().text_color(theme.muted_foreground).child(
                    "Marks misspelled words in Markdown and Split, but never your notes' names. Right-click one to correct it, or to add it to this vault's words. The dictionary is chosen for this computer.",
                ),
            ))
            .child(section("Plugins", heading.clone(), cx).child(plugin_rows).child(
                div().text_xs().text_color(theme.muted_foreground).child(
                    "Switch plugins on or off for this vault, and browse, install and update more.",
                ),
            ))
            .children(plugin_sections)
            .child(section("Keyboard shortcuts", heading.clone(), cx).child(shortcuts).child(
                div().text_xs().text_color(theme.muted_foreground).child(
                    if cfg!(target_os = "macos") {
                        "Type keys like Cmd Shift K and press Enter. Several: Cmd K or Cmd P. Empty: none. Saved for this computer, in the app's config."
                    } else {
                        "Type keys like Ctrl Shift K and press Enter. Several: Ctrl K or Ctrl P. Empty: none. Saved for this computer, in the app's config."
                    },
                ),
            ))
            .child(section("Updates", heading, cx).child(channel))
    }
}
