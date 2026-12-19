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
    /// The editor's Markdown text (Markdown and Split modes). Empty: the theme's own.
    pub editor_font: String,
    /// Highlighting colours by role (see [`ROLES`]), as `#rrggbb`. A role left out keeps its default.
    pub colours: std::collections::BTreeMap<String, String>,
}

/// The colours the editor (and graph, timeline and website) use to mark what text is, with their
/// defaults: links by the kind of note they reach, then problems and Markdown extras.
/// Each role: id, label, default on dark themes, default on light ones (both read at 4.5:1 or
/// better on the themes' backgrounds; comments, meant to recede, at 3:1).
pub const ROLES: &[(&str, &str, &str, &str)] = &[
    ("places", "Places", "#86CF86", "#2A692A"),
    ("people", "People", "#7FB2E5", "#2160A0"),
    ("groups", "Factions and houses", "#C495E0", "#8635B6"),
    ("nature", "Rivers, ranges, wilds", "#7CCFB4", "#266853"),
    ("history", "Events and eras", "#E0A070", "#8E4E1F"),
    ("missing", "Link to a missing note", "#EB6262", "#BB1818"),
    ("problem", "Wrong kind of note, bad value", "#F0B442", "#7B540A"),
    ("tag", "Tags", "#D9A441", "#785718"),
    ("callout", "Callouts", "#E2713A", "#9A4217"),
    ("comment", "Comments", "#7D7066", "#7D7066"),
];

/// Which colour role a trait's links wear, if it has one of the named roles.
pub fn role_of_trait(t: &str) -> Option<&'static str> {
    Some(match t {
        "settlement" | "region" | "continent" | "landmark" | "realm" => "places",
        "character" | "deity" => "people",
        "faction" | "house" | "organisation" | "culture" => "groups",
        "range" | "waterway" | "feature" => "nature",
        "event" | "era" | "chronicle" => "history",
        _ => return None,
    })
}

static PALETTE: std::sync::RwLock<std::collections::BTreeMap<String, String>> =
    std::sync::RwLock::new(std::collections::BTreeMap::new());

/// Whether the theme in use is a light one, for the role colours' defaults.
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the theme in use is light (dark text on a pale page).
pub fn is_light() -> bool {
    LIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The colour in use for a role: the vault's choice, else the default.
pub fn colour(role: &str) -> Hsla {
    let chosen = PALETTE
        .read()
        .ok()
        .and_then(|p| p.get(role).and_then(|h| parse_hex(h)));
    chosen
        .or_else(|| {
            let light = is_light();
            ROLES
                .iter()
                .find(|(r, ..)| *r == role)
                .and_then(|(_, _, dark, lightc)| parse_hex(if light { lightc } else { dark }))
        })
        .unwrap_or_else(|| hsla(0., 0., 0.7, 1.))
}

impl Default for Look {
    fn default() -> Self {
        Look {
            theme: DEFAULT_THEME.into(),
            font: "Inter".into(),
            heading_font: "Cinzel".into(),
            size: 14.,
            accent: String::new(),
            editor_font: String::new(),
            colours: Default::default(),
        }
    }
}

pub fn file(root: &Path) -> PathBuf {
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
            LIGHT.store(!c.mode.is_dark(), std::sync::atomic::Ordering::Relaxed);
            c.mode
        }
        None => ThemeMode::Dark,
    };
    Theme::change(mode, None, cx);
    let theme = Theme::global_mut(cx);
    // Toasts at the bottom right, above the status bar: at the top right they covered the note's
    // Preview/Split/Markdown switch and the Details tab.
    theme.notification.placement = Anchor::BottomRight;
    theme.notification.margins.bottom = px(40.);
    if !look.font.trim().is_empty() {
        theme.font_family = look.font.trim().to_string().into();
    }
    if look.size >= 9. && look.size <= 24. {
        theme.font_size = px(look.size);
    }
    if !look.editor_font.trim().is_empty() {
        theme.mono_font_family = look.editor_font.trim().to_string().into();
    }
    if let Ok(mut p) = PALETTE.write() {
        *p = look
            .colours
            .iter()
            .filter(|(_, h)| parse_hex(h).is_some())
            .map(|(r, h)| (r.clone(), h.clone()))
            .collect();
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
