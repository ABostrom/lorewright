//! Finding a browser and printing with it.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use lorewright_print_api::{Kind, Page};

/// How long one page may take, so that a browser that never answers doesn't hold its caller up.
const LONGEST: Duration = Duration::from_secs(60);

/// The browser to print with: `LOREWRIGHT_BROWSER`, then Chrome, Chromium or Edge on the PATH, then
/// where they usually install.
fn find() -> Option<PathBuf> {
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

/// The page as a file of its kind.
pub fn print(page: &Page) -> Result<Vec<u8>, String> {
    let browser = find().ok_or(
        "no browser found for PDF or image export: install Chrome or Edge, or set LOREWRIGHT_BROWSER to one (HTML works without)",
    )?;
    print_with(&browser, page, LONGEST)
}

fn print_with(browser: &Path, page: &Page, longest: Duration) -> Result<Vec<u8>, String> {
    let bad = |e: std::io::Error| format!("can't print: {e}");
    let dir = tempfile::Builder::new()
        .prefix("lorewright-print-")
        .tempdir()
        .map_err(bad)?;
    let (from, said) = (dir.path().join("page.html"), dir.path().join("said.txt"));
    std::fs::write(&from, &page.html).map_err(bad)?;
    let mut cmd = Command::new(browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--no-first-run",
        "--no-default-browser-check",
        // The page holds everything it shows, so the browser needn't call home.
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
    let (kind, to) = match page.kind {
        Kind::Pdf => {
            let to = dir.path().join("page.pdf");
            cmd.arg("--no-pdf-header-footer")
                .arg(format!("--print-to-pdf={}", to.display()));
            ("pdf", to)
        }
        Kind::Png => {
            let to = dir.path().join("page.png");
            // CSS has 96 pixels to the inch.
            let px = |mm: f32| (mm / 25.4 * 96.).round() as u32;
            cmd.arg(format!(
                "--window-size={},{}",
                px(page.width_mm),
                px(page.height_mm)
            ))
            .arg("--force-device-scale-factor=2")
            .arg(format!("--screenshot={}", to.display()));
            ("png", to)
        }
    };
    let mut child = cmd
        .arg(file_url(&from))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // To a file: a pipe nobody reads fills up, and then the browser waits for ever.
        .stderr(std::fs::File::create(&said).map_err(bad)?)
        .spawn()
        .map_err(|e| format!("{}: {e}", browser.display()))?;
    wait(&mut child, longest).map_err(|e| format!("{}: {e}", browser.display()))?;
    std::fs::read(&to).map_err(|_| {
        let said = std::fs::read(&said).unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        format!("{} made no {kind}: {last}", browser.display())
    })
}

/// Wait for it to end, and end it when it takes longer than `longest`.
fn wait(child: &mut Child, longest: Duration) -> Result<(), String> {
    let start = Instant::now();
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Ok(());
        }
        if start.elapsed() > longest {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("no answer after {} seconds", longest.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(kind: Kind) -> Page {
        Page {
            html: "<!DOCTYPE html><p>Come at once.</p>".into(),
            kind,
            width_mm: 210.,
            height_mm: 297.,
        }
    }

    #[test]
    fn urls() {
        assert_eq!(file_url(Path::new("/tmp/a b.html")), "file:///tmp/a%20b.html");
        assert_eq!(
            file_url(Path::new(r"C:\Users\A\x.html")),
            "file:///C:/Users/A/x.html"
        );
    }

    /// One test, as a program started while another is being written can hold that file open.
    #[test]
    fn prints_and_says_why_it_cant() {
        #[cfg(unix)]
        a_browser_that_fails_or_hangs_is_an_error();
        // The computers that test Lorewright mostly have one.
        if find().is_some() {
            a_page_becomes_a_pdf_and_a_picture();
        }
    }

    fn a_page_becomes_a_pdf_and_a_picture() {
        assert!(print(&page(Kind::Pdf)).unwrap().starts_with(b"%PDF"));
        let png = print(&page(Kind::Png)).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        // An A4 sheet at 96 to the inch, twice over.
        let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        assert_eq!((side(16), side(20)), (1588, 2246));
    }

    #[cfg(unix)]
    fn a_browser_that_fails_or_hangs_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let fake = |name: &str, does: &str| {
            let p = dir.path().join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{does}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let soon = Duration::from_millis(300);
        let e = print_with(&fake("broken", "echo no display >&2"), &page(Kind::Pdf), LONGEST);
        assert!(e.unwrap_err().ends_with("made no pdf: no display"));
        let e = print_with(&fake("stuck", "exec sleep 20"), &page(Kind::Pdf), soon);
        assert!(e.unwrap_err().contains("no answer"));
    }
}
