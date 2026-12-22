//! GM notes: a section or callout titled "Behind the screen" is the GM's. The site, handouts and
//! exports leave it out for the players, through the core's visibility hook. Switch the plugin off
//! in `.lorewright/plugins.toml` (`gm-notes = false`) to print them.

use lorewright_core::visibility::{Hidden, Trust, blocks};
use lorewright_plugin::{Info, Kind, Plugin};

pub struct GmNotes;

/// The plugin, for the app's and the CLI's lists.
pub static GM_NOTES: GmNotes = GmNotes;

/// A section or callout with this title is the GM's.
pub fn is_gm_title(t: &str) -> bool {
    t.trim()
        .trim_end_matches(':')
        .eq_ignore_ascii_case("behind the screen")
}

impl Plugin for GmNotes {
    fn info(&self) -> Info {
        Info::new(
            "gm-notes",
            "GM notes",
            "\"Behind the screen\" sections and callouts stay off the site, handouts and player exports",
            Kind::Rules,
        )
    }

    fn hides(&self) -> Option<lorewright_plugin::Hides> {
        Some(&hidden)
    }
}

fn hidden(body: &str) -> Vec<Hidden> {
    blocks(body)
        .into_iter()
        .filter(|b| is_gm_title(b.title()))
        .map(|b| Hidden::new(b.lines, Trust::Shared))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_sections_and_callouts_titled_behind_the_screen() {
        let md = "Open.\n> [!warning] Behind the screen\n> Secret.\n\n## Behind the Screen\n- hidden\n### still hidden\n\n## After\nShown.";
        let h = hidden(md);
        let cut = lorewright_core::visibility::cut_with(md, Trust::Public, &h);
        assert_eq!(cut, "Open.\n\n## After\nShown.");
    }

    #[test]
    fn a_comment_in_code_does_not_end_the_section() {
        let md = "Open.\n## Behind the screen\n```\n# roll\n```\nSecret.\n## After\nShown.";
        let cut = lorewright_core::visibility::cut_with(md, Trust::Public, &hidden(md));
        assert_eq!(cut, "Open.\n## After\nShown.");
    }
}
