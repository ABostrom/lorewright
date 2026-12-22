//! A vault as a website. `export` writes the browser app, `vault.json` (every note's fields and
//! HTML) and the pictures the notes use. With `public`, it keeps the wiki's hiding rules: no
//! `Story/`, no `publish: false` notes, no "Behind the screen" callouts.

pub mod look;
pub mod render;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use lorewright_core::note::Note;
use lorewright_core::vault::{Target, Vault};
use lorewright_core::visibility::Trust;
use serde::Serialize;

pub use lorewright_core::visibility::is_published as is_public;
pub use render::{Resolver, encode, strip_secrets, to_html};

/// The browser app's files, built in.
const SHELL: &[(&str, &str)] = &[
    ("index.html", include_str!("../web/index.html")),
    ("app.js", include_str!("../web/app.js")),
    ("style.css", include_str!("../web/style.css")),
    (
        "manifest.webmanifest",
        include_str!("../web/manifest.webmanifest"),
    ),
];

/// Icons for "Add to Home Screen" on phones.
const ICONS: &[(&str, &[u8])] = &[
    ("icon-128.png", include_bytes!("../../../assets/logo-128.png")),
    ("icon-512.png", include_bytes!("../../../assets/logo-512.png")),
];

/// Undo [`encode`]: `%20` back to a space, and so on.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The core as WebAssembly (queries and the edit preview), when it was built before this crate.
#[cfg(lorewright_wasm)]
const WASM: &[(&str, &[u8])] = &[
    (
        "lorewright_web.js",
        include_bytes!("../web/pkg/lorewright_web.js"),
    ),
    (
        "lorewright_web_bg.wasm",
        include_bytes!("../web/pkg/lorewright_web_bg.wasm"),
    ),
];
#[cfg(not(lorewright_wasm))]
const WASM: &[(&str, &[u8])] = &[];

/// Makes a small copy of a picture: (source, destination, longest side).
pub type Thumbnailer = Box<dyn Fn(&Path, &Path, u32) -> Result<(), String>>;

/// What plugins add to a note's page (family, claims...): given the vault, the note and a way to
/// turn any vault note into its index on the site (`None` when the site leaves it out), a JSON
/// object whose keys the browser app knows. Plugins live above the site crate, so the CLI passes
/// this in.
pub type Extras = Box<dyn Fn(&Vault, usize, &dyn Fn(usize) -> Option<usize>) -> serde_json::Value>;

pub struct Options {
    pub public: bool,
    pub title: String,
    /// `owner/name` on GitHub, so the app can edit notes there.
    pub repo: Option<String>,
    pub branch: String,
    /// Makes a small copy of a picture (source, destination, longest side), for tiles. None: tiles
    /// use the full picture.
    pub thumbnail: Option<Thumbnailer>,
    /// Per-note additions from plugins; see [`Extras`].
    pub extras: Option<Extras>,
}

/// A map for the map view: the picture (already copied into the site) and its features. The first
/// is the world map; the others are maps of single places (a city, a district).
pub struct Map {
    /// The place it shows (the world map's own name for the first).
    pub name: String,
    /// The note it is a map of, if any.
    pub of: Option<String>,
    /// Index of the map it sits inside.
    pub parent: Option<usize>,
    pub image: String,
    pub size: (u32, u32),
    pub features: serde_json::Value,
}

#[derive(Serialize)]
struct NoteOut {
    /// Name.
    n: String,
    /// Path under docs/.
    p: String,
    /// Traits.
    t: Vec<String>,
    /// Frontmatter as written.
    fm: String,
    /// Body as HTML.
    h: String,
    /// Notes it links to (indices).
    o: Vec<usize>,
    /// First picture, for tiles.
    #[serde(skip_serializing_if = "Option::is_none")]
    img: Option<String>,
    /// A small copy of it, when the site was built with thumbnails.
    #[serde(skip_serializing_if = "Option::is_none")]
    th: Option<String>,
    aliases: Vec<String>,
    /// What plugins add (see [`Extras`]).
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    x: serde_json::Value,
}

#[derive(Serialize)]
struct Site<'a> {
    title: &'a str,
    public: bool,
    repo: Option<&'a str>,
    branch: &'a str,
    notes: Vec<NoteOut>,
    /// The world map first, then maps of single places.
    maps: Vec<serde_json::Value>,
    /// The content browser's settings, saved views and the trait schemas (as TOML text), so the
    /// browser here behaves like the app.
    browse: lorewright_core::browse::Config,
    views: Vec<lorewright_core::views::View>,
    types: Vec<String>,
    /// Fields that say where a note is (`place = true` in the types), for notes not on the map.
    place_fields: Vec<String>,
    /// The vault's calendar file (TOML text, empty when there is none), for the timeline.
    calendar: String,
}

pub struct Summary {
    pub notes: usize,
    pub hidden: usize,
    pub files: usize,
    pub wasm: bool,
}

struct SiteLinks<'a> {
    vault: &'a Vault,
    shown: &'a HashMap<usize, usize>,
    files: std::cell::RefCell<BTreeMap<String, std::path::PathBuf>>,
}

impl Resolver for SiteLinks<'_> {
    fn note(&self, target: &str) -> Option<String> {
        match self.vault.resolve(target) {
            Some(Target::Note(i)) if self.shown.contains_key(&i) => Some(self.vault.notes[i].stem.clone()),
            _ => None,
        }
    }
    fn file(&self, target: &str) -> Option<String> {
        let path = self.vault.attachment(target)?;
        let name = path.file_name()?.to_string_lossy().to_string();
        self.files.borrow_mut().insert(name.clone(), path.to_path_buf());
        Some(format!("files/{}", encode(&name)))
    }
}

fn frontmatter(n: &Note) -> String {
    n.meta
        .iter()
        .map(|(k, v)| {
            if v.starts_with('\n') || v.is_empty() {
                format!("{k}:{v}")
            } else {
                format!("{k}: {v}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Write the site into `out`.
pub fn export(vault: &Vault, out: &Path, opts: &Options, maps: Vec<Map>) -> Result<Summary, String> {
    let shown_list: Vec<usize> = (0..vault.notes.len())
        .filter(|&i| {
            let n = &vault.notes[i];
            !opts.public || is_public(&n.rel, n.field("publish"))
        })
        .collect();
    let shown: HashMap<usize, usize> = shown_list.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let links = SiteLinks {
        vault,
        shown: &shown,
        files: Default::default(),
    };

    // A Dataview query on a public page finds only what the public may read.
    let reader = if opts.public { Trust::Public } else { Trust::Full };
    let queries = lorewright_dataview::Reader::new(vault, reader);
    // What a kind of note shows under its text: a house its members.
    let schema = lorewright_core::Schema::load(&vault.root.join(".types")).ok();

    let mut notes = Vec::with_capacity(shown_list.len());
    for &i in &shown_list {
        let n = &vault.notes[i];
        let body = if opts.public {
            strip_secrets(&n.body)
        } else {
            n.body.clone()
        };
        let asked = queries.draw(&render::without_title(&body, &n.stem), Some(i));
        let below = schema.as_ref().map(|s| queries.views(s, i)).unwrap_or_default();
        let h = to_html(&(asked + &below), &links);
        let mut targets = lorewright_core::note::links(&body);
        for (_, v) in &n.meta {
            targets.extend(lorewright_core::note::links(v));
        }
        let mut o: Vec<usize> = targets
            .iter()
            .filter_map(|t| match vault.resolve(t) {
                Some(Target::Note(j)) if j != i => shown.get(&j).copied(),
                _ => None,
            })
            .collect();
        o.sort_unstable();
        o.dedup();
        let img = h
            .split("<img src=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .map(|s| s.to_string());
        let aliases = n
            .field("aliases")
            .map(lorewright_core::fm::list_items)
            .unwrap_or_default()
            .into_iter()
            .map(|a| lorewright_core::note::scalar(&a).to_string())
            .filter(|a| !a.is_empty())
            .collect();
        notes.push(NoteOut {
            n: n.stem.clone(),
            p: n.rel.clone(),
            t: n.traits.clone(),
            fm: frontmatter(n),
            h,
            o,
            img,
            th: None,
            aliases,
            x: opts
                .extras
                .as_ref()
                .map(|f| f(vault, i, &|j| shown.get(&j).copied()))
                .filter(|x| x.as_object().is_some_and(|o| !o.is_empty()))
                .unwrap_or_default(),
        });
    }

    std::fs::create_dir_all(out.join("files")).map_err(|e| format!("{}: {e}", out.display()))?;
    let files = links.files.into_inner();
    for (name, from) in &files {
        std::fs::copy(from, out.join("files").join(name)).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    // Small copies of each note's first picture, so a grid of tiles doesn't fetch every full picture.
    if let Some(make) = &opts.thumbnail {
        let mut made: HashMap<String, Option<String>> = HashMap::new();
        for n in notes.iter_mut() {
            let Some(name) = n.img.as_deref().and_then(|i| i.strip_prefix("files/")) else {
                continue;
            };
            let next = made.len();
            let th = made
                .entry(name.to_string())
                .or_insert_with(|| {
                    let from = files.get(&decode(name))?;
                    let rel = format!("thumbs/{next}.jpg");
                    make(from, &out.join(&rel), 360).ok().map(|_| rel)
                })
                .clone();
            n.th = th;
        }
    }

    // Map places that point at hidden notes are left off, and so are maps of hidden places.
    let visible = |name: &str| match vault.resolve(name) {
        Some(Target::Note(i)) => shown.contains_key(&i),
        _ => !opts.public,
    };
    let kept: Vec<usize> = (0..maps.len())
        .filter(|&k| k == 0 || maps[k].of.as_deref().is_none_or(visible))
        .collect();
    let maps: Vec<serde_json::Value> = kept
        .iter()
        .map(|&k| {
            let m = &maps[k];
            let mut features = m.features.clone();
            if let Some(obj) = features.as_object_mut() {
                obj.retain(|name, _| visible(name));
            }
            let parent = m.parent.and_then(|p| kept.iter().position(|&q| q == p));
            serde_json::json!({ "name": m.name, "of": m.of, "parent": parent, "image": m.image,
                                "size": [m.size.0, m.size.1], "features": features })
        })
        .collect();

    let site = Site {
        title: &opts.title,
        public: opts.public,
        repo: opts.repo.as_deref(),
        branch: &opts.branch,
        notes,
        maps,
        browse: lorewright_core::browse::Config::load(&vault.root),
        views: lorewright_core::views::load(&vault.root),
        place_fields: lorewright_core::Schema::load(&vault.root.join(".types"))
            .map(|s| s.place_fields().into_iter().map(str::to_string).collect())
            .unwrap_or_default(),
        types: std::fs::read_dir(vault.root.join(".types"))
            .map(|d| {
                let mut paths: Vec<_> = d
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                    .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('_'))
                    .collect();
                paths.sort();
                paths
                    .iter()
                    .filter_map(|p| std::fs::read_to_string(p).ok())
                    .collect()
            })
            .unwrap_or_default(),
        calendar: std::fs::read_to_string(vault.root.join(lorewright_calendar_model::CALENDAR))
            .unwrap_or_default(),
    };
    let json = serde_json::to_string(&site).map_err(|e| e.to_string())?;
    let write =
        |name: &str, bytes: &[u8]| std::fs::write(out.join(name), bytes).map_err(|e| format!("{name}: {e}"));
    write("vault.json", json.as_bytes())?;
    for (name, text) in SHELL {
        write(
            name,
            text.replace("{{TITLE}}", &render::escape(&opts.title)).as_bytes(),
        )?;
    }
    for (name, bytes) in WASM.iter().chain(ICONS) {
        write(name, bytes)?;
    }
    write("look.css", look::css(&vault.root).as_bytes())?;
    std::fs::create_dir_all(out.join("fonts")).map_err(|e| e.to_string())?;
    for (name, bytes) in look::FONTS {
        write(name, bytes)?;
    }
    write(".nojekyll", b"")?;
    Ok(Summary {
        notes: site.notes.len(),
        hidden: vault.notes.len() - site.notes.len(),
        files: files.len(),
        wasm: !WASM.is_empty(),
    })
}
