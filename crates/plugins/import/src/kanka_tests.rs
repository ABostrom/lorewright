//! A small made-up campaign, laid out as Kanka's export lays one out.

use std::path::Path;

use lorewright_core::{Schema, Vault};

use super::tests::{field, folder, opts};
use super::*;
use lorewright_plugin::{ImportCx, Imported};

/// An empty vault with a few traits, as `lorewright init --preset lore` gives them.
fn typed_vault() -> (std::path::PathBuf, Vault, Schema) {
    let root = folder(
        "kanka-vault",
        &[
            (
                ".types/_common.toml",
                "[fields]\ntags = { type = \"list<text>\" }\ncreated = { type = \"date\" }\n",
            ),
            (
                ".types/character.toml",
                "name = \"character\"\n[fields]\naffiliation = { type = \"list<link>\", to = [\"faction\"] }\n\
                 location = { type = \"link\", to = [\"region\", \"settlement\"] }\n\
                 living_status = { type = \"enum\", values = [\"living\", \"deceased\", \"unknown\"] }\n",
            ),
            (".types/faction.toml", "name = \"faction\"\n[fields]\n"),
            (".types/landmark.toml", "name = \"landmark\"\n[fields]\n"),
            (
                ".types/region.toml",
                "name = \"region\"\n[fields]\nsettlements = { type = \"list<link>\", to = [\"settlement\"] }\n",
            ),
            (
                ".types/settlement.toml",
                "name = \"settlement\"\n[fields]\nprovince = { type = \"link\", to = [\"region\"] }\n\
                 size = { type = \"enum\", values = [\"town\", \"city\"] }\n\
                 [relations]\nprovince = { inverse = \"region.settlements\" }\n",
            ),
        ],
    );
    let v = Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    (root, v, s)
}

const PORTRAIT: &str = "7ad162cd-86ea-32dd-a4c4-233a77b9f706";

/// Edda (11) of Saltmere (3), her brother Bram (12), a private spy of her own name (13), the family (7)
/// and a private cult (9).
fn campaign(more: &[(&str, &str)]) -> std::path::PathBuf {
    let edda = format!(
        r#"{{"id":1,"name":"Edda Vey","title":"Harbour Reeve","is_private":0,"is_personality_visible":true,
        "characterTraits":[
          {{"name":"Goals","entry":"Keep the harbour open","is_private":false,"section_id":2,"default_order":1}},
          {{"name":"Hair","entry":"Grey","is_private":false,"section_id":1,"default_order":0}}],
        "characterFamilies":[{{"family_id":1,"is_private":false}}],
        "entity":{{"id":11,"type_id":1,"name":"Edda Vey","type":"NPC","is_private":false,"status_id":1,
          "image_uuid":"{PORTRAIT}","created_at":"2025-01-02T10:00:00.000000Z",
          "entry":"<p>Born in [location:3], of [family:7|the Veys]. Watched by [character:13]. See [post:1] and [post:2].</p>",
          "entityLocations":[{{"location_id":1}}],
          "entityTags":[{{"tag_id":1}}],
          "relationships":[
            {{"target_id":12,"relation":"Brother","attitude":40,"visibility_id":1}},
            {{"target_id":7,"relation":"SECRET debt","attitude":0,"visibility_id":2}}],
          "posts":[
            {{"id":2,"name":"Plans","entry":"<p>SECRET plan</p>","visibility_id":3,"position":2}},
            {{"id":1,"name":"Rumours","entry":"<p>Talks to seals.</p>","visibility_id":1,"position":1}}],
          "entityAttributes":[
            {{"id":1,"name":"Strength","value":"12","type_id":6,"is_private":false,"default_order":1}},
            {{"id":2,"name":"True name","value":"SECRET","type_id":1,"is_private":true,"default_order":2}}],
          "assets":[{{"type_id":3,"name":"The Reeve","visibility_id":1,"metadata":[]}}]}}}}"#
    );
    let gallery = format!("gallery/{PORTRAIT}.json");
    let picture = format!("gallery/{PORTRAIT}.png");
    let mut files = vec![
        ("campaign.json", r#"{"id":1,"name":"The Salt Road"}"#),
        (
            "settings/modules.json",
            r#"{"characters":{"enabled":true,"name_plural":"People"}}"#,
        ),
        (
            "settings/custom-modules.json",
            r#"[{"id":22,"code":"ship","singular":"Ship","plural":"Ships","statuses":[{"id":90,"key":"sunk","label":"Sunk"}]}]"#,
        ),
        ("characters/edda-vey_11.json", edda.as_str()),
        (
            "characters/bram-vey_12.json",
            r#"{"id":2,"name":"Bram Vey","is_personality_visible":false,
            "characterTraits":[{"name":"Fears","entry":"SECRET water","is_private":false,"section_id":2}],
            "organisationMemberships":[{"organisation_id":2,"role":"Drowner","is_private":0,"status_id":0}],
            "entity":{"id":12,"type_id":1,"name":"Bram Vey","is_private":false,"status_id":3}}"#,
        ),
        (
            "characters/edda-vey_13.json",
            r#"{"id":3,"name":"Edda Vey","is_private":1,
            "characterFamilies":[{"family_id":1,"is_private":false}],
            "entity":{"id":13,"type_id":1,"name":"Edda Vey","is_private":true}}"#,
        ),
        (
            "families/house-vey_7.json",
            r#"{"id":1,"name":"House Vey","entity":{"id":7,"type_id":2,"name":"House Vey","is_private":false}}"#,
        ),
        (
            "organisations/the-undertow_9.json",
            r#"{"id":2,"name":"The Undertow","is_private":1,"entity":{"id":9,"type_id":4,"name":"The Undertow","is_private":true}}"#,
        ),
        (
            "locations/saltmere_3.json",
            r#"{"id":1,"name":"Saltmere","entity":{"id":3,"type_id":3,"parent_id":2,"name":"Saltmere","type":"Port Town","is_private":false}}"#,
        ),
        (
            "locations/hollin_2.json",
            r#"{"id":4,"name":"Hollin","entity":{"id":2,"type_id":3,"name":"Hollin","type":"Kingdom","is_private":false}}"#,
        ),
        (
            "tags/main-cast_10.json",
            r#"{"id":1,"name":"Main Cast","entity":{"id":10,"type_id":12,"name":"Main Cast","is_private":false}}"#,
        ),
        (
            "ships_22/the-grey-gull_24.json",
            r#"{"entity":{"id":24,"type_id":22,"name":"The Grey: Gull?","is_private":false,"status_id":90,"entry":"<p>A cutter.</p>"}}"#,
        ),
        (gallery.as_str(), r#"{"name":"portrait"}"#),
        (picture.as_str(), "not really a picture"),
    ];
    files.extend(more);
    folder("kanka", &files)
}

fn read(source: &Path, options: &[(&str, &str)]) -> Vec<Imported> {
    let (_root, v, s) = typed_vault();
    let options = opts(options);
    import_kanka(&ImportCx::new(&v, Some(&s), source, &options, "kanka")).unwrap()
}

fn note<'a>(notes: &'a [Imported], name: &str) -> &'a Imported {
    let names: Vec<&str> = notes.iter().map(|n| n.name.as_str()).collect();
    notes
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("no {name} in {names:?}"))
}

/// The note's text for everybody, and what is behind the screen.
fn halves(n: &Imported) -> (&str, &str) {
    n.body.split_once("## Behind the screen").unwrap_or((&n.body, ""))
}

#[test]
fn an_entry_becomes_a_note_with_fields_links_and_its_picture() {
    let notes = read(&campaign(&[]), &[]);
    let edda = note(&notes, "Edda Vey");
    assert_eq!(edda.traits, ["character"]);
    assert_eq!(edda.folder, "People", "the campaign's own name for the kind");
    assert_eq!(field(edda, "location"), ["[[Saltmere]]"]);
    assert_eq!(field(edda, "living_status"), ["living"]);
    assert_eq!(field(edda, "tags"), ["main-cast"]);
    assert_eq!(field(edda, "aliases"), ["The Reeve"]);
    assert_eq!(field(edda, "created"), ["2025-01-02"]);
    let (open, _) = halves(edda);
    assert!(open.starts_with("![[Edda Vey.png]]\n\nBorn in [[Saltmere]], of [[House Vey|the Veys]]."));
    assert!(open.contains("[[Edda Vey#Rumours|Rumours]]"), "{open}");
    assert!(open.contains("- **Title:** Harbour Reeve"));
    assert!(open.contains("- **Brother:** [[Bram Vey]] (attitude 40)"));
    assert!(open.contains("## Appearance\n\n- **Hair:** Grey"));
    assert!(open.contains("## Rumours\n\nTalks to seals."));
    assert!(open.contains("- **Strength:** 12"));
    let from = format!("gallery/{PORTRAIT}.png");
    assert_eq!(
        (edda.pictures[0].from.as_str(), edda.pictures[0].name.as_str()),
        (from.as_str(), "Edda Vey.png")
    );

    assert_eq!(note(&notes, "Saltmere").traits, ["settlement"], "a port town");
    assert_eq!(field(note(&notes, "Saltmere"), "province"), ["[[Hollin]]"]);
    assert_eq!(
        field(note(&notes, "Hollin"), "settlements"),
        ["[[Saltmere]]"],
        "both ways"
    );
    assert!(
        notes.iter().all(|n| n.name != "Main Cast"),
        "a bare tag is no note"
    );
}

#[test]
fn what_kanka_hides_stays_hidden() {
    let notes = read(&campaign(&[]), &[]);
    for n in &notes {
        let private = n.fields.iter().any(|(k, v)| k == "publish" && v == &["false"]);
        let (open, _) = halves(n);
        assert!(private || !open.contains("SECRET"), "{}: {open}", n.name);
        for hidden in ["Undertow", "Edda Vey (Character)"] {
            let fields = format!("{:?}", n.fields);
            assert!(
                private || !open.contains(hidden) && !fields.contains(hidden),
                "{} names {hidden}",
                n.name
            );
        }
    }
    let (open, secret) = halves(note(&notes, "Edda Vey"));
    assert!(open.contains("Watched by (hidden)."), "{open}");
    assert!(
        open.contains("and (hidden)."),
        "a hidden post's name isn't given away: {open}"
    );
    assert!(
        secret.contains("**Hidden in the text:** [[Edda Vey (Character)|Edda Vey]]"),
        "{secret}"
    );
    assert!(secret.contains("### Plans\n\nSECRET plan"));
    assert!(secret.contains("- **SECRET debt:** [[House Vey]]"));
    assert!(secret.contains("- **True name:** SECRET"));
    let (_, bram) = halves(note(&notes, "Bram Vey"));
    assert!(bram.contains("- **Drowner:** [[The Undertow]]"));
    assert!(
        bram.contains("### Personality\n\n- **Fears:** SECRET water"),
        "personality switched off"
    );
    assert_eq!(field(note(&notes, "The Undertow"), "publish"), ["false"]);
    assert_eq!(field(note(&notes, "Edda Vey (Character)"), "publish"), ["false"]);
}

#[test]
fn a_campaigns_own_kinds_come_too_and_options_say_what_they_are() {
    let source = campaign(&[]);
    let notes = read(&source, &[]);
    let ship = note(&notes, "The Grey- Gull");
    assert_eq!(
        (ship.folder.as_str(), ship.traits.len()),
        ("Ships", 0),
        "no such trait here"
    );
    assert_eq!(field(ship, "aliases"), ["The Grey: Gull?"]);
    assert_eq!(ship.body, "A cutter.\n\n## Details\n\n- **Status:** Sunk\n");
    let notes = read(
        &source,
        &[("ship", "landmark"), ("flat", "yes"), ("unpublished", "yes")],
    );
    let ship = note(&notes, "The Grey- Gull");
    assert_eq!(
        (ship.folder.as_str(), &ship.traits[..]),
        ("", &["landmark".to_string()][..])
    );
    assert_eq!(field(ship, "publish"), ["false"]);
}

#[test]
fn an_older_export_reads_as_well() {
    let source = folder(
        "kanka-old",
        &[
            ("campaign.json", r#"{"name":"Old","entry":"<p>About it.</p>"}"#),
            (
                "characters/tobin.json",
                r#"{"id":5,"name":"Tobin","entry":"<p>A smith.</p>","is_dead":1,"location_id":8,"is_private":0,
                "entity":{"id":50,"name":"Tobin","image_path":"w/1/tobin.jpg",
                "posts":[{"id":1,"name":"Aside","entry":"SECRET","visibility":"admin"}]}}"#,
            ),
            (
                "locations/ash.json",
                r#"{"id":8,"name":"Ash","type":"Village","entity":{"id":51,"name":"Ash","type":"Village"}}"#,
            ),
            ("w/1/tobin.jpg", "picture"),
        ],
    );
    let notes = read(&source, &[]);
    let tobin = note(&notes, "Tobin");
    let (open, secret) = halves(tobin);
    assert!(open.starts_with("![[Tobin.jpg]]\n\nA smith."), "{open}");
    assert!(!open.contains("SECRET") && secret.contains("### Aside\n\nSECRET"));
    assert_eq!(field(tobin, "location"), ["[[Ash]]"]);
    assert_eq!(note(&notes, "Old").body, "About it.\n");
}

#[test]
fn other_files_are_told_apart() {
    let (_root, v, s) = typed_vault();
    let options = opts(&[]);
    let refused = |files: &[(&str, &str)]| {
        let source = folder("kanka-not", files);
        import_kanka(&ImportCx::new(&v, Some(&s), &source, &options, "kanka")).unwrap_err()
    };
    let markdown = refused(&[("campaign.md", "# It"), ("characters/a.md", "A")]);
    assert!(markdown.contains("again as JSON"), "{markdown}");
    let other = refused(&[("notes.txt", "hello")]);
    assert!(other.contains("no campaign.json"), "{other}");
    let broken = refused(&[("campaign.json", "{}"), ("characters/a_1.json", "{\"id\":")]);
    assert!(broken.contains("characters/a_1.json"), "{broken}");
}
