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

pub struct SettingsView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    look: Look,
    font: Entity<InputState>,
    heading: Entity<InputState>,
    accent: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let font = cx.new(|cx| InputState::new(window, cx).placeholder("Any installed font"));
        let heading = cx.new(|cx| InputState::new(window, cx).placeholder("Any installed font"));
        let accent = cx.new(|cx| InputState::new(window, cx).placeholder("#rrggbb"));
        let subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| {
                if matches!(ev, LoreEvent::VaultOpened) {
                    this.reload(cx);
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
        ];
        let mut v = SettingsView {
            focus_handle: cx.focus_handle(),
            lore,
            look: Look::default(),
            font,
            heading,
            accent,
            _subs: subs,
        };
        v.reload(cx);
        v
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.lore.read(cx).root() {
            self.look = look::load(&root);
        }
        cx.notify();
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

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the text boxes showing what is saved, unless they are being typed in.
        for (input, value) in [
            (&self.font, self.look.font.clone()),
            (&self.heading, self.look.heading_font.clone()),
            (&self.accent, self.look.accent.clone()),
        ] {
            if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value() != value {
                input.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        }
        let theme = cx.theme().clone();
        let heading = look::heading_font(cx);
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

        let channel = {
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
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Saved in this vault's .lorewright/look.toml, so the website looks the same."),
            )
            .child(section("Updates", heading, cx).child(channel))
    }
}
