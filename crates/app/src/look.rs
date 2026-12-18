//! How the app looks: a named theme, fonts, text size and an optional accent colour. Kept in the
//! vault at `.lorewright/look.toml`, so every copy of the vault (and its website) looks the same.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use gpui_kit::component::theme::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::*;
use serde::{Deserialize, Serialize};

/// Lorewright's own themes (gpui-component theme JSON).
const THEMES: &str = include_str!("../../../assets/themes/lorewright.json");

/// Fonts that ship with the app (SIL Open Font License, see assets/fonts/OFL-*.txt).
const FONTS: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/Inter.ttf"),
    include_bytes!("../../../assets/fonts/Cinzel.ttf"),
];

pub const DEFAULT_THEME: &str = "Ember Forge";

/// The theme names offered in settings, in order.
pub const THEME_NAMES: &[&str] = &["Ember Forge", "Ink and Gold", "Arcane Night", "Parchment Atlas"];

/// Fonts offered in settings. Any installed font can be typed in too.
pub const FONT_CHOICES: &[&str] = &["Inter", "Cinzel", "Georgia", "Segoe UI", ".SystemUIFont"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: String,
    /// Body and interface text.
    pub font: String,
    /// Titles and headings in the app's frame.
    pub heading_font: String,
    /// Base text size, in pixels.
    pub size: f32,
    /// Overrides the theme's accent, as `#rrggbb`. Empty: the theme's own.
    pub accent: String,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            theme: DEFAULT_THEME.into(),
            font: "Inter".into(),
            heading_font: "Cinzel".into(),
            size: 14.,
            accent: String::new(),
        }
    }
}

fn file(root: &Path) -> PathBuf {
    root.join(".lorewright").join("look.toml")
}

pub fn load(root: &Path) -> Look {
    std::fs::read_to_string(file(root))
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(root: &Path, look: &Look) -> std::io::Result<()> {
    let path = file(root);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = format!(
        "# How Lorewright looks for this vault (the app and its website). Change it in Settings.\n{}",
        toml::to_string(look).unwrap_or_default()
    );
    std::fs::write(path, text)
}

/// The heading font in use, for the few places that set it.
pub struct HeadingFont(pub SharedString);

impl Global for HeadingFont {}

pub fn heading_font(cx: &App) -> SharedString {
    cx.try_global::<HeadingFont>()
        .map(|h| h.0.clone())
        .unwrap_or_else(|| "Cinzel".into())
}

/// Load the bundled fonts and themes. Call once at start.
pub fn init(cx: &mut App) {
    if let Err(e) = cx
        .text_system()
        .add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect())
    {
        log::warn!("bundled fonts not loaded: {e}");
    }
    if let Err(e) = ThemeRegistry::global_mut(cx).load_themes_from_str(THEMES) {
        log::warn!("themes not loaded: {e}");
    }
    apply(&Look::default(), cx);
}

/// `#rrggbb` as a colour.
pub fn parse_hex(s: &str) -> Option<Hsla> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok().map(|n| rgb(n).into())
}

/// Make the app look like `look`.
pub fn apply(look: &Look, cx: &mut App) {
    let config = {
        let reg = ThemeRegistry::global(cx);
        reg.themes()
            .get(look.theme.as_str())
            .or_else(|| reg.themes().get(DEFAULT_THEME))
            .cloned()
    };
    let mode = match &config {
        Some(c) => {
            Theme::global_mut(cx).apply_config(c);
            c.mode
        }
        None => ThemeMode::Dark,
    };
    Theme::change(mode, None, cx);
    let theme = Theme::global_mut(cx);
    if !look.font.trim().is_empty() {
        theme.font_family = look.font.trim().to_string().into();
    }
    if look.size >= 9. && look.size <= 24. {
        theme.font_size = px(look.size);
    }
    if let Some(c) = parse_hex(&look.accent) {
        theme.colors.primary = c;
        theme.colors.primary_hover = c.opacity(0.9);
        theme.colors.primary_active = c.opacity(0.8);
        theme.colors.ring = c;
        theme.colors.caret = c;
        theme.colors.link = c;
        theme.colors.link_hover = c.opacity(0.85);
        theme.colors.list_active_border = c;
        theme.colors.list_active = c.opacity(0.15);
        theme.colors.selection = c.opacity(0.25);
        theme.colors.sidebar_accent = c.opacity(0.15);
    }
    let heading = if look.heading_font.trim().is_empty() {
        "Cinzel".to_string()
    } else {
        look.heading_font.trim().to_string()
    };
    cx.set_global(HeadingFont(heading.into()));
    cx.refresh_windows();
}
