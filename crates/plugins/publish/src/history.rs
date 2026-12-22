//! What Note history does with a version once it has it: compare it with another, and put it back.
//! The versions themselves come from `lorewright.history`. Putting one back is an ordinary change, so
//! it is previewed, checked and undone like any other.

use lorewright_core::note::{Note, split_frontmatter};
use lorewright_core::ops::Ops;
use lorewright_sync_api::{At, Deleted, note_of};

/// One field that differs between two versions.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FieldChange {
    pub field: String,
    /// `None` where the field wasn't there.
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What differs between two versions of a note: its fields one by one, and its text as a diff.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Comparison {
    pub fields: Vec<FieldChange>,
    /// A unified diff of the body (no frontmatter); empty when the body is the same.
    pub body: String,
}

impl Comparison {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.body.is_empty()
    }
}

fn meta_lines(text: &str) -> Vec<(String, String)> {
    Note::parse(String::new(), text).meta
}

/// Compare two texts of one note: fields in the order the newer has them (then any it dropped),
/// and the body as a unified diff.
pub fn compare(before: &str, after: &str) -> Comparison {
    let (a, b) = (meta_lines(before), meta_lines(after));
    let mut fields = Vec::new();
    for (k, v) in &b {
        let old = a.iter().find(|(x, _)| x == k).map(|(_, v)| v.trim().to_string());
        let new = Some(v.trim().to_string());
        if old != new {
            fields.push(FieldChange {
                field: k.clone(),
                before: old,
                after: new,
            });
        }
    }
    for (k, v) in &a {
        if !b.iter().any(|(x, _)| x == k) {
            fields.push(FieldChange {
                field: k.clone(),
                before: Some(v.trim().to_string()),
                after: None,
            });
        }
    }
    let body = |t: &str| split_frontmatter(t).1.to_string();
    let (x, y) = (body(before), body(after));
    let body = if x == y {
        String::new()
    } else {
        similar::TextDiff::from_lines(&x, &y)
            .unified_diff()
            .context_radius(2)
            .to_string()
    };
    Comparison { fields, body }
}

/// Where a deleted note's last text is: in the commit before the one that removed it.
pub fn before_it_went(note: &Deleted) -> At {
    At {
        commit: format!("{}^", note.sha),
        file: note.path.clone(),
    }
}

/// Put an old text back as a change on `ops`: over the note at `path` (from the vault's root) if it
/// is there, or as the file again if it was deleted. Returns a line saying what was done.
pub fn restore(ops: &mut Ops, path: &str, text: &str, what: &str) -> Result<String, String> {
    let rel = note_of(ops.vault(), path).ok_or_else(|| format!("{path} is outside the notes folder"))?;
    let name = rel
        .rsplit('/')
        .next()
        .unwrap_or(&rel)
        .trim_end_matches(".md")
        .to_string();
    let now = ops.tx_mut().read(&rel);
    if now.as_deref().map(|t| t.replace("\r\n", "\n")) == Some(text.to_string()) {
        return Ok(format!("{name} is already as it was {what}"));
    }
    let back = now.is_none();
    ops.tx_mut().write(&rel, text.to_string());
    Ok(if back {
        format!("{name}: brought back as it was {what}")
    } else {
        format!("{name}: put back as it was {what}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "---\nsize: village\nruler: Edda\n---\nA ford.\n";
    const NEW: &str = "---\nsize: town\nriver: \"[[Kell]]\"\n---\nA ford.\nA mill.\n";

    #[test]
    fn compares_fields_one_by_one_and_the_text_as_a_diff() {
        let c = compare(OLD, NEW);
        let change = |field: &str, before: Option<&str>, after: Option<&str>| FieldChange {
            field: field.into(),
            before: before.map(Into::into),
            after: after.map(Into::into),
        };
        assert_eq!(
            c.fields,
            [
                change("size", Some("village"), Some("town")),
                change("river", None, Some("\"[[Kell]]\"")),
                change("ruler", Some("Edda"), None),
            ]
        );
        assert!(c.body.contains("+A mill."), "{}", c.body);
        assert!(compare(NEW, NEW).is_empty());
    }

    #[test]
    fn puts_a_version_back_or_the_note_itself() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs/Places");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("Millford.md"), NEW).unwrap();
        let vault = lorewright_core::Vault::open(dir.path()).unwrap();
        let go = |file: &str, text: &str| {
            let mut ops = Ops::new(&vault, None, "restore");
            let line = restore(&mut ops, file, text, "in version 2");
            (line, ops.plan().edits)
        };
        let (line, edits) = go("docs/Places/Millford.md", OLD);
        assert!(line.unwrap().contains("put back"));
        assert_eq!(edits[0].after.as_deref(), Some(OLD));
        let (line, edits) = go("docs/Places/Gone.md", "gone");
        assert!(line.unwrap().contains("brought back"));
        assert_eq!((edits[0].rel.as_str(), edits.len()), ("Places/Gone.md", 1));
        let (line, edits) = go("docs/Places/Millford.md", NEW);
        assert!(line.unwrap().contains("already") && edits.is_empty());
        assert!(go("secrets.md", "x").0.is_err());
    }
}
