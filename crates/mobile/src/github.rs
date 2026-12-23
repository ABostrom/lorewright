//! Reading a public repository: which commit is newest, which files it holds, and their contents.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lorewright_site::encode;
use serde_json::Value;
use ureq::Agent;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

use crate::Progress;

/// Files fetched at once.
const AT_ONCE: usize = 12;
/// The largest single file read (a picture; notes are far smaller).
const LARGEST: u64 = 40 * 1024 * 1024;

pub struct GitHub {
    agent: Agent,
    api: String,
    raw: String,
}

impl Default for GitHub {
    fn default() -> Self {
        Self::at("https://api.github.com", "https://raw.githubusercontent.com")
    }
}

/// `owner/name` from what a person types or pastes: that, or the repository's address.
pub(crate) fn repo_name(typed: &str) -> Result<String, String> {
    let t = typed.trim().trim_end_matches('/');
    let t = t.split_once("github.com/").map_or(t, |(_, rest)| rest);
    let mut parts = t.split('/');
    let ok = |s: &str| {
        !s.is_empty()
            && !s.starts_with('.')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    match (parts.next(), parts.next()) {
        (Some(owner), Some(name)) if ok(owner) && ok(name.trim_end_matches(".git")) => {
            Ok(format!("{owner}/{}", name.trim_end_matches(".git")))
        }
        _ => Err("Type it as owner/name, or paste the repository's address from GitHub".into()),
    }
}

impl GitHub {
    /// GitHub, or a stand-in for tests, by the addresses of its API and its raw files.
    pub fn at(api: &str, raw: &str) -> Self {
        // Fails only when one is already installed, which does as well.
        // Deprecated for having no post-quantum key exchange, which GitHub doesn't ask for; the
        // default provider needs CMake and more to build for Android.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        // A computer behind a proxy of its own names its certificates this way; phones don't.
        let extra = std::env::var_os("SSL_CERT_FILE")
            .and_then(|p| std::fs::read(p).ok())
            .map(|pem| {
                ureq::tls::parse_pem(&pem)
                    .filter_map(Result::ok)
                    .filter_map(|item| match item {
                        ureq::tls::PemItem::Certificate(c) => Some(c),
                        _ => None,
                    })
                    .collect::<Vec<Certificate<'static>>>()
            })
            .filter(|c| !c.is_empty());
        let roots = extra.map_or(RootCerts::WebPki, |c| RootCerts::new_with_certs(&c));
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .user_agent("lorewright")
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(90)))
            .max_idle_connections_per_host(AT_ONCE)
            .max_idle_connections(AT_ONCE * 2)
            .tls_config(TlsConfig::builder().root_certs(roots).build())
            .build()
            .new_agent();
        GitHub {
            agent,
            api: api.into(),
            raw: raw.into(),
        }
    }

    fn get(&self, url: &str, accept: &str) -> Result<Vec<u8>, String> {
        let offline = |e: ureq::Error| {
            eprintln!("{url}: {e}"); // Why, for the phone's own log.
            "Can't reach GitHub. What's already on the phone still works.".to_string()
        };
        let mut res = self
            .agent
            .get(url)
            .header("Accept", accept)
            .call()
            .map_err(offline)?;
        match res.status().as_u16() {
            200 => res
                .body_mut()
                .with_config()
                .limit(LARGEST)
                .read_to_vec()
                .map_err(offline),
            404 | 409 | 422 => Err("not found".into()),
            403 | 429 => Err("GitHub is asking for a pause. Try again in an hour.".into()),
            n => Err(format!("GitHub answered with an error ({n}). Try again later.")),
        }
    }

    /// The newest commit on the repository's main branch.
    pub(crate) fn newest(&self, repo: &str) -> Result<String, String> {
        let url = format!("{}/repos/{repo}/commits/HEAD", self.api);
        let sha = self
            .get(&url, "application/vnd.github.sha")
            .map_err(|e| match e.as_str() {
                "not found" => format!(
                    "Can't find {repo} on GitHub. Check the spelling. A private vault can't be opened yet."
                ),
                _ => e,
            })?;
        let sha = String::from_utf8_lossy(&sha).trim().to_string();
        if sha.len() < 40 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("GitHub's answer made no sense. Try again later.".into());
        }
        Ok(sha)
    }

    /// Every file at a commit: path to the fingerprint of its content.
    pub(crate) fn files(&self, repo: &str, commit: &str) -> Result<BTreeMap<String, String>, String> {
        let url = format!("{}/repos/{repo}/git/trees/{commit}?recursive=1", self.api);
        let tree: Value = serde_json::from_slice(&self.get(&url, "application/vnd.github+json")?)
            .map_err(|_| "GitHub's list of files made no sense. Try again later.")?;
        if tree["truncated"] == true {
            return Err("This vault has too many files for the phone app".into());
        }
        Ok(tree["tree"]
            .as_array()
            .into_iter()
            .flatten()
            // A link to another file ("120000") holds a path, not a note.
            .filter(|f| f["type"] == "blob" && f["mode"] != "120000")
            .filter_map(|f| Some((f["path"].as_str()?.to_string(), f["sha"].as_str()?.to_string())))
            .collect())
    }

    pub(crate) fn file(&self, repo: &str, commit: &str, path: &str) -> Result<Vec<u8>, String> {
        let path: Vec<String> = path.split('/').map(encode).collect();
        let url = format!("{}/{repo}/{commit}/{}", self.raw, path.join("/"));
        self.get(&url, "*/*")
    }

    /// Many files at once, all or nothing.
    pub(crate) fn many(
        &self,
        repo: &str,
        commit: &str,
        paths: &[&String],
        progress: &Progress,
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        progress.total.store(paths.len(), Ordering::Relaxed);
        let next = AtomicUsize::new(0);
        let got = Mutex::new(Vec::with_capacity(paths.len()));
        let failed = Mutex::new(None);
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(paths.len()) {
                s.spawn(|| {
                    while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                        // Once more before giving up: one dropped connection shouldn't lose the lot.
                        match self
                            .file(repo, commit, path)
                            .or_else(|_| self.file(repo, commit, path))
                        {
                            Ok(bytes) => got.lock().unwrap().push((path.to_string(), bytes)),
                            Err(e) => {
                                failed.lock().unwrap().get_or_insert(format!("{path}: {e}"));
                                next.store(paths.len(), Ordering::Relaxed);
                            }
                        }
                        progress.done.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        match failed.into_inner().unwrap() {
            Some(e) => Err(e),
            None => Ok(got.into_inner().unwrap()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::repo_name;

    #[test]
    fn names_and_addresses() {
        for typed in [
            "ada/world",
            " ada/world/ ",
            "https://github.com/ada/world",
            "github.com/ada/world.git",
            "https://github.com/ada/world/tree/main/docs",
        ] {
            assert_eq!(repo_name(typed).as_deref(), Ok("ada/world"), "{typed}");
        }
        for typed in ["", "world", "ada/", "ada/wor ld", "../x", "ada/.."] {
            assert!(repo_name(typed).is_err(), "{typed}");
        }
    }
}
