//! Writing a handout out: the page as HTML, or a PDF or picture made by a browser already on the
//! machine (Chrome, Chromium or Edge, run headless), so Lorewright carries no PDF library.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Html,
    Pdf,
    Png,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Html => "html",
            Kind::Pdf => "pdf",
            Kind::Png => "png",
        }
    }

    /// The kind a file name asks for, by its extension.
    pub fn of(path: &Path) -> Option<Kind> {
        match path.extension()?.to_str()?.to_lowercase().as_str() {
            "html" | "htm" => Some(Kind::Html),
            "pdf" => Some(Kind::Pdf),
            "png" => Some(Kind::Png),
            _ => None,
        }
    }
}

/// Where an export goes when no path is given: `exports/handouts/<Note>.<ext>` in the vault.
pub fn default_out(root: &Path, name: &str, kind: Kind) -> PathBuf {
    let safe: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    root.join("exports")
        .join("handouts")
        .join(format!("{safe}.{}", kind.ext()))
}

/// Exports are made again whenever asked, so they stay out of git: `exports/.gitignore` ignores
/// everything under it. Made once; a vault that wants them committed can change it.
pub fn keep_out_of_git(root: &Path) {
    let dir = root.join("exports");
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(
            &ignore,
            "# Handouts and other exports are made again on demand: not committed.\n*\n",
        );
    }
}

/// A headless browser: `LOREWRIGHT_BROWSER`, then Chrome, Chromium or Edge on the PATH, then
/// where they usually install.
pub fn find_browser() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LOREWRIGHT_BROWSER").map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    let names = [
        "chrome",
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "msedge",
        "microsoft-edge",
        "microsoft-edge-stable",
    ];
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for n in names {
                for cand in [dir.join(n), dir.join(format!("{n}.exe"))] {
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    let mut known: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var).map(PathBuf::from) {
            known.push(base.join(r"Microsoft\Edge\Application\msedge.exe"));
            known.push(base.join(r"Google\Chrome\Application\chrome.exe"));
        }
    }
    known.push("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into());
    known.push("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge".into());
    known.push("/Applications/Chromium.app/Contents/MacOS/Chromium".into());
    known.into_iter().find(|p| p.is_file())
}

fn file_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let s = s.trim_start_matches('/');
    let mut out = String::from("file:///");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Write `html` to `out` as `kind`. PDF and PNG need a browser ([`find_browser`]); the picture is
/// the first sheet of `paper`, at twice screen size.
pub fn write(html: &str, out: &Path, kind: Kind, paper: crate::page::Paper) -> Result<PathBuf, String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if kind == Kind::Html {
        std::fs::write(out, html).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok(out.to_path_buf());
    }
    let browser = find_browser().ok_or(
        "no browser found for PDF or image export: install Chrome or Edge, or set LOREWRIGHT_BROWSER to one (HTML works without)",
    )?;
    let page = std::env::temp_dir().join(format!(
        "lorewright-handout-{}-{}.html",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&page, html).map_err(|e| format!("{}: {e}", page.display()))?;
    // The browser writes where it's told only if the path is absolute.
    let out_abs = std::path::absolute(out).unwrap_or_else(|_| out.to_path_buf());
    let _ = std::fs::remove_file(&out_abs);
    let mut cmd = Command::new(&browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
        // Nothing to fetch: the page holds everything, so the browser needn't call home.
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-domain-reliability",
        "--disable-sync",
        "--no-pings",
        "--metrics-recording-only",
        "--disable-features=Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,CertificateTransparencyComponentUpdater",
        "--variations-server-url=data:,",
    ]);
    // A browser run as root on Linux (containers, CI) refuses to start without this.
    #[cfg(target_os = "linux")]
    cmd.arg("--no-sandbox");
    match kind {
        Kind::Pdf => {
            cmd.arg("--no-pdf-header-footer")
                .arg(format!("--print-to-pdf={}", out_abs.display()));
        }
        Kind::Png => {
            let (w, h) = paper.px();
            cmd.arg(format!("--window-size={w},{h}"))
                .arg("--force-device-scale-factor=2")
                .arg(format!("--screenshot={}", out_abs.display()));
        }
        Kind::Html => unreachable!(),
    }
    cmd.arg(file_url(&page));
    let res = cmd.output();
    let _ = std::fs::remove_file(&page);
    let res = res.map_err(|e| format!("{}: {e}", browser.display()))?;
    if !out_abs.is_file() {
        let err = String::from_utf8_lossy(&res.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        return Err(format!("{} made no {}: {last}", browser.display(), kind.ext()));
    }
    Ok(out_abs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_and_paths() {
        assert_eq!(file_url(Path::new("/tmp/a b.html")), "file:///tmp/a%20b.html");
        assert_eq!(
            file_url(Path::new(r"C:\Users\A\x.html")),
            "file:///C:/Users/A/x.html"
        );
        assert_eq!(Kind::of(Path::new("x.PDF")), Some(Kind::Pdf));
        assert_eq!(Kind::of(Path::new("x.txt")), None);
        assert!(default_out(Path::new("/v"), "A/B: c", Kind::Png).ends_with("exports/handouts/A_B_ c.png"));
    }
}
