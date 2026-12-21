//! Files and paths, the way they work both on the computer and in a plugin's sandbox. [`files`] is
//! the files under a folder, with nothing but the standard library: the `walkdir` crate finds nothing
//! in a plugin's sandbox (it has no WASI preview 2 support, and says so with errors that are easily
//! dropped).

use std::path::{Path, PathBuf};

/// Every file under `dir`, sorted, leaving out what `keep` refuses (it gets each file's or folder's
/// path, and whether it is a folder; a refused folder isn't looked into). Links aren't followed. A
/// folder that isn't there has no files.
pub fn files(dir: &Path, keep: impl Fn(&Path, bool) -> bool) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        let entries = match std::fs::read_dir(&at) {
            Err(e) if at == dir && e.kind() == std::io::ErrorKind::NotFound => break,
            entries => entries?,
        };
        for e in entries {
            let e = e?;
            let (path, kind) = (e.path(), e.file_type()?);
            if !keep(&path, kind.is_dir()) {
                continue;
            }
            if kind.is_dir() {
                todo.push(path);
            } else if kind.is_file() {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// `to` as seen from the folder `from`, with its `..`s worked out: `maps` and `../images/a.jpg` give
/// `images/a.jpg`. Plain `join` leaves the `..` in, and in a sandbox a path may not climb out of one
/// folder the plugin sees into another.
pub fn beside(from: &Path, to: &str) -> PathBuf {
    use std::path::Component::*;
    let mut out = from.to_path_buf();
    for part in Path::new(to).components() {
        match part {
            CurDir => {}
            ParentDir if matches!(out.components().next_back(), Some(Normal(_))) => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_path_beside_another_has_no_way_back_in_it() {
        let at = |from: &str, to: &str| super::beside(from.as_ref(), to);
        assert_eq!(
            at("v/maps", "../images/a.jpg"),
            std::path::Path::new("v/images/a.jpg")
        );
        assert_eq!(at("v/maps", "./a.jpg"), std::path::Path::new("v/maps/a.jpg"));
        assert_eq!(at("", "../a.jpg"), std::path::Path::new("../a.jpg"));
    }

    #[test]
    fn finds_files_at_any_depth_but_not_in_refused_folders() {
        let dir = tempfile::tempdir().unwrap();
        for f in ["b.md", "a/c.md", "a/deep/d.md", ".git/config"] {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "").unwrap();
        }
        let got = super::files(dir.path(), |p, folder| !(folder && p.ends_with(".git"))).unwrap();
        let want = ["a/c.md", "a/deep/d.md", "b.md"].map(|f| dir.path().join(f));
        assert_eq!(got, want);
        assert!(
            super::files(&dir.path().join("none"), |_, _| true)
                .unwrap()
                .is_empty()
        );
    }
}
