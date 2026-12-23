//! Roles and their titles: a character's neutral `role` (`head`, `ruler`, `priest`) and `role_of`,
//! worded for who they are and what the role is of by the vault's `.lorewright/roles.toml`
//! ("Reeve of Millford"). [`wording`] is the maths; the plugin adds the CLI's `titles`.

use lorewright_plugin::{Command, CommandCx, Info, Kind, Plugin};

pub mod wording;

pub use wording::Roles;

pub struct RolesPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static ROLES: RolesPlugin = RolesPlugin;

impl Plugin for RolesPlugin {
    fn info(&self) -> Info {
        Info::new(
            "roles",
            "Roles",
            "Characters' titles, from their role and .lorewright/roles.toml",
            Kind::Tool,
        )
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command::new("titles", "[note]: characters' titles (\"Reeve of Millford\"); without a note, every character with a role", &cmd_titles).help(concat!(
                "Arguments:\n",
                "  [note]      a character; leave it out for every character with a role\n",
                "How each role reads in its culture (\"Reeve of Millford\"), from role, role_of and the\n",
                "vault's .lorewright/roles.toml.\n",
                "Examples:\n",
                "  lorewright titles\n",
                "  lorewright titles \"Aldric Vey\" --json"
            ))]
    }
}

fn cmd_titles(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let note = match args {
        [] => None,
        [n] => Some(n.trim_matches(['[', ']'])),
        _ => return Err("usage: lorewright titles [note]".into()),
    };
    let roles = Roles::load(cx.root)?;
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for n in &cx.vault.notes {
        if let Some(want) = note
            && !n.stem.eq_ignore_ascii_case(want)
        {
            continue;
        }
        let t = roles.titles(cx.vault, n);
        if !t.is_empty() {
            out.push((n.stem.clone(), t));
        }
    }
    if let Some(want) = note
        && out.is_empty()
        && !cx.json
    {
        return Ok(
            match cx.vault.notes.iter().find(|n| n.stem.eq_ignore_ascii_case(want)) {
                Some(n) => format!(
                    "{} has no title: no `role` (or no wording for it in .lorewright/roles.toml)",
                    n.stem
                ),
                None => return Err(format!("no note called '{want}'")),
            },
        );
    }
    Ok(if cx.json {
        serde_json::to_string(&out).map_err(|e| e.to_string())?
    } else if out.is_empty() {
        "No characters with a title.".into()
    } else {
        out.iter()
            .map(|(n, t)| format!("{n}: {}", t.join("; ")))
            .collect::<Vec<_>>()
            .join("\n")
    })
}
