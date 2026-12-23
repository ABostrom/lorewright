//! A command that is killed, at whatever moment, leaves notes the next command can make whole.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const NOTES: usize = 150;

fn lorewright(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lorewright"));
    c.env("LOREWRIGHT_DATA", dir.join("data"));
    c.arg("--root").arg(dir.join("vault")).args(args);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

fn runs(dir: &Path, args: &[&str]) {
    let o = lorewright(dir, args).stderr(Stdio::piped()).output().unwrap();
    let said = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(o.status.success(), "{args:?}: {said}");
}

/// Every file among the notes, by path, with its text.
fn notes(dir: &Path) -> BTreeMap<String, String> {
    fn add(at: &Path, rel: &str, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(at).unwrap().flatten() {
            let rel = format!("{rel}/{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                add(&e.path(), &rel, out);
            } else {
                out.insert(rel, std::fs::read_to_string(e.path()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    add(&dir.join("vault/docs"), "", &mut out);
    out
}

#[test]
fn a_command_killed_at_any_moment_loses_nothing() {
    let changes: [&[&str]; 4] = [
        &["rename", "Hub", "Core"],
        &["rename", "Hub", "hub"],
        &["move", "Hub", "Deep/er"],
        &["move-folder", "X", "W"],
    ];
    let mut cut_short = 0;
    for change in changes {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::create_dir_all(dir.join("vault/docs/X")).unwrap();
        std::fs::write(dir.join("vault/docs/X/Hub.md"), "The text.\n").unwrap();
        for i in 0..NOTES {
            let text = format!("{i} [[Hub]] [[X/Hub]] [h](X/Hub.md)\n");
            std::fs::write(dir.join(format!("vault/docs/N{i}.md")), text).unwrap();
        }
        let before = notes(dir);
        let started = Instant::now();
        runs(dir, change);
        let takes = started.elapsed();
        let after = notes(dir);
        assert_ne!(before, after);
        runs(dir, &["undo"]);
        assert_eq!(notes(dir), before, "{change:?} undone");
        for step in 1..=25 {
            let mut child = lorewright(dir, change).spawn().unwrap();
            std::thread::sleep(takes.mul_f64(f64::from(step) / 25.0) + Duration::from_millis(1));
            let _ = child.kill();
            child.wait().unwrap();
            let left = notes(dir);
            runs(dir, &["orphans"]);
            let now = notes(dir);
            assert!(now == before || now == after, "{change:?} killed at step {step}");
            cut_short += usize::from(left != now);
            if now == after {
                runs(dir, &["undo"]);
                assert_eq!(notes(dir), before, "{change:?} undone after step {step}");
            }
        }
    }
    println!("{cut_short} of 100 were cut short halfway, and taken back");
}
