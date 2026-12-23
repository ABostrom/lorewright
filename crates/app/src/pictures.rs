//! Pictures pasted or dropped into a note: the file goes into the vault's pictures folder, and
//! `![[its name]]` into the text. A file already in the vault is linked where it is.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use gpui_kit::{ClipboardEntry, ClipboardItem, ImageFormat};
use lorewright_core::Vault;

/// Folders a vault may keep its pictures in, most usual first. The first there is gets them;
/// a vault with none gets the first of these.
const FOLDERS: &[&str] = &["images", "attachments", "assets", "media", "pictures"];

/// What the preview, the website and other Markdown apps all show.
const SHOWN: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp"];

/// Kept as PNG instead: browsers don't show them.
const TURNED: &[&str] = &["tif", "tiff", "ico"];

/// A picture on its way into the vault.
pub enum Picture {
    /// From the clipboard, with the ending its kind of file has.
    Bytes(Vec<u8>, &'static str),
    File(PathBuf),
}

/// A picture that is in the vault now.
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub path: PathBuf,
    /// Whether it had to be written.
    pub new: bool,
}

impl Kept {
    /// What to put in the note.
    pub fn embed(&self) -> String {
        let name = self.path.file_name().unwrap_or_default();
        format!("![[{}]]", name.to_string_lossy())
    }
}

fn ending(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// The pictures among some files, and how many files were something else.
pub fn among(paths: &[PathBuf]) -> (Vec<Picture>, usize) {
    let found: Vec<Picture> = paths
        .iter()
        .filter(|p| {
            let e = ending(p);
            SHOWN.contains(&e.as_str()) || TURNED.contains(&e.as_str())
        })
        .map(|p| Picture::File(p.clone()))
        .collect();
    let others = paths.len() - found.len();
    (found, others)
}

/// The pictures a paste should bring in: empty when it is text to paste as usual. Spreadsheets and
/// word processors put a picture of the text beside it, so text wins, unless it is only the address
/// of the picture, as some browsers add.
pub fn pasted(item: &ClipboardItem) -> Vec<Picture> {
    let entries = item.entries();
    let files = entries.iter().find_map(|e| match e {
        ClipboardEntry::ExternalPaths(p) => Some(among(p.paths()).0),
        _ => None,
    });
    if let Some(files) = files.filter(|f| !f.is_empty()) {
        return files;
    }
    let words = |t: &str| !t.trim().is_empty() && !is_address(t.trim());
    if entries
        .iter()
        .any(|e| matches!(e, ClipboardEntry::String(s) if words(s.text())))
    {
        return Vec::new();
    }
    entries
        .iter()
        .find_map(|e| match e {
            ClipboardEntry::Image(i) => Some(Picture::Bytes(i.bytes().to_vec(), kind(i.format()))),
            _ => None,
        })
        .into_iter()
        .collect()
}

fn is_address(t: &str) -> bool {
    !t.contains(char::is_whitespace)
        && ["http://", "https://", "file://", "data:"]
            .iter()
            .any(|s| t.starts_with(s))
}

/// The ending for a picture from the clipboard. Windows hands screenshots over as bitmaps, many
/// times the size they need to be, so what isn't a web format becomes a PNG.
fn kind(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        _ => "png",
    }
}

/// Where new pictures go: beside `docs/` when notes live there, else in the vault itself.
pub fn folder(vault: &Vault) -> PathBuf {
    FOLDERS
        .iter()
        .flat_map(|f| [vault.root.join(f), vault.docs.join(f)])
        .find(|p| p.is_dir())
        .unwrap_or_else(|| vault.root.join(FOLDERS[0]))
}

/// A name that a link can hold and every system can store: `[`, `#`, `|` and the like end a link early.
fn clean(name: &str) -> String {
    let swapped: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "[]#^|\\/:*?\"<>".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let tidy = swapped.split_whitespace().collect::<Vec<_>>().join(" ");
    let tidy = tidy.trim_matches(['.', ' ']);
    if tidy.is_empty() {
        "picture".into()
    } else {
        tidy.into()
    }
}

/// What a picture nobody has named is called, before its ending.
fn unnamed(note: &str) -> String {
    format!("{} picture", clean(note))
}

/// Whether a file is named by nobody: Windows' Snipping Tool puts a screenshot on the clipboard as
/// a file called `{B310D3D9-39FE-4FF3-AA09-A1480E14B97A}.png`.
fn is_guid(stem: &str) -> bool {
    stem.strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .is_some_and(|s| {
            s.split('-').map(str::len).eq([8, 4, 4, 4, 12])
                && s.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
        })
}

/// Bring a picture into the vault for the note called `note`. The same picture under the same name
/// is used again rather than kept twice; another one of that name gets a number, since links find
/// pictures by name alone. Slow for a large picture: not for the window's thread.
pub fn keep(vault: &Vault, note: &str, picture: &Picture) -> Result<Kept, String> {
    let (bytes, stem, end) = match picture {
        Picture::Bytes(bytes, end) => {
            let bytes = if *end == "png" {
                as_png(bytes)?
            } else {
                bytes.clone()
            };
            (bytes, unnamed(note), end.to_string())
        }
        Picture::File(path) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // Already here, and the one a link by that name reaches.
            if let Some(here) = vault.attachment(&name)
                && here.canonicalize().ok() == path.canonicalize().ok()
                && clean(&name) == name
            {
                return Ok(Kept {
                    path: here.to_path_buf(),
                    new: false,
                });
            }
            let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let stem = if is_guid(&stem) {
                unnamed(note)
            } else {
                clean(&stem)
            };
            match ending(path) {
                e if TURNED.contains(&e.as_str()) => (as_png(&bytes)?, stem, "png".into()),
                e => (bytes, stem, e),
            }
        }
    };
    let dir = folder(vault);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for n in 1..10_000 {
        let name = match n {
            1 => format!("{stem}.{end}"),
            n => format!("{stem} {n}.{end}"),
        };
        let path = dir.join(&name);
        // One anywhere in the vault takes the name, whatever its case.
        if let Some(there) = vault
            .attachment(&name)
            .filter(|p| p.is_file())
            .or(path.is_file().then_some(&path))
        {
            if same(there, &bytes) {
                return Ok(Kept {
                    path: there.to_path_buf(),
                    new: false,
                });
            }
            continue;
        }
        match std::fs::File::create_new(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&bytes) {
                    let _ = std::fs::remove_file(&path);
                    return Err(format!("{}: {e}", path.display()));
                }
                return Ok(Kept { path, new: true });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err(format!("{} is full of pictures called {stem}", dir.display()))
}

fn same(path: &Path, bytes: &[u8]) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64)
        && std::fs::read(path).is_ok_and(|b| b == bytes)
}

/// `bytes` as a PNG; one already is left alone.
fn as_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(bytes.to_vec());
    }
    let unread = |e: image::ImageError| format!("the picture can't be read: {e}");
    let mut out = std::io::Cursor::new(Vec::new());
    image::load_from_memory(bytes)
        .map_err(unread)?
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(unread)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;

    use gpui_kit::{ClipboardString, ExternalPaths, Image};

    use super::*;

    fn png(shade: u8) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([shade; 3]));
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn vault(name: &str) -> (PathBuf, Vault) {
        let root = std::env::temp_dir().join(format!("lw-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Ford.md"), "A ford.\n").unwrap();
        let v = Vault::open(&root).unwrap();
        (root, v)
    }

    #[test]
    fn names_never_collide_and_the_same_picture_is_kept_once() {
        let (root, mut v) = vault("names");
        let first = keep(&v, "Ford", &Picture::Bytes(png(1), "png")).unwrap();
        assert_eq!(first.path, root.join("images/Ford picture.png"));
        assert_eq!(
            (first.embed().as_str(), first.new),
            ("![[Ford picture.png]]", true)
        );
        v.add_file(&first.path);
        assert!(!keep(&v, "Ford", &Picture::Bytes(png(1), "png")).unwrap().new);
        let second = keep(&v, "Ford", &Picture::Bytes(png(2), "png")).unwrap();
        assert_eq!(second.embed(), "![[Ford picture 2.png]]");

        // A file from elsewhere, with a name a link couldn't hold; and one of the vault's own.
        let from = root.with_extension("elsewhere");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("Map [old] #2.PNG"), png(3)).unwrap();
        let file = keep(&v, "Ford", &Picture::File(from.join("Map [old] #2.PNG"))).unwrap();
        assert_eq!(file.embed(), "![[Map old 2.png]]");
        // A screenshot as Windows' Snipping Tool hands it over is named as any other.
        let snip = from.join("{B310D3D9-39FE-4FF3-AA09-A1480E14B97A}.png");
        std::fs::write(&snip, png(6)).unwrap();
        let snip = keep(&v, "Ford", &Picture::File(snip)).unwrap();
        assert_eq!(snip.embed(), "![[Ford picture 3.png]]");
        assert!(!is_guid("{Old bridge}") && !is_guid("Old-bridge"));
        let own = keep(&v, "Ford", &Picture::File(first.path.clone())).unwrap();
        assert_eq!(
            own,
            Kept {
                path: first.path,
                new: false
            }
        );
        // The name is taken in another folder, by another picture.
        std::fs::create_dir_all(root.join("docs/maps")).unwrap();
        std::fs::write(root.join("docs/maps/seal.png"), png(4)).unwrap();
        std::fs::write(from.join("Seal.png"), png(5)).unwrap();
        let v = Vault::open(&root).unwrap();
        let seal = keep(&v, "Ford", &Picture::File(from.join("Seal.png"))).unwrap();
        assert_eq!(seal.embed(), "![[Seal 2.png]]");
        let _ = std::fs::remove_dir_all(&from);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bitmap_becomes_a_png_and_rubbish_is_refused() {
        let (root, v) = vault("bitmap");
        let mut bmp = std::io::Cursor::new(Vec::new());
        image::load_from_memory(&png(9))
            .unwrap()
            .write_to(&mut bmp, image::ImageFormat::Bmp)
            .unwrap();
        let kept = keep(&v, "Ford", &Picture::Bytes(bmp.into_inner(), "png")).unwrap();
        assert!(std::fs::read(&kept.path).unwrap().starts_with(b"\x89PNG"));
        assert!(keep(&v, "Ford", &Picture::Bytes(b"no".to_vec(), "png")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pictures_go_where_the_vault_keeps_them() {
        let (root, v) = vault("folder");
        assert_eq!(folder(&v), root.join("images"));
        std::fs::create_dir(root.join("docs/attachments")).unwrap();
        assert_eq!(folder(&v), root.join("docs/attachments"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn text_beside_a_picture_wins() {
        let image = || ClipboardEntry::Image(Image::from_bytes(ImageFormat::Bmp, png(1)));
        let text = |t: &str| ClipboardEntry::String(ClipboardString::new(t.into()));
        let count = |entries: Vec<ClipboardEntry>| pasted(&ClipboardItem { entries }).len();
        assert_eq!(count(vec![image()]), 1);
        assert_eq!(count(vec![text("Name\tAge"), image()]), 0);
        assert_eq!(count(vec![text("https://example.com/a.png"), image()]), 1);
        assert_eq!(count(vec![text("https://example.com/a.png")]), 0);
        let files = |list: &[&str]| {
            ClipboardEntry::ExternalPaths(ExternalPaths(list.iter().map(PathBuf::from).collect()))
        };
        assert_eq!(
            count(vec![files(&["/a.png", "/b.JPG", "/c.pdf"]), text("/a.png")]),
            2
        );
        assert_eq!(count(vec![files(&["/c.pdf"])]), 0);
    }
}
