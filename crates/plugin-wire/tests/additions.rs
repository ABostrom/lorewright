//! From 2.0.0 on, all of 2.x only adds to `wit/plugin.wit`, so that a plugin built for one version runs
//! on every later one. This holds the interface to that: each released version's copy is kept in
//! `kept/<version>.wit`, and everything in one must still be there as it was.
//!
//! What a plugin *offers* has a stricter rule: an interface it exports can't gain a function either,
//! because plugins already built don't have it. Add another interface.

use std::collections::BTreeMap;
use std::path::Path;

use lorewright_plugin::manifest::API;
use wit_parser::{Resolve, Type, TypeDefKind, WorldItem};

/// Everything in the interface, each as one line of text: `checks/record finding` and what it holds.
/// With it, the interfaces a plugin exports.
fn parts(name: &str, text: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let mut r = Resolve::default();
    r.push_str(name, text).unwrap_or_else(|e| panic!("{name}: {e:#}"));
    let mut all = BTreeMap::new();
    for (_, i) in r.interfaces.iter() {
        let i_name = i.name.as_deref().expect("a named interface");
        all.insert(i_name.to_string(), "interface".to_string());
        for (t_name, id) in &i.types {
            all.insert(format!("{i_name}/{t_name}"), kind(&r, &r.types[*id].kind));
        }
        for (f_name, f) in &i.functions {
            let params: Vec<_> = f
                .params
                .iter()
                .map(|p| format!("{}: {}", p.name, ty(&r, &p.ty)))
                .collect();
            let result = f.result.as_ref().map(|t| ty(&r, t)).unwrap_or_default();
            all.insert(
                format!("{i_name}/{f_name}()"),
                format!("({}) -> {result}", params.join(", ")),
            );
        }
    }
    let exports = r
        .worlds
        .iter()
        .flat_map(|(_, w)| w.exports.values())
        .filter_map(|item| match item {
            WorldItem::Interface { id, .. } => r.interfaces[*id].name.clone(),
            _ => None,
        })
        .collect();
    (all, exports)
}

/// A type where it is used: by name if it has one.
fn ty(r: &Resolve, t: &Type) -> String {
    match t {
        Type::Id(id) => match &r.types[*id].name {
            Some(name) => name.clone(),
            None => kind(r, &r.types[*id].kind),
        },
        plain => format!("{plain:?}"),
    }
}

fn kind(r: &Resolve, k: &TypeDefKind) -> String {
    let maybe = |t: &Option<Type>| t.as_ref().map(|t| ty(r, t)).unwrap_or_default();
    let list = |items: Vec<String>| items.join(", ");
    match k {
        TypeDefKind::Record(x) => {
            let fields = x.fields.iter().map(|f| format!("{}: {}", f.name, ty(r, &f.ty)));
            format!("record {{ {} }}", list(fields.collect()))
        }
        TypeDefKind::Variant(x) => {
            let cases = x.cases.iter().map(|c| format!("{}({})", c.name, maybe(&c.ty)));
            format!("variant {{ {} }}", list(cases.collect()))
        }
        TypeDefKind::Enum(x) => {
            format!(
                "enum {{ {} }}",
                list(x.cases.iter().map(|c| c.name.clone()).collect())
            )
        }
        TypeDefKind::Flags(x) => {
            format!(
                "flags {{ {} }}",
                list(x.flags.iter().map(|f| f.name.clone()).collect())
            )
        }
        TypeDefKind::Tuple(x) => format!("tuple<{}>", list(x.types.iter().map(|t| ty(r, t)).collect())),
        TypeDefKind::Option(t) => format!("option<{}>", ty(r, t)),
        TypeDefKind::List(t) => format!("list<{}>", ty(r, t)),
        TypeDefKind::Result(x) => format!("result<{}, {}>", maybe(&x.ok), maybe(&x.err)),
        TypeDefKind::Type(t) => format!("= {}", ty(r, t)),
        TypeDefKind::Resource => "resource".into(),
        TypeDefKind::Handle(h) => {
            let (how, id) = match h {
                wit_parser::Handle::Own(id) => ("own", id),
                wit_parser::Handle::Borrow(id) => ("borrow", id),
            };
            format!("{how}<{}>", ty(r, &Type::Id(*id)))
        }
        other => panic!("teach this test about {other:?}"),
    }
}

/// What in `new` would stop a plugin built for `old`.
fn breaks(old: &str, new: &str) -> Vec<String> {
    let (old, exports) = parts("old.wit", old);
    let (new, _) = parts("new.wit", new);
    let mut out: Vec<String> = old
        .iter()
        .filter_map(|(name, was)| match new.get(name) {
            None => Some(format!("{name} is gone")),
            Some(now) if now != was => Some(format!("{name} was {was} and is {now}")),
            _ => None,
        })
        .collect();
    out.extend(
        new.keys()
            .filter(|name| name.ends_with("()") && !old.contains_key(*name))
            .filter(|name| exports.iter().any(|e| name.starts_with(&format!("{e}/"))))
            .map(|name| format!("{name} is new in an interface plugins export: older ones don't have it")),
    );
    out
}

fn wit() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("wit/plugin.wit")
}

#[test]
fn nothing_released_has_changed() {
    let now = std::fs::read_to_string(wit()).unwrap();
    assert!(now.contains(&format!("package lorewright:plugin@{API};")));
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept");
    for f in std::fs::read_dir(&kept).into_iter().flatten().flatten() {
        let old = std::fs::read_to_string(f.path()).unwrap();
        let broken = breaks(&old, &now);
        assert!(
            broken.is_empty(),
            "since {}:\n{}",
            f.path().display(),
            broken.join("\n")
        );
    }
    assert!(
        API.contains('-') || kept.join(format!("{API}.wit")).is_file(),
        "{API} is a release: keep its wit/plugin.wit as {}",
        kept.join(format!("{API}.wit")).display()
    );
}

#[test]
fn additions_pass_and_changes_do_not() {
    let now = std::fs::read_to_string(wit()).unwrap();
    let with = |from: &str, to: &str| {
        assert!(now.contains(from), "{from}");
        breaks(&now, &now.replacen(from, to, 1))
    };
    // More to ask Lorewright for, and another kind of thing for a plugin to offer.
    assert!(with("catch-up: func()", "extra: func(); catch-up: func()").is_empty());
    let more = "interface themes { colours: func() -> list<string>; }\nworld everything {\n export themes;";
    assert!(with("world everything {", more).is_empty());

    for (from, to) in [
        (
            "record edit { path: string,",
            "record edit { path: string, mode: u32,",
        ),
        ("enum trust { public,", "enum trust { nobody, public,"),
        ("other(named),", "other(named), brand-new,"),
        ("blob: func(name: string)", "blob: func(name: string, size: u32)"),
        ("rows: func(query", "lines: func(query"),
        ("offered: func(", "extra: func(); offered: func("),
    ] {
        assert!(!with(from, to).is_empty(), "{from} -> {to}");
    }
}
