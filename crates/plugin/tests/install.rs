//! Installing swaps everything at once: a file of its own, because it installs for the whole
//! process.

use std::sync::atomic::{AtomicBool, Ordering};

use lorewright_core::snapshot;
use lorewright_plugin::{Info, Kind, Plugin, Plugins, Setting, SettingKind, Settings, config};

/// A plugin that adds a trait and a setting.
struct Adds(&'static str);

impl Plugin for Adds {
    fn info(&self) -> Info {
        Info {
            id: self.0,
            name: self.0,
            about: "",
            kind: Kind::Tool,
            on_by_default: false,
            experimental: false,
        }
    }
    fn types(&self) -> Vec<&'static str> {
        vec![self.0]
    }
    fn settings(&self) -> Vec<Setting> {
        vec![Setting {
            key: "word",
            label: "Word",
            help: "",
            kind: SettingKind::Text,
            default: "default",
        }]
    }
}

#[test]
fn an_install_swaps_everything_at_once() {
    static ONE: Adds = Adds("one");
    static TWO: Adds = Adds("two");
    let plugins = Plugins::new(vec![&ONE, &TWO]);
    let only = |p: &Adds| {
        let mut s = Settings::default();
        s.set(&p.info(), true);
        s
    };
    let vault = tempfile::tempdir().unwrap();
    assert!(lorewright_plugin::offers().is_none());
    assert!(plugins.install(&only(&ONE), Some(vault.path())).is_empty());

    // One thread switches plugins; the others never see one's traits with the other's settings.
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            for i in 0..500 {
                plugins.install(&only(if i % 2 == 0 { &TWO } else { &ONE }), Some(vault.path()));
            }
            done.store(true, Ordering::Release);
        });
        for _ in 0..2 {
            s.spawn(|| {
                while !done.load(Ordering::Acquire) {
                    snapshot::with(snapshot::current(), || {
                        let offers = lorewright_plugin::offers().unwrap();
                        assert_eq!(snapshot::current().types, offers.running);
                        assert!(offers.settings.keys().eq(offers.running.iter()));
                    });
                }
            });
        }
    });

    // The settings are the vault's, and a change shows at once, for a running plugin only.
    let word = |id| config::value(id, "word");
    assert_eq!((word("one").as_deref(), word("two")), (Some("default"), None));
    let schema = ONE.settings();
    config::set(vault.path(), "one", &schema, "word", "new").unwrap();
    config::set(vault.path(), "two", &schema, "word", "kept for later").unwrap();
    assert_eq!((word("one").as_deref(), word("two")), (Some("new"), None));
    plugins.install(&only(&TWO), Some(vault.path()));
    assert_eq!(
        (word("one"), word("two").as_deref()),
        (None, Some("kept for later"))
    );

    // A file that won't read is reported, and that plugin is on its defaults.
    std::fs::write(config::path(vault.path(), "two"), "word = ").unwrap();
    assert_eq!(plugins.install(&only(&TWO), Some(vault.path())).len(), 1);
    assert_eq!(word("two").as_deref(), Some("default"));
}
