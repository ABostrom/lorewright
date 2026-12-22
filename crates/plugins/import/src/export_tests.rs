//! What Notion, LegendKeeper and Word save, in small. The Notion files are in the shape of a real
//! export; LegendKeeper's follow what tools that read real ones say of them.

use std::io::Write;
use std::path::Path;

use lorewright_plugin::{ImportCx, ImportRun, Imported};
use serde_json::{Value, json};

use super::tests::{field, folder, opts, typed_vault};
use super::*;

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// Run an importer in a vault with the fixture's traits (settlement, faction...).
fn run(by: ImportRun, source: &Path, options: &[(&str, &str)]) -> Result<Vec<Imported>, String> {
    let (root, v, s) = typed_vault(&[]);
    let options = opts(options);
    let got = by(&ImportCx::new(&v, Some(&s), source, &options, "test"));
    let _ = std::fs::remove_dir_all(root);
    got
}

fn named<'a>(got: &'a [Imported], name: &str) -> &'a Imported {
    let names: Vec<&str> = got.iter().map(|n| n.name.as_str()).collect();
    let found = got.iter().find(|n| n.name == name);
    found.unwrap_or_else(|| panic!("no '{name}' in {names:?}"))
}

const A: &str = "152bb52ee2b58053ad50ffb72303b147";
const B: &str = "152bb52ee2b580f1bc1bd5ac36d7f9e3";
const C: &str = "152bb52ee2b580179846fd78b2b60ea9";
const D: &str = "152bb52ee2b5804da922efa8c3194444";

fn notion_files() -> Vec<(String, String)> {
    let row = format!(
        "# Greyvale: the Old\n\nRuler: Aldric Vey (../People%20{A}/Aldric%20Vey%20{B}.md), Aldric Vey (https://www.notion.so/Aldric-Vey-{B}?pvs=21)\nTags: river town, north\nNotes: first\nsecond\nEmpty: \n\nMotto: not a property.\n"
    );
    let people = format!(
        "# People\n\nSee [Aldric](People%20{A}/Aldric%20Vey%20{B}.md), [Towns](Settlements%20{D}.csv) and [out](https://x.org).\n\n`[Aldric](People%20{A}/Aldric%20Vey%20{B}.md)`\n\n![crest](People%20{A}/crest%20(1).png)\n\n[plans](People%20{A}/plans.xlsx)\n\n<aside>\n💡 Mind the **gap**.\n\nTwice.\n</aside>\n"
    );
    [
        (format!("People {A}.md"), people),
        (format!("People {A}/Aldric Vey {B}.md"), "# Aldric Vey\n\nRole: a knight\n".into()),
        (format!("People {A}/crest (1).png"), "png".into()),
        (format!("People {A}/plans.xlsx"), "xlsx".into()),
        (format!("Settlements {D}.csv"), "\u{feff}Name,Ruler\r\nGreyvale: the Old,x\r\n".into()),
        (
            format!("Settlements {D}_all.csv"),
            "\u{feff}Name,Ruler,Tags,Notes,Empty\r\nGreyvale: the Old,x,y,z,\r\n\"Mill, the\",,\"a, b\",\"say \"\"hi\"\"\",\r\n".into(),
        ),
        (format!("Settlements {D}/Greyvale the Old {C}.md"), row),
        ("index.html".into(), "<html>".into()),
    ]
    .into_iter()
    .collect()
}

#[test]
fn notion_pages_databases_and_links() {
    let files = notion_files();
    let plain: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let dir = folder("notion", &plain);
    let got = run(&import_notion, &dir, &[]).unwrap();
    assert_eq!(got.len(), 4);

    let people = named(&got, "People");
    assert_eq!(
        people.body,
        format!(
            "See [[Aldric Vey|Aldric]], Towns and [out](https://x.org).\n\n`[Aldric](People%20{A}/Aldric%20Vey%20{B}.md)`\n\n![[crest (1).png]]\n\nplans\n\n> [!note]\n> 💡 Mind the **gap**.\n>\n> Twice."
        )
    );
    let from: Vec<&str> = people.pictures.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        from,
        ["crest (1).png", "plans.xlsx"],
        "what can't be kept is still named"
    );

    let aldric = named(&got, "Aldric Vey");
    assert_eq!(aldric.folder, "People");
    assert!(
        aldric.fields.is_empty(),
        "a line like a property isn't one outside a database"
    );
    assert_eq!(aldric.body, "Role: a knight");

    let town = named(&got, "Greyvale - the Old");
    assert_eq!(town.traits, ["settlement"], "the database is named after it");
    assert_eq!(town.folder, "Settlements");
    assert_eq!(field(town, "ruler"), ["[[Aldric Vey]]"]);
    assert_eq!(field(town, "tags"), ["river-town", "north"]);
    assert_eq!(field(town, "notes"), ["first second"]);
    assert_eq!(town.fields.len(), 3, "an empty property is left out");
    assert_eq!(town.body, "Motto: not a property.");

    let mill = named(&got, "Mill, the");
    assert_eq!(
        field(mill, "notes"),
        ["say \"hi\""],
        "a row with no page comes from the CSV"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn notion_zips_in_a_zip_and_the_wrong_export() {
    let files = notion_files();
    let at = |n: &str| format!("Export-d2b14fbf-86de-4508-a1b2-6515ff8d7aab/{n}");
    let files: Vec<(String, &[u8])> = files.iter().map(|(n, t)| (at(n), t.as_bytes())).collect();
    let (one, two) = files.split_at(3);
    let part = |files: &[(String, &[u8])]| {
        let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        zipped(&files)
    };
    let (one, two) = (part(one), part(two));
    let dir = folder("notion-zip", &[("web/Page.html", "<html>"), ("none/x.txt", "")]);
    let zip = dir.join("Notion.zip");
    std::fs::write(
        &zip,
        zipped(&[("Export-1-Part-1.zip", &one), ("Export-1-Part-2.zip", &two)]),
    )
    .unwrap();
    let got = run(&import_notion, &zip, &[("trait.People", "faction")]).unwrap();
    assert_eq!(got.len(), 4);
    let people = named(&got, "People");
    assert!(people.pictures[0].from.starts_with("Export-1-Part-1.zip!Export-"));
    assert_eq!(people.folder, "");
    assert_eq!(
        named(&got, "Aldric Vey").traits,
        ["faction"],
        "as the option says"
    );

    let why = |d: &str| run(&import_notion, &dir.join(d), &[]).unwrap_err();
    assert!(why("web").contains("choose Markdown & CSV"), "{}", why("web"));
    assert!(why("none").contains("no Notion pages"));
    assert!(
        run(&import_notion, &zip, &[("trail", "x")])
            .unwrap_err()
            .contains("unknown option")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn p(content: &[Value]) -> Value {
    json!({"type": "paragraph", "content": content})
}
fn t(text: &str) -> Value {
    json!({"type": "text", "text": text})
}
fn tab(name: &str, pos: &str, content: &[Value]) -> Value {
    json!({"name": name, "pos": pos, "type": "page", "content": {"type": "doc", "content": content}})
}

fn world(pages: &[Value]) -> Vec<Imported> {
    let world = json!({"version": 1, "resources": pages, "calendars": []}).to_string();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(world.as_bytes()).unwrap();
    let dir = folder("lk", &[("plain.lk", &world)]);
    std::fs::write(dir.join("world.lk"), gz.finish().unwrap()).unwrap();
    let got = run(&import_legendkeeper, &dir.join("world.lk"), &[]).unwrap();
    assert_eq!(
        got,
        run(&import_legendkeeper, &dir.join("plain.lk"), &[]).unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
    got
}

#[test]
fn legendkeeper_keeps_hidden_things_hidden() {
    let mut gm = tab("GM", "c", &[p(&[t("He lies.")])]);
    gm["isHidden"] = json!(true);
    let secret = json!({"type": "bodiedExtension", "attrs": {"extensionKey": "block-secret"}, "content": [p(&[t("A spy.")])]});
    let got = world(&[
        json!({"id": "root", "name": "World", "documents": [tab("Main", "a", &[p(&[t("Welcome to LegendKeeper!")])])]}),
        json!({"id": "vale", "parentId": "root", "name": "Vale", "pos": "a", "isHidden": true, "documents": []}),
        json!({"id": "inn", "parentId": "vale", "name": "Inn", "pos": "a", "documents": [
            tab("Main", "a", &[p(&[t("Warm.")]), secret]), gm,
        ], "properties": [
            {"type": "TEXT_FIELD", "title": "Real owner", "pos": "a", "isHidden": true, "data": {"fragment": {"content": [p(&[t("Mara")])]}}},
        ]}),
    ]);
    let names: Vec<&str> = got.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Vale", "Inn"], "LegendKeeper's own welcome is left out");
    for n in &got {
        assert_eq!(
            field(n, "publish"),
            ["false"],
            "{}: hidden, or under a hidden page",
            n.name
        );
    }
    let inn = named(&got, "Inn");
    assert_eq!(inn.folder, "Vale");
    assert_eq!(inn.fields.len(), 1, "a hidden property isn't a field");
    let screen = "> [!warning]- Behind the screen\n> ";
    let open: String = (inn.body.split("\n\n"))
        .filter(|b| !b.starts_with(screen))
        .collect();
    assert!(open.contains("Warm."));
    for hidden in ["He lies.", "A spy.", "Mara"] {
        assert!(
            inn.body.contains(hidden) && !open.contains(hidden),
            "{hidden}: {}",
            inn.body
        );
    }
}

#[test]
fn legendkeeper_pages_tabs_and_properties() {
    let vale = json!({"type": "mention", "attrs": {"id": "vale", "text": "the vale"}});
    let gone = json!({"type": "mention", "attrs": {"id": "gone", "text": "Ghost"}});
    let bold = json!({"type": "text", "text": "bold ", "marks": [{"type": "strong"}]});
    let item = |c: &[Value]| json!({"type": "listItem", "content": c});
    let inner = json!({"type": "bulletList", "content": [item(&[p(&[t("deep")])])]});
    let list =
        json!({"type": "orderedList", "content": [item(&[p(&[t("one")]), inner]), item(&[p(&[t("two")])])]});
    let odd = json!({"type": "somethingNew", "content": [p(&[t("kept")])]});
    let head = json!({"type": "heading", "attrs": {"level": 1}, "content": [t("Life")]});
    let got = world(&[
        json!({"id": "root", "name": "World", "pos": "a", "documents": [tab("Main", "a", &[p(&[t("Mine.")])])]}),
        json!({"id": "vale", "parentId": "root", "name": "Vale", "pos": "b", "documents": [
            {"name": "Map", "pos": "a", "type": "map", "content": {"pins": [{"name": "Inn"}]}},
        ]}),
        json!({"id": "folk", "parentId": "root", "name": "Factions", "pos": "c", "documents": []}),
        json!({"id": "al", "parentId": "folk", "name": "Aldric?", "pos": "a", "tags": ["the watch"], "aliases": ["Al"],
        "documents": [
            tab("Backstory", "b", &[p(&[bold, t("a*b "), vale.clone(), t(" "), gone])]),
            tab("Overview", "a", &[head, list, odd]),
        ],
        "properties": [
            {"type": "RESOURCE_LINK", "title": "Located In", "pos": "a", "data": {"items": [{"resourceId": "vale"}, {"resourceId": "gone"}]}},
            {"type": "TEXT_FIELD", "title": "Summary", "pos": "b", "data": {"fragment": {"content": [p(&[t("A knight.")])]}}},
            {"type": "IMAGE", "title": "Image", "pos": "c", "data": {"url": "https://assets.legendkeeper.com/a.png"}},
        ]}),
    ]);
    assert_eq!(named(&got, "World").body, "Mine.");
    assert!(named(&got, "Vale").body.ends_with("%%\n\n- Inn"));
    let al = named(&got, "Aldric");
    assert_eq!(al.traits, ["faction"], "the page above is named after it");
    assert_eq!(al.folder, "Factions");
    assert_eq!(field(al, "located_in"), ["[[Vale]]"]);
    assert_eq!(field(al, "summary"), ["A knight."]);
    assert_eq!(field(al, "tags"), ["the-watch"]);
    assert_eq!(field(al, "aliases"), ["Al"]);
    assert_eq!(
        al.body,
        "![](https://assets.legendkeeper.com/a.png)\n\n# Overview\n\n## Life\n\n1. one\n    - deep\n2. two\n\nkept\n\n# Backstory\n\n**bold** a\\*b [[Vale|the vale]] Ghost"
    );
    let dir = folder("lk-bad", &[("a.lk", "{\"pages\": []}"), ("b.lk", "junk")]);
    for bad in ["a.lk", "b.lk"] {
        let why = run(&import_legendkeeper, &dir.join(bad), &[]).unwrap_err();
        assert!(why.contains("Download .lk file"), "{why}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Word document with this in its body.
fn docx(body: &str) -> Vec<u8> {
    let style = |id: &str, name: &str| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/></w:style>")
    };
    let styles = format!(
        "<w:styles xmlns:w=\"w\">{}{}{}{}</w:styles>",
        style("T", "Title"),
        style("H1", "heading 1"),
        style("H2", "heading 2"),
        style("C", "toc 1")
    );
    let level = |l: usize, f: &str, t: &str| {
        format!("<w:lvl w:ilvl=\"{l}\"><w:numFmt w:val=\"{f}\"/><w:lvlText w:val=\"{t}\"/></w:lvl>")
    };
    let numbering = format!(
        "<w:numbering xmlns:w=\"w\"><w:abstractNum w:abstractNumId=\"0\">{}{}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>",
        level(0, "decimal", "%1."),
        level(1, "bullet", "•")
    );
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rel = |id: &str, k: &str, to: &str| format!("<Relationship Id=\"{id}\" Type=\"{kind}/{k}\" {to}/>");
    let rels = format!(
        "<Relationships>{}{}{}{}{}{}</Relationships>",
        rel("s", "styles", "Target=\"styles.xml\""),
        rel("n", "numbering", "Target=\"numbering.xml\""),
        rel("f", "footnotes", "Target=\"footnotes.xml\""),
        rel("i", "image", "Target=\"media/image1.png\""),
        rel("e", "image", "Target=\"media/image2.emf\""),
        rel(
            "l",
            "hyperlink",
            "Target=\"https://x.org/a\" TargetMode=\"External\""
        )
    );
    let main = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
    let types = format!("<Types><Override PartName=\"/word/document2.xml\" ContentType=\"{main}\"/></Types>");
    let notes = "<w:footnotes xmlns:w=\"w\"><w:footnote w:id=\"2\"><w:p><w:r><w:t>So they say.</w:t></w:r></w:p></w:footnote></w:footnotes>";
    let document =
        format!("<w:document xmlns:w=\"w\" xmlns:r=\"r\" xmlns:a=\"a\"><w:body>{body}</w:body></w:document>");
    zipped(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("word/document2.xml", document.as_bytes()),
        ("word/_rels/document2.xml.rels", rels.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/numbering.xml", numbering.as_bytes()),
        ("word/footnotes.xml", notes.as_bytes()),
        ("word/media/image1.png", b"png"),
        ("word/media/image2.emf", b"emf"),
    ])
}

fn para(props: &str, runs: &str) -> String {
    format!("<w:p><w:pPr>{props}</w:pPr>{runs}</w:p>")
}
fn words(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}
fn styled(style: &str, text: &str) -> String {
    para(&format!("<w:pStyle w:val=\"{style}\"/>"), &words(text))
}
fn listed(level: usize, text: &str) -> String {
    let props = format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"1\"/></w:numPr>");
    para(&props, &words(text))
}

/// Imports one document called Bible.docx, by itself.
fn word(body: &str, options: &[(&str, &str)]) -> Vec<Imported> {
    let dir = folder("word", &[]);
    let at = dir.join("Bible.docx");
    std::fs::write(&at, docx(body)).unwrap();
    let got = run(&import_word, &at, options).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    got
}

#[test]
fn word_text_lists_links_and_what_was_deleted() {
    let bold = |t: &str| format!("<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">{t}</w:t></w:r>");
    let runs = [
        bold("Old "),
        bold("town"),
        words(" with *stars*, "),
        "<w:del><w:r><w:delText>gone</w:delText></w:r></w:del><w:ins><w:r><w:t>new</w:t></w:r></w:ins>".into(),
        "<w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r>".into(),
        "<w:r><w:footnoteReference w:id=\"2\"/></w:r>".into(),
        words(" "),
        format!("<w:hyperlink r:id=\"l\">{}</w:hyperlink>", words("web")),
        words(" "),
        "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>HYPERLINK \"https://y.org\"</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>field</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>".into(),
    ]
    .concat();
    let cell = |t: &str| format!("<w:tc>{}</w:tc>", para("", &words(t)));
    let table = format!(
        "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>",
        cell("a|b"),
        cell("c"),
        cell("1"),
        cell("2")
    );
    let body = [
        styled("T", "Bible"),
        styled("C", "Contents 1"),
        para("", &runs),
        listed(0, "one"),
        listed(1, "deep"),
        para("", &words("between")),
        listed(0, "two"),
        table,
        para("", &words("1. typed")),
    ]
    .concat();
    let got = word(&body, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].name, "Bible");
    assert_eq!(
        got[0].body,
        "**Old town** with \\*stars\\*, new[^1] [web](https://x.org/a) [field](https://y.org)\n\n1. one\n    - deep\n\nbetween\n\n2. two\n\n| a\\|b | c |\n| --- | --- |\n| 1 | 2 |\n\n1\\. typed\n\n[^1]: So they say."
    );
}

#[test]
fn word_splits_at_headings_and_links_across_them() {
    let picture = |id: &str| format!("<w:r><w:drawing><a:blip r:embed=\"{id}\"/></w:drawing></w:r>");
    let body = [
        styled("T", "Bible"),
        para("", &words("Intro.")),
        styled("H1", "Settlements"),
        para("<w:pStyle w:val=\"H2\"/>", &format!("<w:bookmarkStart w:name=\"vale\"/>{}", words("Vale"))),
        para("", &format!("{}{}", picture("i"), picture("e"))),
        styled("H2", "Mill"),
        para("", &format!("By <w:hyperlink w:anchor=\"vale\">{}</w:hyperlink>, <w:hyperlink w:anchor=\"no\">{}</w:hyperlink>", words("the vale"), words("lost"))),
    ]
    .concat();
    let got = word(&body, &[("split", "2")]);
    let names: Vec<(&str, &str)> = got.iter().map(|n| (n.name.as_str(), n.folder.as_str())).collect();
    assert_eq!(
        names,
        [
            ("Bible", ""),
            ("Vale", "Bible/Settlements"),
            ("Mill", "Bible/Settlements")
        ]
    );
    assert_eq!(got[0].body, "Intro.");
    assert_eq!(got[1].traits, ["settlement"]);
    assert_eq!(got[1].body, "![[Bible image1.png]]");
    assert_eq!(got[1].pictures[0].from, "word/media/image1.png");
    assert_eq!(
        got[0].pictures[0].name, "Bible image2.emf",
        "what can't be shown is still named"
    );
    assert_eq!(got[2].body, "[[Vale|the vale]]lost");
    assert_eq!(
        word(&body, &[])[0]
            .body
            .matches("[[Bible#Vale|the vale]]")
            .count(),
        1
    );
}

#[test]
fn word_folders_and_files_that_are_not_documents() {
    let dir = folder(
        "word-dir",
        &[("Old/Tale.doc", "old"), ("New/~$Tale.docx", "lock")],
    );
    let why = run(&import_word, &dir, &[]).unwrap_err();
    assert!(why.contains("save it as one"), "{why}");
    std::fs::write(dir.join("New/Tale.docx"), docx(&para("", &words("Once.")))).unwrap();
    let got = run(&import_word, &dir, &[]).unwrap();
    assert_eq!(
        (got.len(), got[0].name.as_str(), got[0].folder.as_str()),
        (1, "Tale", "New")
    );
    assert!(run(&import_word, &dir, &[("split", "9")]).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
