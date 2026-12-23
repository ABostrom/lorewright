//! Updated dates: an experimental plugin, off by default, and the first to use a hook point.
//!
//! At `note.saving` it sets a note's `updated:` to today, wherever it is saved from (the editor,
//! the CLI, an action). Only notes that already have an `updated:` line are touched, so a vault
//! that doesn't keep the date never gets one.

use lorewright_core::hook::{self, Handler, Hook, HookCx};
use lorewright_plugin::{Info, Kind, Plugin, Setting, SettingKind};

pub struct Stamp;

pub static STAMP: Stamp = Stamp;

impl Plugin for Stamp {
    fn info(&self) -> Info {
        Info::new(
            "stamp",
            "Updated dates",
            "keeps each note's `updated:` date current as it is saved",
            Kind::Tool,
        )
        .experimental()
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("field", "Date field", SettingKind::Text, "updated")
                .help("the frontmatter field to keep current (only on notes that already have it)"),
        ]
    }

    fn hooks(&self) -> Vec<Hook> {
        vec![Hook::new(hook::NOTE_SAVING, Handler::Pipeline(&stamp))]
    }
}

fn stamp(cx: &HookCx, text: &mut String) -> Result<(), String> {
    if !cx.files.iter().all(|f| f.ends_with(".md")) {
        return Ok(());
    }
    let field = lorewright_plugin::config::of("stamp")
        .text("field")
        .unwrap_or_else(|| "updated".into());
    if let Some(t) = with_date(text, &field, &lorewright_core::ops::today()) {
        *text = t;
    }
    Ok(())
}

/// `text` with its frontmatter's `field:` set to `today`; None when it has no such line, it already
/// says today, or what it says is no plain day (a day with a time, say).
pub fn with_date(text: &str, field: &str, today: &str) -> Option<String> {
    let key = format!("{field}:");
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let rest = text.strip_prefix(&format!("---{nl}"))?;
    let end = rest.find(&format!("{nl}---"))?;
    let fm = &rest[..end];
    let mut out = String::with_capacity(text.len());
    out.push_str("---");
    out.push_str(nl);
    let mut changed = false;
    for (i, line) in fm.split(nl).enumerate() {
        if i > 0 {
            out.push_str(nl);
        }
        match line.strip_prefix(key.as_str()) {
            Some(v) if !changed => {
                let v = v.trim().trim_matches(['\'', '"']);
                if v == today || !lorewright_core::fm::takes_day(v) {
                    return None;
                }
                out.push_str(&format!("{key} {today}"));
                changed = true;
            }
            _ => out.push_str(line),
        }
    }
    if !changed {
        return None;
    }
    out.push_str(&rest[end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_only_an_existing_date() {
        let t = "---\nstatus: draft\nupdated: 2026-01-01\n---\nBody\nupdated: no\n";
        assert_eq!(
            with_date(t, "updated", "2026-12-21").unwrap(),
            "---\nstatus: draft\nupdated: 2026-12-21\n---\nBody\nupdated: no\n"
        );
        assert_eq!(
            with_date("---\nstatus: draft\n---\nBody\n", "updated", "2026-12-21"),
            None
        );
        let timed = "---\nupdated: 2024-10-23T17:47\n---\n";
        assert_eq!(
            with_date(timed, "updated", "2026-12-21"),
            None,
            "kept by something else"
        );
        assert_eq!(with_date("No frontmatter\n", "updated", "2026-12-21"), None);
        assert_eq!(
            with_date("---\nupdated: '2026-12-21'\n---\n", "updated", "2026-12-21"),
            None
        );
        let crlf = "---\r\nupdated: ''\r\n---\r\nx\r\n";
        assert_eq!(
            with_date(crlf, "updated", "2026-12-21").unwrap(),
            "---\r\nupdated: 2026-12-21\r\n---\r\nx\r\n"
        );
    }

    #[test]
    fn a_save_gets_todays_date_when_switched_on() {
        use lorewright_core::{Gate, Vault};
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("docs")).unwrap();
        std::fs::write(d.path().join("docs/A.md"), "---\nupdated: 2020-01-01\n---\nOld\n").unwrap();
        let v = Vault::open(d.path()).unwrap();
        let plugins = lorewright_plugin::Plugins::new(vec![&STAMP]);
        let mut s = lorewright_plugin::Settings::default();
        s.set(&STAMP.info(), true);
        let _pinned = lorewright_core::snapshot::pin(plugins.installed(&s, None).into_snapshot().settled());
        let mut tx = lorewright_core::Tx::new(&v, "edit");
        tx.write("A.md", "---\nupdated: 2020-01-01\n---\nNew\n");
        tx.plan(None).commit(Gate::Warn, None).unwrap();
        let now = std::fs::read_to_string(d.path().join("docs/A.md")).unwrap();
        assert_eq!(
            now,
            format!("---\nupdated: {}\n---\nNew\n", lorewright_core::ops::today())
        );
    }
}
