//! Clashes that were settled, and choosing again: an ordinary change to the note, that is checked,
//! undone and published like any other. The clashes themselves, and settling them the first time, are
//! Lorewright's git engine's (`lorewright.sync`).

use lorewright_core::Vault;
use lorewright_core::merge::{self, Pick};
use lorewright_core::ops::Ops;
use lorewright_sync_api::{Clash, Clashes, Settled, note_of};

/// A pick in a word, for a person to read or type.
pub fn word(pick: Pick) -> &'static str {
    match pick {
        Pick::Mine => "mine",
        Pick::Theirs => "theirs",
        Pick::Both => "both",
    }
}

pub fn pick(word: &str) -> Option<Pick> {
    [Pick::Mine, Pick::Theirs, Pick::Both]
        .into_iter()
        .find(|p| self::word(*p) == word)
}

/// The note of a file that clashes, by its path under the notes folder. None for a map or a picture.
pub fn note(vault: &Vault, clash: &Clash) -> Option<String> {
    note_of(vault, &clash.file).filter(|n| n.ends_with(".md"))
}

/// Say of each settled clash what is in its note now, which is another thing once somebody has chosen
/// again or pressed Undo. Those one can't choose again go: the note was moved, or there is no text.
pub fn as_now(vault: &Vault, found: &mut Clashes) {
    found.settled.retain_mut(|s| {
        let Some(rel) = note(vault, &s.clash) else {
            return false;
        };
        let now = vault.read_file(&rel);
        if !s.clash.pieces.is_empty() {
            let Some(now) = now else { return false };
            s.picks = merge::picks_in(&s.clash.pieces, &s.picks, &now);
            return true;
        }
        let here = |p: Pick| s.clash.text(&[p]).is_some() == now.is_some();
        if here(Pick::Mine) == here(Pick::Theirs) {
            return false;
        }
        s.picks = vec![if here(Pick::Mine) {
            Pick::Mine
        } else {
            Pick::Theirs
        }];
        true
    });
}

/// Change a note to what other picks make of it. What was written in it since stays.
pub fn again(ops: &mut Ops, settled: &Settled, picks: &[Pick]) -> Result<(), String> {
    let clash = &settled.clash;
    let rel = note(ops.vault(), clash).ok_or("Only a note can be chosen again.")?;
    if !clash.takes(picks) {
        return Err(format!(
            "{} needs {} choice(s) that it can take.",
            clash.file,
            clash.choices()
        ));
    }
    let now = ops.vault().read_file(&rel);
    let text = match (now, clash.text(picks)) {
        (None, None) => return Ok(()),
        (Some(_), None) => {
            ops.tx_mut().delete(&rel);
            return Ok(());
        }
        (None, Some(new)) if clash.pieces.is_empty() => new,
        (None, Some(_)) => return Err(format!("{} isn't there any more.", clash.file)),
        (Some(now), Some(new)) => {
            let was = merge::picks_in(&clash.pieces, &settled.picks, &now);
            let was = clash.text(&was).unwrap_or_default();
            let [was, now, new] = [was, now, new].map(|t| t.replace("\r\n", "\n"));
            merge::merged(&was, &now, &new).ok_or_else(|| {
                format!(
                    "{} was changed in the same place since. Change it by hand: both versions are here to copy from.",
                    clash.file
                )
            })?
        }
    };
    ops.tx_mut().write(&rel, text);
    Ok(())
}

#[cfg(test)]
mod tests {
    use lorewright_core::merge::pieces;

    use super::*;

    const NOTE: &str = "Kell.\n\n## Trade\nWool.\n\n## Hills\nHigh.\n";

    fn vault(text: Option<&str>) -> (tempfile::TempDir, Vault) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("docs")).unwrap();
        std::fs::write(tmp.path().join("docs/Ash.md"), "A hill.\n").unwrap();
        if let Some(text) = text {
            std::fs::write(tmp.path().join("docs/Kell.md"), text).unwrap();
        }
        let vault = Vault::open(tmp.path()).unwrap();
        (tmp, vault)
    }

    fn settled(pieces: Vec<merge::Piece>, picks: &[Pick]) -> Settled {
        Settled {
            clash: Clash {
                file: "docs/Kell.md".into(),
                pieces,
                ..Clash::default()
            },
            picks: picks.to_vec(),
            ..Settled::default()
        }
    }

    fn choose(vault: &Vault, s: &Settled, picks: &[Pick]) -> Result<Option<String>, String> {
        let mut ops = Ops::new(vault, None, "again");
        again(&mut ops, s, picks)?;
        Ok(ops.plan().edits.into_iter().next().and_then(|e| e.after))
    }

    #[test]
    fn chooses_again_and_keeps_what_was_written_since() {
        let all = pieces(NOTE, &NOTE.replace("Wool", "Salt"), &NOTE.replace("Wool", "Fish"));
        let s = settled(all, &[Pick::Mine]);
        let since = NOTE.replace("Wool", "Salt").replace("High", "Very high");
        let (_tmp, v) = vault(Some(&since));
        let new = choose(&v, &s, &[Pick::Theirs]).unwrap().unwrap();
        assert_eq!(new, since.replace("Salt", "Fish"));
        // From what is in the note, not from what was once chosen.
        let (_tmp, v) = vault(Some(&new));
        let mut found = Clashes {
            settled: vec![s.clone()],
            ..Clashes::default()
        };
        as_now(&v, &mut found);
        assert_eq!(found.settled[0].picks, [Pick::Theirs]);
        assert_eq!(choose(&v, &s, &[Pick::Mine]).unwrap(), Some(since));
        // Written over since: nothing is guessed.
        let (_tmp, v) = vault(Some(&NOTE.replace("Wool.", "Salt and tar.")));
        assert!(
            choose(&v, &s, &[Pick::Theirs])
                .unwrap_err()
                .contains("in the same place")
        );
        let (_tmp, v) = vault(None);
        assert!(
            choose(&v, &s, &[Pick::Theirs])
                .unwrap_err()
                .contains("isn't there")
        );
    }

    #[test]
    fn a_deleted_note_comes_back_and_goes_again() {
        let mut s = settled(Vec::new(), &[Pick::Theirs]);
        s.clash.mine.text = Some("Kell.\n".into());
        let (_tmp, v) = vault(None);
        assert_eq!(choose(&v, &s, &[Pick::Mine]).unwrap().as_deref(), Some("Kell.\n"));
        let (_tmp, v) = vault(Some("Kell.\n"));
        let mut found = Clashes {
            settled: vec![s.clone()],
            ..Clashes::default()
        };
        as_now(&v, &mut found);
        assert_eq!(found.settled[0].picks, [Pick::Mine]);
        let mut ops = Ops::new(&v, None, "again");
        again(&mut ops, &s, &[Pick::Theirs]).unwrap();
        assert_eq!(ops.plan().edits[0].after, None);
    }
}
