//! The whole engine against a stand-in for GitHub: first download, offline reading, updates,
//! and an update that fails halfway.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use lorewright_mobile::{GitHub, Phone};
use serde_json::{Value, json};
use tiny_http::{Response, Server};

#[derive(Default)]
struct Repo {
    commit: String,
    files: BTreeMap<String, String>,
    /// A file whose download fails.
    broken: Option<String>,
    asked: Vec<String>,
}

type Shared = Arc<Mutex<Repo>>;

fn sha(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:040x}", h.finish())
}

fn github(repo: &Shared) -> GitHub {
    let server = Server::http("127.0.0.1:0").unwrap();
    let at = format!("http://{}", server.server_addr());
    let repo = repo.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let mut r = repo.lock().unwrap();
            let url = req.url().replace("%20", " ").replace("%27", "'");
            let body = if url == "/repos/ada/world/commits/HEAD" {
                Some(r.commit.clone())
            } else if url.starts_with("/repos/ada/world/git/trees/") {
                let tree: Vec<Value> = r
                    .files
                    .iter()
                    .map(|(p, t)| json!({ "path": p, "type": "blob", "mode": "100644", "sha": sha(t) }))
                    .collect();
                Some(json!({ "tree": tree, "truncated": false }).to_string())
            } else if let Some(path) = url.strip_prefix(&format!("/ada/world/{}/", r.commit)) {
                let path = path.to_string();
                r.asked.push(path.clone());
                r.files
                    .get(&path)
                    .filter(|_| r.broken.as_ref() != Some(&path))
                    .cloned()
            } else {
                None
            };
            drop(r);
            let _ = match body {
                Some(b) => req.respond(Response::from_string(b)),
                None => req.respond(Response::from_string("").with_status_code(404)),
            };
        }
    });
    GitHub::at(&at, &at)
}

fn world() -> Shared {
    let mut r = Repo {
        commit: "a".repeat(40),
        ..Default::default()
    };
    for (path, text) in [
        (
            "docs/Greyvale.md",
            "---\ncomponents: [settlement]\nruler: \"[[Edda Vane|Edda]]\"\naliases: [The Vale]\n---\n# Greyvale\nA town by the [[River Ash]], ruled by [[Edda Vane]].\n\n![[vale map.png]]\n",
        ),
        (
            "docs/People/Edda Vane.md",
            "---\ncomponents: [character]\n---\nShe holds the Lark's Seat.\n",
        ),
        (
            "docs/Loose.md",
            "Nothing much.\n```dataview\nLIST ruler\nWHERE ruler\n```\n",
        ),
        ("images/vale map.png", "pixels"),
        ("README.md", "Not a note of the vault."),
        ("docs/.hidden/Secret.md", "Hidden."),
        ("docs/../../escape.md", "Out of the folder."),
    ] {
        r.files.insert(path.into(), text.into());
    }
    Arc::new(Mutex::new(r))
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect()
}

#[test]
fn download_read_and_search() {
    let dir = tempfile::tempdir().unwrap();
    let repo = world();
    let phone = Phone::new(dir.path(), github(&repo));
    assert_eq!(phone.call("status", &Value::Null), Ok(Value::Null));
    phone
        .call("connect", &json!({ "repo": "https://github.com/ada/world" }))
        .unwrap();

    assert_eq!(phone.call("status", &Value::Null).unwrap()["notes"], 3);
    let kinds = phone.call("kinds", &Value::Null).unwrap();
    assert_eq!(
        kinds[2],
        json!({ "kind": "other", "notes": 1 }),
        "untyped notes come last"
    );

    let find = |q: &str| phone.call("search", &json!({ "query": q })).unwrap();
    assert_eq!(
        names(&find("edda")),
        ["Edda Vane", "Greyvale"],
        "names before text"
    );
    assert_eq!(names(&find("larks seat")), ["Edda Vane"]);
    let loose = phone
        .call("note", &json!({ "name": "Loose" }))
        .unwrap()
        .to_string();
    assert!(
        loose.contains("Greyvale</a>: "),
        "a Dataview query is answered: {loose}"
    );
    assert_eq!(find("the vale")[0]["line"], "Also called The Vale");
    assert_eq!(find("ruler")[0]["line"], "Ruler: Edda", "a field reads as words");
    assert_eq!(find("  "), json!([]));

    let note = phone.call("note", &json!({ "name": "the vale" })).unwrap();
    assert_eq!(note["name"], "Greyvale");
    assert_eq!(
        note["fields"][0],
        json!({ "label": "Ruler", "values": [{ "text": "Edda", "to": "Edda Vane" }] })
    );
    let html = note["html"].as_str().unwrap();
    assert!(html.contains("href=\"#/n/Edda%20Vane\""), "{html}");
    assert!(html.contains("wl-missing\">River Ash"), "{html}");
    assert!(html.contains("data-picture=\"vale%20map.png\""), "{html}");
    let edda = phone.call("note", &json!({ "name": "Edda Vane" })).unwrap();
    assert_eq!(names(&edda["from"]), ["Greyvale"]);
    assert!(phone.call("note", &json!({ "name": "River Ash" })).is_err());

    // A picture is fetched once.
    for _ in 0..2 {
        assert_eq!(phone.image("vale map.png").unwrap(), b"pixels");
    }
    let asked = &repo.lock().unwrap().asked;
    assert_eq!(asked.iter().filter(|p| p.ends_with(".png")).count(), 1);
    assert!(!asked.iter().any(|p| p.contains("..") || p.contains("README")));
}

#[test]
fn updates_fetch_only_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    let repo = world();
    let phone = Phone::new(dir.path(), github(&repo));
    phone.call("connect", &json!({ "repo": "ada/world" })).unwrap();
    let nothing = phone.call("update", &Value::Null).unwrap();
    assert_eq!(nothing, json!({ "changed": 0, "removed": 0 }));

    {
        let mut r = repo.lock().unwrap();
        r.commit = "b".repeat(40);
        r.files.insert("docs/Loose.md".into(), "Now with dragons.".into());
        r.files.remove("docs/People/Edda Vane.md");
        r.asked.clear();
    }
    let done = phone.call("update", &Value::Null).unwrap();
    assert_eq!(done, json!({ "changed": 1, "removed": 1 }));
    assert_eq!(repo.lock().unwrap().asked, ["docs/Loose.md"]);
    let found = phone.call("search", &json!({ "query": "dragons" })).unwrap();
    assert_eq!(names(&found), ["Loose"]);
    assert!(phone.call("note", &json!({ "name": "Edda Vane" })).is_err());
}

#[test]
fn a_failed_download_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let repo = world();
    let phone = Phone::new(dir.path(), github(&repo));
    phone.call("connect", &json!({ "repo": "ada/world" })).unwrap();
    {
        let mut r = repo.lock().unwrap();
        r.commit = "b".repeat(40);
        r.files.insert("docs/Loose.md".into(), "Now with dragons.".into());
        r.files.insert("docs/New.md".into(), "New.".into());
        r.broken = Some("docs/New.md".into());
    }
    assert!(phone.call("update", &Value::Null).is_err());
    assert!(phone.call("connect", &json!({ "repo": "ada/nowhere" })).is_err());
    drop(phone);

    // Opened again with no connection at all: still the first copy, whole.
    let offline = Phone::new(dir.path(), GitHub::at("http://127.0.0.1:1", "http://127.0.0.1:1"));
    assert!(offline.call("update", &Value::Null).is_err());
    assert_eq!(offline.call("status", &Value::Null).unwrap()["notes"], 3);
    let note = offline.call("note", &json!({ "name": "Loose" })).unwrap();
    assert!(note["html"].as_str().unwrap().contains("Nothing much"));
}
