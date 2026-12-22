use std::path::Path;

use serde_json::json;

use super::*;

/// The traits Lorewright brings for a game's world.
fn traits() -> Schema {
    Schema::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../rpg-pack/types")).unwrap()
}

fn objects(v: Value) -> Vec<Object> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|o| o.as_object().unwrap().clone())
        .collect()
}

fn import(v: Value, schema: Option<&Schema>) -> Vec<Imported> {
    from_things(objects(v), &Vault::empty(), schema, None, false).unwrap()
}

fn sample() -> Vec<Imported> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/worldanvil");
    let (vault, schema, options) = (Vault::empty(), traits(), Default::default());
    import_worldanvil(&ImportCx::new(
        &vault,
        Some(&schema),
        &source,
        &options,
        "worldanvil",
    ))
    .unwrap()
}

fn note<'a>(notes: &'a [Imported], name: &str) -> &'a Imported {
    notes.iter().find(|n| n.name == name).unwrap_or_else(|| {
        panic!(
            "no {name} in {:?}",
            notes.iter().map(|n| &n.name).collect::<Vec<_>>()
        )
    })
}

fn field<'a>(n: &'a Imported, k: &str) -> Vec<&'a str> {
    let of = n.fields.iter().filter(|(f, _)| f == k);
    of.flat_map(|(_, v)| v).map(String::as_str).collect()
}

/// One text, as Markdown, and what was hidden from it.
fn convert(text: &str) -> (String, Vec<String>) {
    let world = World::default();
    let mut to = Converter::new(&world);
    (to.text(text, 1), to.hidden)
}

#[test]
fn an_export_becomes_linked_notes() {
    let notes = sample();
    assert_eq!(notes.len(), 13);

    let tern = note(&notes, "Tern's Rest");
    assert_eq!(tern.traits, ["settlement"]);
    assert_eq!(tern.folder, "Places/The North - Cold Lands");
    assert_eq!(field(tern, "province"), ["[[The Vale]]"]);
    assert_eq!(field(tern, "size"), ["village"]);
    assert_eq!(field(tern, "leadership"), ["[[Mara Voss]]"]);
    assert_eq!(field(tern, "population"), ["About 300"]);
    assert_eq!(field(tern, "tags"), ["harbour", "cold-coast"]);
    assert_eq!(field(tern, "aliases"), ["Ternhold", "The Rest"]);
    assert_eq!(field(tern, "created"), ["2024-03-01"]);
    assert!(field(tern, "publish").is_empty());
    let body = &tern.body;
    assert!(
        body.contains("The road from [[The Vale|the Vale]] ends at the **sea gate**."),
        "{body}"
    );
    assert!(body.contains("## Arrival\n"), "{body}");
    assert!(body.contains("- Nets\n  - Mended ones\n- Salt [sic]\n"), "{body}");
    assert!(body.contains("> No tide takes us.\n>\n> — Mara Voss\n"), "{body}");
    assert!(body.contains("| Low | [[Mara Voss]] |"), "{body}");
    assert!(body.contains("- **Demonym:** Terner\n"), "{body}");
    assert_eq!(
        body.matches("tern%20%281%29.webp)").count(),
        1,
        "the cover the text shows: {body}"
    );

    let mara = note(&notes, "Mara Voss");
    assert_eq!(field(mara, "race"), ["[[Human]]"]);
    assert_eq!(field(mara, "affiliation"), ["[[The Order]]"]);
    assert_eq!(field(mara, "location"), ["[[Tern's Rest]]"]);

    let shuts = note(&notes, "The Gate Shuts");
    assert_eq!(field(shuts, "date"), ["1204"]);
    assert_eq!(field(shuts, "participants"), ["[[Mara Voss]]"]);
    assert!(shuts.body.contains("month 3, day 12"), "{}", shuts.body);
}

#[test]
fn links_the_vault_keeps_both_ways_are_given_both_ways() {
    let notes = sample();
    assert_eq!(
        field(note(&notes, "The Vale"), "settlements"),
        ["[[Tern's Rest]]"]
    );
    assert_eq!(field(note(&notes, "Old Voss"), "children"), ["[[Mara Voss]]"]);
    // World Anvil's rank is a title here, and shares its name with a war.
    assert_eq!(field(note(&notes, "Mara Voss"), "titles"), ["[[Warden (title)]]"]);
    assert_eq!(
        field(note(&notes, "Warden (title)"), "holders"),
        ["[[Mara Voss]]"]
    );
}

#[test]
fn a_link_the_other_side_has_no_room_for_is_kept_in_the_text() {
    let s = Schema::from_texts([
        "name = \"character\"\n[fields]\nparents = { type = \"list<link>\", to = [\"character\"] }\nchild = { type = \"link\", to = [\"character\"] }\n[relations]\nparents = { inverse = \"character.child\" }\n",
    ])
    .unwrap();
    let person = |id: &str, parent: Value| json!({"id": id, "title": id, "templateType": "person", "state": "public", "parentBiological1": parent});
    let old = json!({"id": "old", "title": "old"});
    let notes = import(
        json!([
            person("a", old.clone()),
            person("b", old),
            person("old", Value::Null)
        ]),
        Some(&s),
    );
    assert_eq!(field(note(&notes, "old"), "child"), ["[[a]]"]);
    assert_eq!(field(note(&notes, "a"), "parents"), ["[[old]]"]);
    assert!(field(note(&notes, "b"), "parents").is_empty());
    assert!(note(&notes, "b").body.contains("- **Parents:** [[old]]"));
}

#[test]
fn what_only_the_author_saw_is_hidden() {
    let notes = sample();
    for name in ["Old Voss", "Tide Lamp", "The ending (secret)"] {
        assert_eq!(field(note(&notes, name), "publish"), ["false"], "{name}");
    }
    let tern = note(&notes, "Tern's Rest");
    let (open, hidden) = tern.body.split_once("## Behind the screen\n").unwrap();
    for secret in [
        "drowned bell",
        "**false**",
        "rewrite this",
        "They know",
        "Draft two",
        "Maybe it sinks",
    ] {
        assert!(!open.contains(secret), "{secret} in {open}");
        assert!(hidden.contains(secret), "{secret} not in {hidden}");
    }
    let mara = &note(&notes, "Mara Voss").body;
    assert!(
        mara.split_once("## Behind the screen\n")
            .unwrap()
            .1
            .contains("She swore")
    );

    // Kept to a group of subscribers, or not saying it is public.
    let a = json!({"id": "1", "title": "A", "templateType": "article", "state": "public", "subscribergroups": [{"id": "g"}]});
    let b = json!({"id": "2", "title": "B", "templateType": "article"});
    for n in import(json!([a, b]), Some(&traits())) {
        assert_eq!(field(&n, "publish"), ["false"], "{}", n.name);
    }
}

#[test]
fn hidden_parts_are_lifted_out_wherever_they_are() {
    for text in [
        "a [subcontainer:1]SECRET[/subcontainer] b",
        "a [b][subcontainer:1]x[/b] SECRET[/subcontainer]",
        "a [subcontainer:1] SECRET",
        "[ul][li]a [subcontainer:1]SECRET[/subcontainer][/li][/ul]",
        "[table][tr][td][subcontainer:1]SECRET[/subcontainer][/td][/tr][/table]",
        "[spoiler]a [SUBCONTAINER:1]SECRET[/SUBCONTAINER]|b[/spoiler]",
        "a /* SECRET */ b",
        "[subcontainer:1][subcontainer:2]x[/subcontainer]SECRET[/subcontainer]",
    ] {
        let (open, hidden) = convert(text);
        assert!(!open.contains("SECRET"), "{text}: {open}");
        assert!(hidden.concat().contains("SECRET"), "{text}: {hidden:?}");
    }
    let deep = format!("{}[subcontainer:1]SECRET[/subcontainer]", "[b]".repeat(500));
    let (open, hidden) = convert(&deep);
    assert!(!open.contains("SECRET") && hidden.concat().contains("SECRET"));
}

#[test]
fn nothing_hidden_can_end_its_section_or_open_a_comment() {
    let (_, hidden) =
        convert("[subcontainer:1]# One\n## Two\nThree\n---\nFour\n===\n[h1]Five[/h1][/subcontainer]");
    let md = hidden.concat();
    let levels = md
        .lines()
        .filter(|l| l.starts_with('#'))
        .map(|l| l.len() - l.trim_start_matches('#').len());
    assert!(levels.min() >= Some(3), "{md}");
    assert!(!md.lines().any(|l| matches!(l.trim(), "---" | "===")), "{md}");
    // A stray fence or comment mark would swallow the heading that hides what follows.
    let (open, _) = convert("```\nx %% y\n~~~");
    assert!(
        !open.contains("```") && !open.contains("%%") && !open.contains("~~~"),
        "{open}"
    );
}

#[test]
fn bbcode_reads_as_markdown() {
    for (bb, md) in [
        ("[p]One[/p]\n[p]Two[br]three[/p]", "One\n\nTwo\nthree"),
        ("[b]a[/b] [i]b[/i] [s]c[/s] [u]d[/u]", "**a** *b* ~~c~~ <u>d</u>"),
        ("[b]one\n\ntwo[/b]", "**one**\n\n**two**"),
        ("[h2|x]Title[/h2]text", "### Title\n\ntext"),
        (
            "[ol][li]a[ul][li]b[/li][/ul][/li][li]c[/li][/ol]",
            "1. a\n\n   - b\n1. c",
        ),
        ("[list][*]a\n[*]b[/list]", "- a\n- b"),
        ("[url:https://a.b/c d]x[/url]", "x"),
        ("[url:https://a.b/(c)|tab]x[/url]", "[x](https://a.b/%28c%29)"),
        ("[url:javascript:alert(1)]x[/url]", "x"),
        ("[spoiler]in|Open me[/spoiler]", "> [!note]- Open me\n> in"),
        ("[quote]Said @[A|b](person:zz)[/quote]", "> Said A b"),
        ("--Height::Tall--", "- **Height:** Tall"),
        ("[noparse][b]x[/b][/noparse]", "[b]x[/b]"),
        ("[code]a [b] `x`[/code]", "```\na [b] `x`\n```"),
        ("[roll:3d10] [redacted:3] [toc]", "3d10 ███"),
        ("[sic] [Name] a[1]", "[sic] [Name] a[1]"),
        ("[/b]x[i", "x[i"),
        ("[tooltip:more]word[/tooltip]", "word (more)"),
        (
            "[table][tr][td]a|b[/td][td]c\nd[/td][/tr][tr][td]e[/td][/tr][/table]",
            "|  |  |\n| --- | --- |\n| a\\|b | c<br>d |\n| e |  |",
        ),
    ] {
        assert_eq!(convert(bb).0, md, "{bb}");
    }
}

#[test]
fn the_older_export_is_read_too() {
    let old = json!([{
        "id": 12, "title": "Keep", "template": "landmark", "state": "public", "content": "Old walls.",
        "sections": {"history": {"content": "Built in haste, and finished in fear, by people who had seen what came over the hill the year before."}},
        "relations": {"organization": {"items": {"id": 13, "title": "Watch", "relationshipType": "article"}},
                      "people": {"items": [{"id": 99, "title": "Nobody", "relationshipType": "article"}]}}
    }, {"id": 13, "title": "Watch", "template": "organization", "state": "public"}]);
    let notes = import(old, Some(&traits()));
    let keep = note(&notes, "Keep");
    assert_eq!(keep.traits, ["landmark"]);
    assert_eq!(field(keep, "controlled_by"), ["[[Watch]]"]);
    assert!(
        keep.body.contains("## History\n\nBuilt in haste"),
        "{}",
        keep.body
    );
    assert!(keep.body.contains("- **People:** Nobody"), "{}", keep.body);
}

#[test]
fn types_tell_places_and_powers_apart() {
    let s = traits();
    let one = |template: &str, type_: &str| {
        let a =
            json!([{"id": "1", "title": "X", "templateType": template, "type": {"id": "t", "title": type_}}]);
        let n = import(a, Some(&s)).remove(0);
        let says: Vec<String> = ["kind", "scale", "size"]
            .iter()
            .flat_map(|k| field(&n, k))
            .map(str::to_string)
            .collect();
        format!("{} {}", n.traits[0], says.join(" ")).trim().to_string()
    };
    for (template, type_, is) in [
        ("location", "Forest, Boreal (Coniferous)", "feature forest"),
        ("location", "River", "waterway river"),
        ("location", "Mountain Range", "range range"),
        ("location", "Continent", "continent"),
        ("location", "Plane of Existence", "realm"),
        ("location", "Plain", "feature plains"),
        ("location", "Territory", "region"),
        ("settlement", "Metropolis", "settlement great-city"),
        ("settlement", "Slum", "settlement"),
        ("organization", "Geopolitical, Empire", "faction nation"),
        ("organization", "Geopolitical, City-state", "faction"),
        ("organization", "Geopolitical, Great house", "house"),
        ("organization", "Guild, Thieves", "faction guild"),
        ("nothing-known", "", "essay"),
    ] {
        assert_eq!(one(template, type_), is, "{template} {type_}");
    }
}

#[test]
fn a_vault_without_the_traits_still_gets_the_notes() {
    let s = Schema::from_texts(["name = \"settlement\"\n"]).unwrap();
    let a =
        json!([{"id": "1", "title": "Lamp", "templateType": "item", "state": "public", "weight": "2 lb"}]);
    let lamp = import(a.clone(), Some(&s)).remove(0);
    assert!(lamp.traits.is_empty());
    assert!(lamp.body.contains("- **Weight:** 2 lb"));
    let lamp = from_things(
        objects(a.clone()),
        &Vault::empty(),
        Some(&s),
        Some("settlement"),
        false,
    )
    .unwrap();
    assert_eq!(lamp[0].traits, ["settlement"]);
    assert_eq!(import(a, None)[0].traits, ["item"]);
    assert!(from_things(Vec::new(), &Vault::empty(), None, None, false).is_err());
}

#[test]
fn names_are_fit_for_files_and_one_of_a_kind() {
    for (title, name) in [
        ("Act I: Dawn", "Act I - Dawn"),
        ("AC/DC", "AC-DC"),
        ("What?", "What"),
        ("...", "Untitled"),
        ("CON", "The CON"),
        ("[Old] “Tom”", "(Old) 'Tom'"),
    ] {
        assert_eq!(clean(title), name);
    }
    assert_eq!(clean(&"é".repeat(300)).len(), 150);
    let a = |id: &str, t: &str| json!({"id": id, "title": "Ash", "templateType": t});
    let notes = import(
        json!([
            a("1", "person"),
            a("2", "person"),
            a("3", "item"),
            a("4", "person")
        ]),
        None,
    );
    let names: Vec<&str> = notes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Ash", "Ash (person)", "Ash (item)", "Ash (2)"]);
}
