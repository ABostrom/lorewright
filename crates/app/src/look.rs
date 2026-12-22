//! How the app looks: a named theme, fonts, text size and an optional accent colour. Kept in the
//! vault at `.lorewright/look.toml`, so every copy of the vault (and its website) looks the same.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use gpui_kit::component::theme::{Theme, ThemeMode, ThemeRegistry};
use gpui_kit::*;
use lorewright_core::Schema;
use lorewright_core::types::Colour;
use serde::{Deserialize, Serialize};

/// Lorewright's own themes (gpui-component theme JSON).
const THEMES: &str = include_str!("../../../assets/themes/lorewright.json");

/// Fonts that ship with the app (SIL Open Font License, see assets/fonts/OFL-*.txt).
const FONTS: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/Inter.ttf"),
    include_bytes!("../../../assets/fonts/Cinzel.ttf"),
    // Those have every weight in one file, of which only the regular is used on Linux, and nothing
    // is slanted there without a font for it (scripts/linux-fonts.py).
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Inter-Medium.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Inter-SemiBold.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Inter-Bold.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Inter-Italic.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Inter-BoldItalic.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Cinzel-Medium.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Cinzel-SemiBold.ttf"),
    #[cfg(target_os = "linux")]
    include_bytes!("../../../assets/fonts/linux/Cinzel-Bold.ttf"),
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
    pub colours: BTreeMap<String, String>,
    /// Colours chosen for kinds of note, by trait, as `#rrggbb`. A trait left out keeps the one
    /// its `.types` file gives it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub trait_colours: BTreeMap<String, String>,
}

/// The colours the editor uses to mark what text is, with their defaults: problems and Markdown
/// extras. Links wear the colour of the kind of note they reach instead (see [`trait_colour`]).
/// Each role: id, label, default on dark themes, default on light ones (both read at 4.5:1 or
/// better on the themes' backgrounds; comments, meant to recede, at 3:1).
pub const ROLES: &[(&str, &str, &str, &str)] = &[
    ("missing", "Link to a missing note", "#EB6262", "#BB1818"),
    ("problem", "Wrong kind of note, bad value", "#F0B442", "#7B540A"),
    ("tag", "Tags", "#D9A441", "#785718"),
    ("callout", "Callouts", "#E2713A", "#9A4217"),
    ("comment", "Comments", "#7D7066", "#7D7066"),
];

static PALETTE: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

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

/// The colours traits wear: the vault's choices in Settings, and what the types say.
struct TraitColours {
    chosen: BTreeMap<String, Hsla>,
    /// From the types: on dark themes, on light ones.
    types: BTreeMap<String, (Hsla, Hsla)>,
}

static TRAITS: RwLock<TraitColours> = RwLock::new(TraitColours {
    chosen: BTreeMap::new(),
    types: BTreeMap::new(),
});

/// How light a colour made here may be, to read on a dark page and on a light one (4.5:1).
const ON_DARK: f32 = 0.68;
const ON_LIGHT: f32 = 0.30;

/// Take the traits' colours from the vault's types. Call whenever the schema is loaded.
pub fn follow_types(schema: Option<&Schema>) {
    let types = schema
        .into_iter()
        .flat_map(|s| s.traits.values())
        .filter_map(|t| Some((t.name.clone(), type_colour(t.colour.as_ref()?)?)))
        .collect();
    if let Ok(mut c) = TRAITS.write() {
        c.types = types;
    }
}

/// A type's colour on dark and light themes. One colour for both is darkened to read on a light
/// page. `None` if it isn't `#rrggbb`.
fn type_colour(c: &Colour) -> Option<(Hsla, Hsla)> {
    match c {
        Colour::One(hex) => {
            let c = parse_hex(hex)?;
            Some((
                c,
                Hsla {
                    l: c.l.min(ON_LIGHT),
                    ..c
                },
            ))
        }
        Colour::PerTheme { dark, light } => Some((parse_hex(dark)?, parse_hex(light)?)),
    }
}

/// The colour a trait wears everywhere: chosen in Settings, else given by its `.types` file, else
/// a steady one made from its name, so kinds of note read differently at a glance.
pub fn trait_colour(name: &str) -> Hsla {
    let light = is_light();
    let known = TRAITS.read().ok().and_then(|c| {
        c.chosen
            .get(name)
            .copied()
            .or_else(|| c.types.get(name).map(|(d, l)| if light { *l } else { *d }))
    });
    known.unwrap_or_else(|| {
        let n = name
            .bytes()
            .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let l = if light { ON_LIGHT } else { ON_DARK };
        hsla((n % 360) as f32 / 360.0, 0.55, l, 1.0)
    })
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
            trait_colours: Default::default(),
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
    if let Ok(mut c) = TRAITS.write() {
        c.chosen = look
            .trait_colours
            .iter()
            .filter_map(|(t, h)| Some((t.clone(), parse_hex(h)?)))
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

#[cfg(test)]
mod tests {
    // Named, because gpui has a `test` of its own.
    use super::{Look, ON_LIGHT, Schema, follow_types, parse_hex, trait_colour, type_colour};

    #[test]
    fn traits_wear_what_their_types_say() {
        let s = Schema::from_texts([
            "name = \"room\"\ncolour = \"#80C0FF\"\n",
            "name = \"machine\"\ncolour = { dark = \"#86CF86\", light = \"#2A692A\" }\n",
            "name = \"typo\"\ncolour = \"greenish\"\n",
        ])
        .unwrap();
        follow_types(Some(&s));
        // Tests run on the default, dark, theme.
        assert_eq!(Some(trait_colour("room")), parse_hex("#80C0FF"));
        assert_eq!(Some(trait_colour("machine")), parse_hex("#86CF86"));
        // Nothing usable said: a colour of its own, the same every time.
        assert_eq!(trait_colour("typo"), trait_colour("typo"));
        assert_ne!(trait_colour("typo"), trait_colour("other"));
        // One colour for both themes is darkened for a light page; two are used as given.
        let (_, light) = type_colour(s.traits["room"].colour.as_ref().unwrap()).unwrap();
        assert!(light.l <= ON_LIGHT);
        let (_, light) = type_colour(s.traits["machine"].colour.as_ref().unwrap()).unwrap();
        assert_eq!(Some(light), parse_hex("#2A692A"));
    }

    #[test]
    fn chosen_trait_colours_are_kept_in_the_look_file() {
        let mut l = Look::default();
        assert!(!toml::to_string(&l).unwrap().contains("trait_colours"));
        l.trait_colours.insert("room".into(), "#010203".into());
        let back: Look = toml::from_str(&toml::to_string(&l).unwrap()).unwrap();
        assert_eq!(back, l);
    }
}
