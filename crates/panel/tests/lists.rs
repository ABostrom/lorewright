//! Lists, tables and trees, driven as the app would drive them.

use lorewright_core::Vault;
use lorewright_core::views::{Edit, View};
use lorewright_panel::*;

/// A hundred numbered rows in two folders, and what happened to them.
#[derive(Default)]
struct Numbers {
    chosen: Vec<String>,
    shut: bool,
    heard: Vec<String>,
    built: usize,
}

impl Numbers {
    fn count(&self) -> usize {
        if self.shut { 1 } else { 101 }
    }
}

fn key(i: usize) -> String {
    if i == 0 { "folder".into() } else { format!("n{i}") }
}

impl Panel for Numbers {
    fn view(&mut self, cx: &Cx) -> Node {
        let views = cx.saved_views().list.iter().map(|v| text(v.name.clone()));
        column([
            row(cx
                .takers()
                .iter()
                .map(|t| button(format!("to:{}", t.role), t.label(0)))),
            column(views),
            list("rows", self.count(), 20.)
                .prop("select", "many")
                .prop("selected", self.chosen.clone())
                .child(
                    Node::new("context-menu")
                        .key("menu")
                        .child(option("cut", format!("Cut {}", self.chosen.len())))
                        .child(option("no", "Never").disabled(true)),
                ),
            row([
                input("name", "").prop("live", true),
                button("cancel", "Cancel"),
                button("ok", "OK").prop("enter", true),
            ]),
        ])
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<Node> {
        self.built += range.len();
        range
            .map(|i| {
                item(key(i), [text(key(i))])
                    .when(i == 0, |r| {
                        r.prop("open", !self.shut).prop("accept", vec!["num".to_string()])
                    })
                    .when(i > 0, |r| r.prop("drag", format!("num:{i}")))
                    .when(i == 3, |r| r.prop("clicks", true))
            })
            .collect()
    }

    fn keys(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<String> {
        range.map(key).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Selected { keys, .. } => self.chosen = keys,
            Event::Folded { open, .. } => self.shut = !open,
            Event::Changed { key, value, done } => self.heard.push(format!("{key} {value:?} {done}")),
            Event::Dropped(d) => self.heard.push(format!("{} on {}", d.items.join(" "), d.key)),
            Event::Opened { row, .. } => self.heard.push(format!("open {row}")),
            Event::Clicked(c) if c.key == "ok" => cx.edit_views(Edit::Add {
                view: View {
                    name: "Kept".into(),
                    query: "x".into(),
                    state: None,
                },
                after: None,
            }),
            Event::Clicked(c) => self.heard.push(format!(
                "click {} {}{}",
                c.key,
                c.count,
                if c.middle { " middle" } else { "" }
            )),
            _ => {}
        }
    }

    fn save(&self) -> Saved {
        Saved {
            shared: Props::new()
                .with("chosen", self.chosen.clone())
                .with("built", self.built),
            own: self.heard.join("\n"),
        }
    }
}

fn open() -> Driver {
    Driver::open(|_, _| Box::new(Numbers::default()), Vault::empty(), None)
}

fn chosen(d: &Driver) -> Vec<String> {
    d.panel().save().shared.texts("chosen").to_vec()
}

fn heard(d: &Driver) -> String {
    d.panel().save().own
}

const CTRL: Mods = Mods {
    ctrl: true,
    shift: false,
    alt: false,
};
const SHIFT: Mods = Mods {
    ctrl: false,
    shift: true,
    alt: false,
};

fn held(mods: Mods) -> Click {
    Click {
        mods,
        ..Default::default()
    }
}

#[test]
fn rows_are_chosen_as_in_a_file_manager() {
    let mut d = open();
    d.click("n5");
    d.click_as("n7", held(CTRL));
    assert_eq!(chosen(&d), ["n5", "n7"]);
    d.click_as("n7", held(CTRL));
    assert_eq!(chosen(&d), ["n5"]);
    // A run upwards ends on the row clicked.
    d.click_as("n3", held(SHIFT));
    assert_eq!(chosen(&d), ["n5", "n4", "n3"]);
    d.click("n9");
    assert_eq!(chosen(&d), ["n9"]);
}

#[test]
fn every_row_can_be_chosen_without_building_them() {
    let mut d = open();
    d.click("n9");
    d.choose_all("rows");
    let all = chosen(&d);
    assert_eq!((all.len(), all.last().unwrap().as_str()), (101, "n9"));
    // Three trees, a screenful of rows each.
    assert_eq!(d.panel().save().shared.number("built"), Some(150.));
}

#[test]
fn clicks_opens_folds_menus_and_drops() {
    let mut d = open();
    d.double_click("n2");
    d.double_click("n3");
    d.click_as(
        "n3",
        Click {
            middle: true,
            ..Default::default()
        },
    );
    assert_eq!(heard(&d), "open n2\nclick n3 1\nclick n3 2\nclick n3 1 middle");

    let mut d = open();
    d.choose("rows", &["n1", "n2"]);
    d.drag_onto("n2", "folder");
    d.drag_onto("n8", "folder");
    d.right_click("n1", "cut");
    assert_eq!(chosen(&d).len(), 2, "a chosen row keeps the others");
    d.right_click("n8", "cut");
    assert_eq!(chosen(&d), ["n8"]);
    assert_eq!(
        heard(&d),
        "num:1 num:2 on folder\nnum:8 on folder\nmenu Text(\"cut\") true\nmenu Text(\"cut\") true"
    );
    d.fold("folder");
    assert!(d.find("n1").is_none());
    d.fold("folder");
    assert!(d.find("n1").is_some());
}

#[test]
fn enter_presses_the_button_beside_the_box() {
    let mut d = open();
    d.typing("name", "a");
    d.enter("name", "ab");
    assert_eq!(heard(&d), "name Text(\"a\") false\nname Text(\"ab\") true");
    // The panel sees what it shared, once it has been.
    assert!(d.shows("Kept"));
    assert_eq!(d.saved_views().loaded.as_deref(), Some("Kept"));
}

#[test]
fn a_panel_knows_who_takes_a_query() {
    let mut d = open();
    assert!(d.find("to:map").is_none());
    d.set_takers(vec![Taker {
        role: "map".into(),
        takes: Takes {
            place: "on map".into(),
            about: String::new(),
            picked: true,
        },
    }]);
    assert!(d.shows("Show on map"));
}

#[test]
#[should_panic(expected = "is disabled")]
fn a_disabled_option_cannot_be_picked() {
    open().right_click("n1", "no");
}

#[test]
#[should_panic(expected = "doesn't take a file")]
fn a_drop_must_be_accepted() {
    open().drop(&["file:/tmp/a.png"], "folder");
}

#[test]
#[should_panic(expected = "doesn't answer clicks")]
fn plain_text_is_not_a_button() {
    struct Label;
    impl Panel for Label {
        fn view(&mut self, _: &Cx) -> Node {
            text("hello").key("hello")
        }
    }
    Driver::open(|_, _| Box::new(Label), Vault::empty(), None).click("hello");
}
