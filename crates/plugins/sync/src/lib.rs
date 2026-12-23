//! Lorewright's git and sync engine (`lorewright-sync`), offered to the other plugins as the contracts
//! `lorewright.sync` and `lorewright.history` ([`SYNC`]), and `lorewright.repo` ([`REPO`]). It is always
//! built in, never a package, because it runs the user's git; Publish and Note history are ordinary plugins over it, and any other may take
//! their place.
//!
//! The publish gates (`publish.before`, `publish.done`) are declared here too, beside the code that
//! fires them, so they hold whichever panel does the publishing.

use std::path::PathBuf;

use lorewright_core::hook::Kind as HookKind;
use lorewright_plugin::contract::{Contract, Seat};
use lorewright_plugin::{Info, Kind, Plugin, Point, Trust};
use lorewright_sync::{BEFORE, DONE, history, live, repo, round, settings};
use lorewright_sync_api::{self as api, All, Commit, Commits, Files, Repository, Text, file_of};

pub struct Sync;

pub static SYNC: Sync = Sync;

/// Old versions and changed files are for someone who may see everything.
fn read(seat: &Seat) -> Result<(), String> {
    if seat.reader == Trust::Full {
        Ok(())
    } else {
        Err("The vault's history is only for someone who may see all of it.".into())
    }
}

/// The root of the repository the vault documents. Its files are no reader's business but the author's.
fn code(seat: &Seat) -> Result<PathBuf, String> {
    if seat.reader != Trust::Full {
        return Err("The code repository is only for someone who may see all of the vault.".into());
    }
    repo::root(&seat.vault.root)
}

/// `what` changes something, so it isn't done on a dry run.
fn change(seat: &Seat, what: &str) -> Result<(), String> {
    read(seat)?;
    if seat.dry_run {
        return Err(format!("This is a dry run, so nothing was {what}."));
    }
    Ok(())
}

impl Plugin for Sync {
    fn info(&self) -> Info {
        Info::new(
            "sync",
            "Git and sync",
            "Keeps the vault in step with its git remote, for Publish, Note history and any plugin like them (uses your own git)",
            Kind::Tool,
        )
    }

    fn points(&self) -> Vec<Point> {
        vec![
            // A wrong yes can't be taken back once pushed: a gate that breaks refuses.
            Point::new(
                BEFORE,
                HookKind::Gate,
                "before publish or sync pushes: refuse with a reason",
            )
            .refusing(),
            Point::new(DONE, HookKind::Event, "after publish or sync pushed"),
        ]
    }

    fn contracts(&self) -> Vec<Contract> {
        let sync = Contract::new(
            api::SYNC,
            "1.1",
            "Publishes the vault, and brings in changes made elsewhere",
        )
        .answer(&api::LOOK, |seat, ask| {
            read(seat)?;
            live::look(&seat.vault.root, ask.fetch)
        })
        .answer(&api::PULL, |seat, All {}| {
            change(seat, "brought in")?;
            live::pull(&seat.vault.root)
        })
        .answer(&api::PUBLISH, |seat, ask| {
            change(seat, "published")?;
            live::publish(&seat.vault.root, &ask)
        })
        .answer(&api::ROUND, |seat, ask| {
            change(seat, "synced")?;
            live::round(&seat.vault.root, ask)
        })
        .answer(&api::CONNECT, |seat, ask| {
            change(seat, "connected")?;
            live::connect(&seat.vault.root, &ask.url)
        })
        .answer(&api::SETTINGS, |seat, All {}| {
            read(seat)?;
            Ok(settings::load(&seat.vault.root))
        })
        .answer(&api::CONFIGURE, |seat, changes| {
            change(seat, "changed")?;
            live::configure(&seat.vault.root, changes)
        })
        .answer(&api::REFS, |seat, All {}| {
            read(seat)?;
            Ok(round::safety_refs(&seat.vault.root))
        })
        .answer(&api::CLASHES, |seat, All {}| {
            read(seat)?;
            live::clashes(&seat.vault.root)
        })
        .answer(&api::SETTLE, |seat, ask| {
            change(seat, "settled")?;
            live::settle(&seat.vault.root, &ask)
        });
        let past = Contract::new(api::HISTORY, "1.0", "Every saved version of a note, from git")
            .answer(&api::VERSIONS, |seat, of| {
                read(seat)?;
                history::versions(&seat.vault.root, &file_of(seat.vault, &of.note))
            })
            .answer(&api::FIND, |seat, which| {
                read(seat)?;
                let root = &seat.vault.root;
                let list = history::versions(root, &file_of(seat.vault, &which.note))?;
                history::pick(&list, root, &which.version).cloned()
            })
            .answer(&api::TEXT, |seat, at| {
                read(seat)?;
                history::text_at(&seat.vault.root, &at.commit, &at.file).map(|text| Text { text })
            })
            .answer(&api::DELETED, |seat, All {}| {
                read(seat)?;
                history::deleted(&seat.vault.root, seat.vault)
            })
            .answer(&api::SINCE, |seat, ask| {
                read(seat)?;
                history::since(&seat.vault.root, seat.vault, &ask.when)
            });
        vec![sync, past]
    }
}

/// Reads the code repository a vault documents, and nothing else: on where Git and sync is off,
/// because another tool looks after the vault's own git.
pub struct Repo;

pub static REPO: Repo = Repo;

impl Plugin for Repo {
    fn info(&self) -> Info {
        Info::new(
            "repo",
            "Code repository",
            "Tells other plugins, such as Code wiki, which files the code a vault documents has and which changed. It only reads",
            Kind::Tool,
        )
    }

    fn contracts(&self) -> Vec<Contract> {
        let code = Contract::new(
            api::REPO,
            "1.2",
            "The code repository the vault documents: its files' names, and which changed",
        )
        .answer(&api::REPOSITORY, |seat, All {}| {
            let root = code(seat)?;
            Ok(Repository {
                commit: repo::head(&root)?,
                root: root.to_string_lossy().replace('\\', "/"),
            })
        })
        .answer(&api::COMMIT, |seat, ask| {
            let sha = repo::commit(&code(seat)?, &ask.commit);
            Ok(Commit { sha })
        })
        .answer(&api::COMMITS, |seat, ask| {
            repo::commits(&code(seat)?, &ask.commits).map(|shas| Commits { shas })
        })
        .answer(&api::FILES, |seat, ask| {
            let mut folders = ask.folders;
            if !ask.folder.is_empty() {
                folders.push(ask.folder);
            }
            repo::files(&code(seat)?, &folders).map(|files| Files { files })
        })
        .answer(&api::CHANGED, |seat, ask| {
            repo::changed_since(&code(seat)?, &ask.commit, &ask.folders).map(|files| Files { files })
        });
        vec![code]
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;
    use std::sync::{Arc, Mutex};

    use lorewright_core::Vault;
    use lorewright_plugin::contract::Problem;
    use lorewright_plugin::{Plugins, Settings as Switches};
    use lorewright_sync_api::{
        At, Configure, Look, Named, Of, Publish, Round, Settings, Since, Under, Which,
    };

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(me)
            .args(args)
            .output();
        let out = out.unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// A vault with a commit published to a remote beside it.
    fn published(tmp: &Path) -> PathBuf {
        let (hub, root) = (tmp.join("hub.git"), tmp.join("vault"));
        git(
            tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Kell.md"), "A river.\n").unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            git(&root, &["config", k, v]);
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "Start"]);
        git(&root, &["remote", "add", "origin", hub.to_str().unwrap()]);
        git(&root, &["push", "-qu", "origin", "main"]);
        root
    }

    fn refused<T: std::fmt::Debug>(r: Result<T, Problem>, why: &str) {
        match r {
            Err(Problem::Failed(said)) => assert!(said.contains(why), "{said}"),
            other => panic!("{other:?}"),
        }
    }

    fn with_sync<T>(f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&SYNC, &REPO]);
        plugins.installed(&Switches::default(), None).with(f)
    }

    #[test]
    fn publishes_a_file_and_tells_whoever_listens() {
        let tmp = tempfile::tempdir().unwrap();
        let root = published(tmp.path());
        let vault = Vault::open(&root).unwrap();
        let root = vault.root.clone();
        let heard: Arc<Mutex<Vec<live::News>>> = Default::default();
        let (log, mine) = (heard.clone(), root.clone());
        live::listen(move |news| {
            if news.root == mine {
                log.lock().unwrap().push(news);
            }
        });
        let seat = Seat::new(&vault, None);
        let look = || with_sync(|| api::LOOK.ask(&seat, &Look::default())).unwrap();
        live::opened(&root);

        // Older than the opening, so nobody says it is meant to go out; then Lorewright writes it.
        let file = root.join("docs/Kell.md");
        std::fs::write(&file, "A brook.\n").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        let open = std::fs::File::options().write(true).open(&file).unwrap();
        open.set_modified(old).unwrap();
        let s = look();
        assert_eq!(s.changes.len(), 1);
        assert_eq!(
            (s.changes[0].file.as_str(), s.changes[0].fresh),
            ("docs/Kell.md", false)
        );
        live::wrote(&root, ["docs/Kell.md".to_string()]);
        assert!(look().changes[0].fresh);
        std::fs::write(root.join("docs/Left.md"), "Not yet.\n").unwrap();

        let ask = Publish {
            files: vec!["docs/Kell.md".into()],
            message: String::new(),
        };
        heard.lock().unwrap().clear();
        let done = with_sync(|| api::PUBLISH.ask(&seat, &ask)).unwrap();
        assert!(done.line.contains("Published to origin"), "{}", done.line);
        assert_eq!(
            git(&root, &["log", "-1", "--format=%s", "origin/main"]).trim(),
            "Edit Kell"
        );
        assert_eq!(look().changes.len(), 1, "the other file waits");
        let news = heard.lock().unwrap();
        assert_eq!(news[0].state.busy.as_deref(), Some("Publishing…"));
        let after = &news[1].state;
        assert!(after.busy.is_none() && after.status.as_ref().unwrap().changes.len() == 1);
        assert!(!news[1].came_in);
    }

    #[test]
    fn a_round_of_its_own_sends_what_lorewright_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let root = published(tmp.path());
        let vault = Vault::open(&root).unwrap();
        let root = vault.root.clone();
        let seat = Seat::new(&vault, None);
        live::opened(&root);
        for name in ["Mine", "Theirs"] {
            std::fs::write(root.join(format!("docs/{name}.md")), "New.\n").unwrap();
        }
        live::wrote(&root, ["docs/Mine.md".to_string()]);
        let auto = Round {
            auto: true,
            ..Round::default()
        };
        // Only what the settings allow.
        let how = with_sync(|| api::SETTINGS.ask(&seat, &All {})).unwrap();
        assert_eq!(how, Settings::default());
        let configure = |changes: Configure| with_sync(|| api::CONFIGURE.ask(&seat, &changes)).unwrap();
        let commits = |on| Configure {
            commit: Some(on),
            ..Configure::default()
        };
        configure(commits(false));
        let report = with_sync(|| api::ROUND.ask(&seat, &auto)).unwrap();
        assert_eq!((report.committed, report.pushed), (0, 0), "{report:?}");
        // What a change leaves out stays as it is, and an empty remote is none.
        let remote = |name: &str| Configure {
            remote: Some(name.into()),
            ..Configure::default()
        };
        let how = configure(remote("origin"));
        assert_eq!((how.commit, how.remote.as_deref()), (false, Some("origin")));
        assert_eq!(configure(remote("")).remote, None);
        assert_eq!(configure(commits(true)), Settings::default());
        let report = with_sync(|| api::ROUND.ask(&seat, &auto)).unwrap();
        assert_eq!((report.committed, report.pushed), (1, 1), "{report:?}");
        assert_eq!(live::state(&root).last, Some(report));
        // Sent once: the next round has nothing of its own.
        let report = with_sync(|| api::ROUND.ask(&seat, &auto)).unwrap();
        assert_eq!(report.committed, 0, "{report:?}");
    }

    #[test]
    fn has_every_version_of_a_note() {
        let tmp = tempfile::tempdir().unwrap();
        let root = published(tmp.path());
        std::fs::write(root.join("docs/Kell.md"), "A brook.\n").unwrap();
        git(&root, &["commit", "-qam", "Dry year"]);
        let vault = Vault::open(&root).unwrap();
        let seat = Seat::new(&vault, None);
        with_sync(|| {
            let note = "Kell.md".to_string();
            let all = api::VERSIONS.ask(&seat, &Of { note: note.clone() }).unwrap();
            assert_eq!(all.len(), 2);
            let version = "2".into();
            let first = api::FIND.ask(&seat, &Which { note, version }).unwrap();
            assert_eq!(first, all[1]);
            let at = At {
                commit: first.sha,
                file: first.path,
            };
            assert_eq!(api::TEXT.ask(&seat, &at).unwrap().text, "A river.\n");
            assert_eq!(api::DELETED.ask(&seat, &All {}).unwrap(), []);
            let when = "1 week ago".into();
            assert_eq!(api::SINCE.ask(&seat, &Since { when }).unwrap().len(), 1);
        });
    }

    #[test]
    fn reads_the_code_a_vault_documents() {
        let tmp = tempfile::tempdir().unwrap();
        // The wiki is a repository of its own, inside the one it documents.
        let game = tmp.path().join("game");
        let wiki = game.join("wiki");
        for (file, text) in [
            ("src/ball/Ball.cpp", "a\n"),
            ("src/ball/été.cpp", "a\n"),
            ("src/Gone.cpp", "a\n"),
            (".gitignore", "wiki/\nbuild/\n"),
            ("build/out.o", "a\n"),
            ("wiki/docs/Ball.md", "A ball.\n"),
            ("wiki/.lorewright/repo.toml", "root = \"..\"\n"),
        ] {
            let at = game.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
        git(&game, &["init", "-q", "-b", "main"]);
        git(&game, &["add", "."]);
        git(&game, &["commit", "-qm", "One"]);
        git(&game, &["tag", "one"]);
        let first = git(&game, &["rev-parse", "HEAD"]).trim().to_string();
        std::fs::write(game.join("src/ball/été.cpp"), "b\n").unwrap();
        std::fs::remove_file(game.join("src/Gone.cpp")).unwrap();
        git(&game, &["commit", "-qam", "Two"]);
        std::fs::write(game.join("src/New.cpp"), "new\n").unwrap();
        git(&wiki, &["init", "-q", "-b", "main"]);

        let vault = Vault::open(&wiki).unwrap();
        // It only reads, so a dry run is answered too.
        let seat = Seat::new(&vault, None).dry_run(true);
        with_sync(|| {
            let here = api::REPOSITORY.ask(&seat, &All {}).unwrap();
            assert!(here.root.ends_with("/game"), "{}", here.root);
            assert_eq!(here.commit, git(&game, &["rev-parse", "HEAD"]).trim());
            let commit = |name: &str| Named { commit: name.into() };
            for name in ["one", &first[..9], "HEAD~1"] {
                let found = api::COMMIT.ask(&seat, &commit(name)).unwrap();
                assert_eq!(found.sha.as_ref(), Some(&first), "{name}");
            }
            for name in ["deadbeef1", &"d".repeat(40), "", "--all", "main:src"] {
                assert_eq!(api::COMMIT.ask(&seat, &commit(name)).unwrap().sha, None, "{name}");
            }
            let changed = |name: &str| {
                let commit = name.into();
                let folders = Vec::new();
                api::CHANGED.ask(&seat, &api::Differs { commit, folders })
            };
            assert_eq!(
                changed("one").unwrap().files,
                ["src/Gone.cpp", "src/ball/été.cpp"]
            );
            refused(changed("--output=x"), "isn't a commit name");
            refused(changed("deadbeef1"), "no commit");
            let files = |folder: &str| {
                api::FILES.ask(
                    &seat,
                    &Under {
                        folder: folder.into(),
                        ..Default::default()
                    },
                )
            };
            let mut all = files("").unwrap().files;
            all.sort();
            let there = [
                ".gitignore",
                "src/New.cpp",
                "src/ball/Ball.cpp",
                "src/ball/été.cpp",
            ];
            assert_eq!(all, there);
            assert_eq!(files("src/ball/").unwrap().files.len(), 2);
            assert_eq!(files("src/*").unwrap().files, [""; 0]);
            for out in ["../x", "/etc", "src\\ball"] {
                refused(files(out), "isn't a folder inside the repository");
            }
            for reader in [Trust::Shared, Trust::Public] {
                let seat = Seat::new(&vault, None).reader(reader);
                refused(api::REPOSITORY.ask(&seat, &All {}), "see all of the vault");
                refused(api::FILES.ask(&seat, &Under::default()), "see all of the vault");
            }
        });
    }

    /// Old versions hold what was taken out since, and a dry run changes nothing.
    #[test]
    fn only_who_may_see_everything_is_answered() {
        let tmp = tempfile::tempdir().unwrap();
        let vault = Vault::open(&published(tmp.path())).unwrap();
        with_sync(|| {
            for reader in [Trust::Shared, Trust::Public] {
                let seat = Seat::new(&vault, None).reader(reader);
                let note = "Kell.md".into();
                refused(api::VERSIONS.ask(&seat, &Of { note }), "see all of it");
                refused(api::LOOK.ask(&seat, &Look::default()), "see all of it");
                refused(api::PULL.ask(&seat, &All {}), "see all of it");
            }
            let dry = Seat::new(&vault, None).dry_run(true);
            assert!(api::LOOK.ask(&dry, &Look::default()).is_ok());
            refused(api::PULL.ask(&dry, &All {}), "nothing was brought in");
            refused(
                api::PUBLISH.ask(&dry, &Publish::default()),
                "nothing was published",
            );
            refused(api::ROUND.ask(&dry, &Round::default()), "nothing was synced");
            refused(
                api::CONFIGURE.ask(&dry, &Configure::default()),
                "nothing was changed",
            );
        });
    }

    #[test]
    fn says_so_where_there_is_no_git() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Kell.md"), "A river.\n").unwrap();
        let vault = Vault::open(tmp.path()).unwrap();
        let seat = Seat::new(&vault, None);
        refused(
            with_sync(|| api::LOOK.ask(&seat, &Look::default())),
            "isn't a git repository",
        );
    }
}
