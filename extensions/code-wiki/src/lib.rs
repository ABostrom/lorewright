//! Code wiki: for a wiki that documents a codebase. Each page lists the code it describes in
//! `covers:` (path globs from the repository's root) and the commit it was last checked against
//! in `verified_at:`. The checker then says:
//!
//! - **page behind its code**: covered files changed in commits after `verified_at`;
//! - **covers matches no file**: a glob that names nothing (the code moved and the page didn't);
//! - **verified_at is not a commit**: the stamp names no commit in the repository.
//!
//! Commands: `pages <file>...` (which pages cover these files), `uncovered <folder>...`
//! (source files no page covers), `stale` (every page behind its code, with the files).
//!
//! It reads the repository through the `repo` capability: files and git history, read-only.

use std::collections::BTreeMap;

use lorewright_extension_api::{self as lw, Extension, Finding, glob, repo, vault};

/// Files that count as code for `uncovered`, as the hook it replaces counts them.
const SOURCE: &[&str] = &["h", "hpp", "cpp", "inl", "cs", "ini", "py"];

/// How many changed files a finding names before saying "and N more".
const SHOWN: usize = 5;

struct CodeWiki;

/// A page that covers code.
struct Page {
    name: String,
    covers: Vec<String>,
    verified_at: String,
}

/// Every page that covers code, by name.
fn pages() -> Vec<Page> {
    let mut names = vault::note_names();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let covers: Vec<String> = vault::field_values(&name, "covers")
                .into_iter()
                .map(|c| c.split(" #").next().unwrap_or(&c).trim().to_string())
                .filter(|c| !c.is_empty())
                .collect();
            if covers.is_empty() {
                return None;
            }
            let verified_at = vault::field_values(&name, "verified_at")
                .into_iter()
                .next()
                .unwrap_or_default();
            Some(Page {
                name,
                covers,
                verified_at,
            })
        })
        .collect()
}

fn covered_by(page: &Page, file: &str) -> bool {
    page.covers.iter().any(|c| glob::matches(c, file))
}

fn list(files: &[String]) -> String {
    let mut s = files.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if files.len() > SHOWN {
        s.push_str(&format!(" and {} more", files.len() - SHOWN));
    }
    s
}

/// The covered files changed since each page's stamp, for pages behind their code.
fn stale() -> Result<Vec<(Page, Vec<String>)>, String> {
    let mut out = Vec::new();
    for p in pages() {
        if p.verified_at.is_empty() || !repo::has_commit(&p.verified_at) {
            continue;
        }
        let changed: Vec<String> = repo::changed_since(&p.verified_at)?
            .into_iter()
            .filter(|f| covered_by(&p, f))
            .collect();
        if !changed.is_empty() {
            out.push((p, changed));
        }
    }
    Ok(out)
}

fn is_source(f: &str) -> bool {
    f.rsplit_once('.')
        .is_some_and(|(_, ext)| SOURCE.contains(&ext.to_ascii_lowercase().as_str()))
}

impl Extension for CodeWiki {
    fn new() -> Self {
        CodeWiki
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        // No repository (a vault opened on its own): nothing to say rather than an error each time.
        if repo::root().is_err() {
            return Ok(Vec::new());
        }
        match check {
            "stale-page" => Ok(stale()?
                .into_iter()
                .map(|(p, files)| {
                    let short: String = p.verified_at.chars().take(9).collect();
                    Finding::new(
                        &p.name,
                        format!(
                            "{} covered file{} changed since {short}: {}",
                            files.len(),
                            if files.len() == 1 { "" } else { "s" },
                            list(&files)
                        ),
                    )
                })
                .collect()),
            "dead-cover" => {
                let mut out = Vec::new();
                // One listing per folder, however many globs start there.
                let mut by_base: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for p in pages() {
                    for c in &p.covers {
                        let base = glob::base(c).to_string();
                        if !by_base.contains_key(&base) {
                            let files = repo::files(&base).unwrap_or_default();
                            by_base.insert(base.clone(), files);
                        }
                        if !by_base[&base].iter().any(|f| glob::matches(c, f)) {
                            out.push(Finding::new(
                                &p.name,
                                format!("covers `{c}`, which matches no file"),
                            ));
                        }
                    }
                }
                Ok(out)
            }
            "unknown-verified" => Ok(pages()
                .into_iter()
                .filter(|p| !p.verified_at.is_empty() && !repo::has_commit(&p.verified_at))
                .map(|p| {
                    Finding::new(
                        &p.name,
                        format!("verified_at {} is not a commit in the repository", p.verified_at),
                    )
                })
                .collect()),
            _ => Err(format!("no check called '{check}'")),
        }
    }

    fn run_command(&self, command: &str, args: &[String], json: bool) -> Result<String, String> {
        let root = repo::root()?;
        match command {
            "pages" => {
                if args.is_empty() {
                    return Err("usage: pages <file>... (paths from the repository's root)".into());
                }
                let all = pages();
                let mut rows = Vec::new();
                for f in args {
                    let f = f.replace('\\', "/");
                    let f = f.strip_prefix(&format!("{root}/")).unwrap_or(&f).to_string();
                    let mut hits: Vec<String> = all
                        .iter()
                        .filter(|p| covered_by(p, &f))
                        .map(|p| p.name.clone())
                        .collect();
                    hits.sort();
                    rows.push((f, hits));
                }
                Ok(if json {
                    let o: Vec<String> = rows
                        .iter()
                        .map(|(f, h)| format!("{{\"file\":{},\"pages\":{}}}", q(f), arr(h)))
                        .collect();
                    format!("{{\"files\":[{}]}}", o.join(","))
                } else {
                    rows.iter()
                        .map(|(f, h)| {
                            if h.is_empty() {
                                format!("{f}  <- no page")
                            } else {
                                format!("{f}  <- {}", h.join(", "))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            }
            "uncovered" => {
                if args.is_empty() {
                    return Err("usage: uncovered <folder>... (from the repository's root)".into());
                }
                let all = pages();
                let mut out = Vec::new();
                for folder in args {
                    for f in repo::files(folder.trim_end_matches('/'))? {
                        if is_source(&f) && !all.iter().any(|p| covered_by(p, &f)) {
                            out.push(f);
                        }
                    }
                }
                Ok(if json {
                    format!("{{\"uncovered\":{}}}", arr(&out))
                } else if out.is_empty() {
                    "Every source file there is covered by a page.".into()
                } else {
                    format!("{} source files no page covers:\n{}", out.len(), out.join("\n"))
                })
            }
            "stale" => {
                let s = stale()?;
                Ok(if json {
                    let o: Vec<String> = s
                        .iter()
                        .map(|(p, f)| {
                            format!(
                                "{{\"page\":{},\"verified_at\":{},\"changed\":{}}}",
                                q(&p.name),
                                q(&p.verified_at),
                                arr(f)
                            )
                        })
                        .collect();
                    format!("{{\"stale\":[{}]}}", o.join(","))
                } else if s.is_empty() {
                    "Every page is up to date with its code.".into()
                } else {
                    let mut lines = vec![format!("{} pages behind their code:", s.len())];
                    for (p, f) in &s {
                        lines.push(format!("{} ({} files): {}", p.name, f.len(), list(f)));
                    }
                    lines.join("\n")
                })
            }
            _ => Err(format!("no command called '{command}'")),
        }
    }
}

/// A JSON string.
fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn arr(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| q(s)).collect::<Vec<_>>().join(","))
}

lw::register_extension!(CodeWiki);
