//! What importers share: [`Source`], the files of an export whether it is a folder, a zip or bytes in
//! memory, and [`html`], a page's HTML as Markdown. Nothing here knows any one tool's export.

use std::cell::RefCell;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

pub mod html;

/// The largest file read out of a source: more is a mistake, or a zip made to fill the memory.
const MOST: u64 = 256 * 1024 * 1024;

trait Bytes: Read + Seek {}
impl<T: Read + Seek> Bytes for T {}

enum Kind {
    Folder(PathBuf),
    /// One file that isn't a zip.
    File(PathBuf),
    Zip(RefCell<zip::ZipArchive<Box<dyn Bytes>>>),
}

/// The files of an export. A file is named by its path from the top, `/` between folders. A file in
/// a zip inside it (a Word document is one) is `outer.zip!inner/file.txt`.
pub struct Source {
    kind: Kind,
    /// Each file's name, and its place in the zip where it is one.
    files: Vec<(String, usize)>,
    /// The zip inside this one read last, since its files are mostly asked for one after another.
    inner: RefCell<Option<(String, Box<Source>)>>,
}

impl Source {
    /// A folder, a zip (whatever its ending), or any other file, as a source with that one file.
    pub fn open(path: &Path) -> Result<Source, String> {
        let why = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        if path.is_dir() {
            let found = lorewright_core::walk::files(path, |p, _| !skipped(&name_of(p)));
            let mut files = Vec::new();
            for p in found.map_err(|e| why(&e))? {
                let rel = p.strip_prefix(path).unwrap_or(&p);
                let parts: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                files.push((parts.join("/"), 0));
            }
            files.sort();
            return Ok(Source::new(Kind::Folder(path.to_path_buf()), files));
        }
        let mut file = std::fs::File::open(path).map_err(|e| why(&e))?;
        let mut first = Vec::new();
        file.by_ref()
            .take(4)
            .read_to_end(&mut first)
            .map_err(|e| why(&e))?;
        if !is_zip(&first) {
            return Ok(Source::new(
                Kind::File(path.to_path_buf()),
                vec![(name_of(path), 0)],
            ));
        }
        file.rewind().map_err(|e| why(&e))?;
        Source::zip(Box::new(file)).map_err(|e| why(&e))
    }

    /// A zip already in memory.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Source, String> {
        Source::zip(Box::new(Cursor::new(bytes)))
    }

    fn zip(from: Box<dyn Bytes>) -> Result<Source, String> {
        let mut archive =
            zip::ZipArchive::new(from).map_err(|e| format!("not a zip that can be read: {e}"))?;
        let mut files = Vec::new();
        for i in 0..archive.len() {
            let f = archive.by_index_raw(i).map_err(|e| e.to_string())?;
            let name = f.name().map_err(|e| e.to_string())?.replace('\\', "/");
            if !f.is_dir() && !name.split('/').any(skipped) {
                files.push((name, i));
            }
        }
        files.sort();
        Ok(Source::new(Kind::Zip(RefCell::new(archive)), files))
    }

    fn new(kind: Kind, files: Vec<(String, usize)>) -> Source {
        Source {
            kind,
            files,
            inner: RefCell::default(),
        }
    }

    /// Every file's name, sorted. Hidden files and what macOS adds to a zip are left out, and so
    /// are the files inside an inner zip: see [`Source::within`].
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(n, _)| n.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// Whether [`Source::read`] would find this file, in a zip inside as well.
    pub fn can_read(&self, name: &str) -> bool {
        self.has(name) || (name.contains('!') && self.read(name).is_ok())
    }

    fn find(&self, name: &str) -> Option<usize> {
        let at = self.files.binary_search_by(|(n, _)| n.as_str().cmp(name)).ok()?;
        Some(self.files[at].1)
    }

    /// A file's bytes.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let Some(at) = self.find(name) else {
            let missing = || format!("no file '{name}' in the source");
            let (outer, rest) = name
                .match_indices('!')
                .map(|(i, _)| (&name[..i], &name[i + 1..]))
                .find(|(outer, _)| self.has(outer))
                .ok_or_else(missing)?;
            let mut inner = self.inner.borrow_mut();
            if inner.as_ref().is_none_or(|(n, _)| n != outer) {
                *inner = Some((outer.to_string(), Box::new(self.within(outer)?)));
            }
            return inner.as_ref().ok_or_else(missing)?.1.read(rest);
        };
        let why = |e: &dyn std::fmt::Display| format!("{name}: {e}");
        match &self.kind {
            Kind::Folder(dir) => all(std::fs::File::open(dir.join(name)).map_err(|e| why(&e))?),
            Kind::File(path) => all(std::fs::File::open(path).map_err(|e| why(&e))?),
            Kind::Zip(z) => all(z.borrow_mut().by_index(at).map_err(|e| why(&e))?),
        }
        .map_err(|e| why(&e))
    }

    /// A file's text: UTF-8, without the mark some programs start it with, lines ending in `\n`.
    pub fn text(&self, name: &str) -> Result<String, String> {
        let bytes = self.read(name)?;
        let text = String::from_utf8_lossy(&bytes);
        Ok(text.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
    }

    /// The zip inside this source called `name`, as a source of its own.
    pub fn within(&self, name: &str) -> Result<Source, String> {
        Source::from_bytes(self.read(name)?).map_err(|e| format!("{name}: {e}"))
    }
}

/// Whether bytes start as a zip does.
pub fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

fn all(from: impl Read) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    from.take(MOST + 1)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    if out.len() as u64 > MOST {
        return Err(format!("more than {} MB", MOST / 1024 / 1024));
    }
    Ok(out)
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Hidden files and folders, and what macOS puts beside a zip's files.
fn skipped(part: &str) -> bool {
    part.starts_with('.') || part == "__MACOSX"
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_folder_a_zip_and_bytes_read_alike() {
        let files: &[(&str, &[u8])] = &[
            ("b/two.txt", "\u{feff}two\r\nlines".as_bytes()),
            ("a.txt", b"one"),
            ("__MACOSX/a.txt", b"junk"),
            ("b/.DS_Store", b"junk"),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (name, bytes) in files {
            let p = dir.path().join("folder").join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        }
        let at = dir.path().join("export.zip");
        std::fs::write(&at, zipped(files)).unwrap();
        for s in [
            Source::open(&dir.path().join("folder")).unwrap(),
            Source::open(&at).unwrap(),
            Source::from_bytes(zipped(files)).unwrap(),
        ] {
            assert_eq!(s.names().collect::<Vec<_>>(), ["a.txt", "b/two.txt"]);
            assert_eq!(s.read("a.txt").unwrap(), b"one");
            assert_eq!(s.text("b/two.txt").unwrap(), "two\nlines");
            assert!(s.read("../export.zip").is_err());
        }
    }

    #[test]
    fn a_zip_in_a_zip_and_a_plain_file() {
        let doc = zipped(&[("word/media/a.png", b"png"), ("word/document.xml", b"<w/>")]);
        let part = zipped(&[("Notes/Tale.docx", &doc), ("Notes/x.md", b"x")]);
        let s = Source::from_bytes(zipped(&[("Part-1.zip", &part)])).unwrap();
        assert_eq!(s.names().collect::<Vec<_>>(), ["Part-1.zip"]);
        assert!(s.within("Part-1.zip").unwrap().has("Notes/x.md"));
        assert_eq!(s.read("Part-1.zip!Notes/x.md").unwrap(), b"x");
        let deep = "Part-1.zip!Notes/Tale.docx!word/media/a.png";
        assert_eq!(s.read(deep).unwrap(), b"png");
        assert!(s.read("Part-1.zip!none").is_err());

        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("world.json");
        std::fs::write(&at, "{}").unwrap();
        let s = Source::open(&at).unwrap();
        assert_eq!(s.names().collect::<Vec<_>>(), ["world.json"]);
        assert_eq!(s.text("world.json").unwrap(), "{}");
    }
}
