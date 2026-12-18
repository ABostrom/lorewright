//! The vault's look (`.lorewright/look.toml`, set in the app's Settings) as CSS for the website, so
//! the site wears the same theme, fonts and accent as the app.

use std::path::Path;

const THEMES: &str = include_str!("../../../assets/themes/lorewright.json");

/// The bundled fonts, served beside the site (SIL Open Font License).
pub const FONTS: &[(&str, &[u8])] = &[
    (
        "fonts/Inter.ttf",
        include_bytes!("../../../assets/fonts/Inter.ttf"),
    ),
    (
        "fonts/Cinzel.ttf",
        include_bytes!("../../../assets/fonts/Cinzel.ttf"),
    ),
];

fn field<'a>(look: &'a toml::Table, key: &str, default: &'a str) -> &'a str {
    look.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default)
}

/// A font name as a CSS family list, falling back to a sensible stack.
fn family(name: &str, serif: bool) -> String {
    let fallback = if serif {
        "Georgia, serif"
    } else {
        "system-ui, -apple-system, \"Segoe UI\", sans-serif"
    };
    match name {
        ".SystemUIFont" | "System" => fallback.to_string(),
        n => format!("\"{}\", {fallback}", n.replace('"', "")),
    }
}

/// CSS custom properties for the vault's look. Without a look file: the default theme.
pub fn css(root: &Path) -> String {
    let look: toml::Table = std::fs::read_to_string(root.join(".lorewright").join("look.toml"))
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_default();
    let set: serde_json::Value = serde_json::from_str(THEMES).unwrap_or_default();
    let themes = set["themes"].as_array().cloned().unwrap_or_default();
    let want = field(&look, "theme", "Ember Forge");
    let theme = themes
        .iter()
        .find(|t| t["name"] == want)
        .or_else(|| themes.iter().find(|t| t["name"] == "Ember Forge"))
        .cloned()
        .unwrap_or_default();
    let c = &theme["colors"];
    let col = |k: &str, d: &str| c[k].as_str().unwrap_or(d).to_string();
    let accent = look
        .get("accent")
        .and_then(|v| v.as_str())
        .filter(|s| s.len() == 7 && s.starts_with('#'))
        .map(str::to_string);
    let primary = accent
        .clone()
        .unwrap_or_else(|| col("primary.background", "#E2713A"));
    let link = accent.unwrap_or_else(|| col("link", "#F08F58"));
    let size = look
        .get("size")
        .and_then(|v| v.as_float())
        .filter(|s| (9.0..=24.0).contains(s))
        .unwrap_or(14.0);
    let mut css = format!(
        "@font-face {{ font-family: \"Inter\"; src: url(fonts/Inter.ttf) format(\"truetype\"); font-weight: 100 900; font-display: swap; }}\n\
@font-face {{ font-family: \"Cinzel\"; src: url(fonts/Cinzel.ttf) format(\"truetype\"); font-weight: 400 900; font-display: swap; }}\n\
:root {{\n  color-scheme: {mode};\n  --bg: {bg}; --panel: {panel}; --line: {line}; --fg: {fg}; --muted: {muted};\n  --accent: {primary}; --on-accent: {on}; --link: {link}; --hover: {hover}; --chrome: {chrome};\n  --font: {font}; --heading: {heading};\n  font: {px}px/1.55 var(--font);\n}}\n",
        mode = theme["mode"].as_str().unwrap_or("dark"),
        bg = col("background", "#141110"),
        panel = col("sidebar.background", "#1C1816"),
        line = col("border", "#3A302A"),
        fg = col("foreground", "#ECE2D5"),
        muted = col("muted.foreground", "#AA9A8B"),
        on = col("primary.foreground", "#140E0B"),
        hover = col("list.hover.background", "#26201C"),
        chrome = col("title_bar.background", "#0E0C0B"),
        font = family(field(&look, "font", "Inter"), false),
        heading = family(field(&look, "heading_font", "Cinzel"), true),
        px = size + 1.0,
    );
    // Highlighting colours chosen in Settings: every role as a variable, and the ones the site
    // draws (missing links, callouts) applied.
    if let Some(colours) = look.get("colours").and_then(|v| v.as_table()) {
        let hex = |k: &str| {
            colours.get(k).and_then(|v| v.as_str()).filter(|s| {
                s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
            })
        };
        let mut vars = String::new();
        for (k, _) in colours {
            if let Some(h) = hex(k) {
                vars.push_str(&format!(
                    " --c-{}: {h};",
                    k.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
                ));
            }
        }
        if let Some(h) = hex("missing") {
            vars.push_str(&format!(" --missing: {h};"));
        }
        if !vars.is_empty() {
            css.push_str(&format!(":root {{{vars} }}\n"));
        }
        if let Some(h) = hex("callout") {
            css.push_str(&format!(".callout {{ border-left-color: {h}; }}\n"));
        }
    }
    css
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_and_chosen_looks() {
        let root = std::env::temp_dir().join(format!("lw-look-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        let css = super::css(&root);
        assert!(css.contains("--accent: #E2713A"), "{css}");
        std::fs::write(
            root.join(".lorewright/look.toml"),
            "theme = \"Parchment Atlas\"\naccent = \"#123456\"\nheading_font = \"Georgia\"\n[colours]\nmissing = \"#ff0000\"\ncallout = \"#00ff00\"\n",
        )
        .unwrap();
        let css = super::css(&root);
        assert!(
            css.contains("--bg: #F8F2E4") && css.contains("--accent: #123456"),
            "{css}"
        );
        assert!(
            css.contains("color-scheme: light") && css.contains("--heading: \"Georgia\""),
            "{css}"
        );
        assert!(
            css.contains("--missing: #ff0000") && css.contains(".callout { border-left-color: #00ff00; }"),
            "{css}"
        );
    }
}
