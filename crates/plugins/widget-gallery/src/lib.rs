//! The widget gallery: a panel that shows every widget a 2.0 panel can use, and says what each one
//! sends. For people writing panels, and for Lorewright's own tests of how panels are drawn.
//!
//! Experimental and off by default, and it only shows with "2.0 panels" on in Settings.

use std::ops::Range;
use std::time::Duration;

use lorewright_panel::*;
use lorewright_plugin::{Info, Job, JobCx, Kind, Plugin};

pub struct WidgetGallery;

pub static WIDGET_GALLERY: WidgetGallery = WidgetGallery;

impl Plugin for WidgetGallery {
    fn info(&self) -> Info {
        Info {
            id: "widget-gallery",
            name: "Widget gallery",
            about: "a panel with every widget 2.0 panels can use, for people writing panels",
            kind: Kind::Tool,
            on_by_default: false,
            experimental: true,
        }
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        vec![Job {
            name: "count",
            about: "Counting to twenty",
            run: &count,
        }]
    }
}

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "widget-gallery.all",
        title: "Widget gallery",
        tip: "Every widget a panel can use",
        icon: "shapes",
        home: Dock::Centre,
        slots: Vec::new(),
        takes: None,
        keys: &[("ctrl-g", "next-tab"), ("n", "count")],
        was: &[],
        make: &|_, saved| Box::new(Gallery::new(saved)),
    }
}

/// Slow on purpose, so that there is something to watch and to stop.
fn count(cx: &JobCx, _: &str) -> Result<Answer, String> {
    for i in 1..=20 {
        std::thread::sleep(Duration::from_millis(150));
        cx.progress(&format!("{i} of 20"), Some(i as f32 / 20.))?;
    }
    Ok(Answer {
        line: "Counted to twenty".into(),
        json: None,
    })
}

const TABS: &[(&str, &str)] = &[
    ("text", "Text"),
    ("controls", "Controls"),
    ("lists", "Lists"),
    ("canvas", "Canvas"),
    ("over", "Over"),
    ("trouble", "Trouble"),
];

const ROWS: usize = 10_000;
const PARTS: usize = 40;

/// The rows of the tree: name, depth, and whether it folds.
const TREE: &[(&str, u32, bool)] = &[
    ("People", 0, true),
    ("Dwarves", 1, true),
    ("Edda Vey", 2, false),
    ("Orm Stonehand", 2, false),
    ("Ilsa Thorne", 1, false),
    ("Places", 0, true),
    ("Port Ardere", 1, false),
    ("Ember Peaks", 1, false),
];

struct Gallery {
    tab: String,
    /// What the panel heard last, newest first.
    heard: Vec<String>,
    on: bool,
    style: String,
    size: f64,
    colour: String,
    fruit: String,
    name: String,
    typed: String,
    added: Vec<String>,
    note: String,
    chosen: Vec<String>,
    folded: Vec<&'static str>,
    descending: bool,
    sort: String,
    filter: String,
    dialog: bool,
    popover: bool,
    job: Option<(String, Option<f32>)>,
    moved: Vec<(usize, Point)>,
    count: u32,
}

impl Gallery {
    fn new(saved: Saved) -> Self {
        let tab = saved.shared.text("tab").unwrap_or("text").to_string();
        Gallery {
            tab,
            heard: Vec::new(),
            on: true,
            style: "plain".into(),
            size: 40.,
            colour: "#e2713a".into(),
            fruit: "pear".into(),
            name: "Edda Vey".into(),
            typed: String::new(),
            added: vec!["amber".into(), "salt".into()],
            note: String::new(),
            chosen: vec!["row-2".into()],
            folded: Vec::new(),
            descending: false,
            sort: "name".into(),
            filter: String::new(),
            dialog: false,
            popover: false,
            job: None,
            moved: Vec::new(),
            count: 0,
        }
    }

    // ---- The tabs ----

    fn text(&self) -> Node {
        scroll(
            "text-scroll",
            [
                heading(1, "A heading"),
                heading(2, "A smaller one"),
                heading(3, "And a smaller one still"),
                text("Body text runs on to as many lines as it needs, however narrow the panel is dragged, and never pushes anything else out of the way."),
                text("Cut after one line, however much there is of it, with three dots where it stops so that you know there is more.").prop("lines", 1),
                row([
                    text("strong").style("strong"),
                    text("small and quiet").style("small").muted(),
                    text("mono").style("mono"),
                    text("italic").prop("italic", true),
                    text("struck out").prop("strike", true),
                    text("accent").colour("accent"),
                    text("you can select this").prop("select", true),
                ])
                .gap(12.)
                .prop("wrap", true),
                divider(),
                markdown("**Markdown**, with a link to [[Edda Vey]], one to [[Nobody Yet]] that isn't written, and a list:\n\n- the first thing\n- the second\n\n> [!note] A callout\n> with something in it."),
                divider(),
                row([
                    text("Notes:"),
                    note("Edda Vey"),
                    note("Nobody Yet").prop("make", "character"),
                    Node::new("url").prop("url", "https://example.com").prop("text", "a web page"),
                ])
                .gap(12.)
                .prop("wrap", true),
                row([
                    icon("map"),
                    icon("crown").colour("warning").prop("size", 22),
                    badge("plain"),
                    badge("new").colour("success"),
                    badge("late").colour("danger"),
                    space().width(10.).height(10.).prop("rounded", 5).background("trait:character"),
                    text("a coloured dot"),
                ]),
                row(["info", "success", "warning", "danger"].map(|level| {
                    Node::new("callout")
                        .prop("level", level)
                        .prop("title", level)
                        .child(text("Said in a box."))
                        .grow()
                }))
                .align("stretch")
                .prop("stack-under", 560),
                row([
                    Node::new("image").prop("blob", "hills").width(160.).height(80.).tip("Made by the panel"),
                    column([
                        text("Half way there").style("small"),
                        Node::new("progress").prop("part", 0.5),
                        text("Busy, for who knows how long").style("small"),
                        Node::new("progress"),
                    ])
                    .grow(),
                ])
                .gap(12.),
                card([
                    text("A card").style("strong"),
                    text("Things that belong together, on a raised surface."),
                ]),
                stack([
                    space().height(48.).background("muted").prop("rounded", 6),
                    text("in the middle of a stack").prop("at", "center"),
                    badge("pinned").colour("accent").prop("at", "top-right").pad(6.),
                ]),
                group("more", "A section that folds", [text("It opens where it was left.")]),
                group("shut", "One that starts folded", [text("There is not much here.")]).prop("folded", true),
            ],
        )
        .pad(12.)
        .gap(10.)
    }

    fn controls(&self) -> Node {
        let named = |label: &str, control: Node| row([text(label).muted().width(110.), control]).gap(10.);
        let styles = ["plain", "primary", "ghost", "danger", "link"];
        scroll(
            "controls-scroll",
            [
                row(styles.map(|s| button(format!("b-{s}"), s).style(s))).prop("wrap", true),
                row([
                    button("b-icon", "With an icon").icon("swords"),
                    icon_button("b-only", "trash", "Only an icon"),
                    button("b-small", "Small").small(),
                    button("b-off", "Can't be pressed").disabled(true),
                    button("b-on", "Picked").selected(self.on),
                    button("b-keys", "Has a key").prop("keys", "Ctrl G"),
                ])
                .prop("wrap", true),
                divider(),
                named("Switch", switch("switch", "On and off", self.on)),
                named(
                    "Checkbox",
                    Node::new("checkbox")
                        .key("check")
                        .prop("text", "The same one")
                        .prop("on", self.on),
                ),
                named(
                    "Choice",
                    choice(
                        "choice",
                        &self.style,
                        [
                            option("plain", "Plain"),
                            option("fancy", "Fancy"),
                            option("grand", "Grand").disabled(true),
                        ],
                    ),
                ),
                named(
                    "Select",
                    select(
                        "select",
                        &self.fruit,
                        [
                            option("apple", "Apple").prop("about", "from the hills"),
                            option("pear", "Pear"),
                            option("quince", "Quince").disabled(true),
                        ],
                    )
                    .prop("search", true),
                ),
                named(
                    "Small ones",
                    row([
                        select(
                            "small-select",
                            "pear",
                            [option("apple", "Apple"), option("pear", "Pear")],
                        )
                        .small(),
                        input("small-input", "").small(),
                        button("muted", "+ add").style("ghost").small().muted(),
                        pick_note("pick-muted", "+ note", "Choose a note")
                            .style("ghost")
                            .small()
                            .muted(),
                    ]),
                ),
                named(
                    "Slider",
                    Node::new("slider")
                        .key("slider")
                        .prop("min", 0)
                        .prop("max", 100)
                        .prop("step", 5)
                        .prop("value", self.size),
                ),
                named("", text(format!("{} of 100", self.size)).muted()),
                named(
                    "Colour",
                    Node::new("colour")
                        .key("colour")
                        .prop("value", self.colour.clone()),
                ),
                named(
                    "Note",
                    pick_note(
                        "pick",
                        match self.note.rsplit('/').next() {
                            Some("") | None => "Choose…",
                            Some(name) => name.trim_end_matches(".md"),
                        },
                        "Choose a note",
                    ),
                ),
                named(
                    "Menu",
                    menu(
                        "menu",
                        "Do something",
                        [
                            option("copy", "Copy").icon("copy").prop("keys", "Ctrl C"),
                            option("tick", "Ticked").prop("checked", true),
                            divider(),
                            menu("more-menu", "More", [option("one", "One"), option("two", "Two")]),
                            option("burn", "Burn it").prop("danger", true),
                        ],
                    ),
                ),
                divider(),
                named(
                    "Text",
                    input("name", &self.name)
                        .prop("placeholder", "A name")
                        .prop("clear", true),
                ),
                named(
                    "Live",
                    input("live", &self.typed)
                        .prop("live", true)
                        .prop("mode", "search")
                        .prop("placeholder", "Sends as you type"),
                ),
                named(
                    "",
                    text(format!("{} letters", self.typed.chars().count())).muted(),
                ),
                named(
                    "Number",
                    input("number", self.size.to_string())
                        .prop("mode", "number")
                        .when(self.size > 90., |n| n.prop("error", "Ninety is plenty")),
                ),
                named(
                    "Suggestions",
                    input("suggest", "")
                        .prop("live", true)
                        .prop("placeholder", "Try b")
                        .children(
                            ["amber", "bone", "brass", "salt"]
                                .into_iter()
                                .filter(|w| {
                                    !self.typed_suggest().is_empty() && w.contains(self.typed_suggest())
                                })
                                .map(|w| option(w, w).prop("about", "a thing")),
                        ),
                ),
                named(
                    "Add one",
                    row([
                        input("add", "")
                            .prop("enter", true)
                            .prop("placeholder", "Enter adds it")
                            .grow(),
                        button("add-it", "Add").prop("enter", true),
                    ])
                    .grow(),
                ),
                row(self.added.iter().map(|a| badge(a.clone()))).prop("wrap", true),
                input("lines", "Several lines,\nin a box that grows.").prop("mode", "lines"),
            ],
        )
        .pad(12.)
        .gap(10.)
    }

    /// What is typed in the box with suggestions, which it keeps to itself until one is taken.
    fn typed_suggest(&self) -> &str {
        &self.filter
    }

    fn lists(&self) -> Node {
        let tree = list("tree", self.shown().len(), 26.)
            .prop("rev", self.folded.len())
            .prop("select", "one");
        let rows = list("rows", ROWS, 26.)
            .prop("rev", 1)
            .prop("select", "many")
            .prop("selected", self.chosen.clone())
            .child(Node::new("context-menu").key("row-menu").children([
                option("open", format!("Open {}", self.chosen.len())),
                option("forget", "Forget").prop("danger", true),
            ]));
        let head = |value: &str, label: &str| {
            Node::new("column-head")
                .key(format!("sort-{value}"))
                .prop("value", value)
                .prop("text", label)
                .prop("sortable", true)
                .prop("resizable", true)
        };
        let table = Node::new("table")
            .key("table")
            .prop("count", PARTS)
            .prop("row-height", 26)
            .prop("rev", format!("{}{}", self.sort, self.descending))
            .prop("sort", self.sort.clone())
            .prop("descending", self.descending)
            .children([
                head("name", "Name"),
                head("kind", "Kind").width(110.),
                head("age", "Age").width(70.).prop("end", true),
            ]);
        let tiles = list("tiles", PARTS, 72.).prop("tile-width", 120).prop("rev", 1);
        Node::new("split")
            .key("halves")
            .prop("axis", "y")
            .prop("size", 300)
            .children([
                row([
                    column([text("A tree").style("strong"), tree]).grow(),
                    column([
                        text(format!("{ROWS} rows, {} chosen", self.chosen.len())).style("strong"),
                        rows,
                    ])
                    .grow(),
                    column([
                        text("Drop here").style("strong"),
                        column([text("Rows from the long list, or files").muted()])
                            .key("drop")
                            .prop("accept", vec!["row".to_string(), "file".to_string()])
                            .prop("border", "border")
                            .prop("rounded", 6)
                            .pad(12.)
                            .grow(),
                    ])
                    .width(150.),
                ])
                .align("stretch")
                .gap(12.)
                .pad(12.),
                row([
                    column([text("A table").style("strong"), table]).grow(),
                    column([text("Tiles").style("strong"), tiles]).grow(),
                ])
                .align("stretch")
                .gap(12.)
                .pad(12.),
            ])
    }

    /// The tree's rows that aren't inside a folded one.
    fn shown(&self) -> Vec<(&'static str, u32, bool)> {
        let mut under = None;
        let mut out = Vec::new();
        for (name, depth, folds) in TREE {
            if under.is_some_and(|d| *depth > d) {
                continue;
            }
            under = self.folded.contains(name).then_some(*depth);
            out.push((*name, *depth, *folds));
        }
        out
    }

    fn canvas(&self) -> Node {
        let board = canvas(
            "board",
            at(0., 0.),
            at(100., 60.),
            [
                layer("lines", self.moved.len() as u64),
                layer("dots", self.moved.len() as u64),
            ],
        )
        .prop("hover", "shapes")
        .child(pin(
            at(80., 12.),
            [card([
                text("A pin holds widgets"),
                button("pinned", "Press").small(),
            ])],
        ));
        // Rulers along its top and left, which the rest keeps clear of.
        let strip = canvas(
            "strip",
            at(0., 0.),
            at(400., 90.),
            [
                layer("bars", 1),
                layer("names", 1).prop("space", "screen"),
                layer("years", 1).prop("space", "x"),
            ],
        )
        .prop("zoom", "x")
        .prop("keep-inside", true)
        .prop("inset-left", 80)
        .prop("inset-top", 24)
        .height(130.);
        column([board, strip])
    }

    fn spot(&self, i: usize) -> Point {
        let first = [at(20., 20.), at(50., 42.), at(78., 34.)];
        let moved = self.moved.iter().rev().find(|(k, _)| *k == i);
        moved.map_or(first[i], |(_, p)| *p)
    }

    fn over(&self) -> Node {
        let mut all = vec![
            row([
                button("open-dialog", "Open a dialog"),
                button("open-popover", "Popover").icon("chevron-down"),
                button("say", "Say something"),
                button("fail", "Say it went wrong"),
            ])
            .prop("wrap", true),
            text("Right-click me for a menu")
                .key("right")
                .pad(12.)
                .prop("border", "border")
                .prop("rounded", 6)
                .child(
                    Node::new("context-menu")
                        .key("right-menu")
                        .children([option("a", "This"), option("b", "That")]),
                ),
            row([
                button("job", "Count to twenty in the background").disabled(self.job.is_some()),
                button("stop", "Stop").disabled(self.job.is_none()),
            ]),
        ];
        if let Some((line, part)) = &self.job {
            all.push(row([
                Node::new("progress").maybe("part", *part).width(200.),
                text(line.clone()).muted(),
            ]));
        }
        if self.popover {
            all.push(
                Node::new("popover")
                    .key("popover")
                    .prop("beside", "open-popover")
                    .children([
                        text("Beside its button").style("strong"),
                        switch("in-popover", "It stays open", self.on),
                    ]),
            );
        }
        if self.dialog {
            all.push(dialog(
                "dialog",
                "Name it",
                [
                    text("Enter presses the button, and Escape shuts the dialog."),
                    input("dialog-name", &self.name)
                        .prop("focus", true)
                        .prop("live", true),
                    row([
                        button("dialog-cancel", "Cancel"),
                        button("dialog-ok", "Save")
                            .style("primary")
                            .prop("enter", true)
                            .disabled(self.name.is_empty()),
                    ])
                    .prop("justify", "end"),
                ],
            ));
        }
        column(all).pad(12.).gap(12.)
    }

    fn trouble(&self) -> Node {
        column([
            text("A panel runs apart from the window, so none of these can stop Lorewright."),
            row([
                button("slow", "Take three seconds"),
                button("stuck", "Never answer").style("danger"),
                button("crash", "Crash").style("danger"),
            ])
            .prop("wrap", true),
            text(format!("Counted {} (press N)", self.count)).muted(),
        ])
        .pad(12.)
        .gap(12.)
    }
}

/// A bar of the strip, in the lane at `y`.
fn bar(from: f64, to: f64, y: f64) -> Shape {
    rect(at(from, y - 9.), at(to, y + 9.))
        .colour("accent")
        .prop("rounded", 3)
}

/// The name of one, at the start of what shows of it.
fn along(from: f64, to: f64, y: f64, name: &str) -> Shape {
    let mut l = label(at(from, y), name)
        .colour("background")
        .prop("anchor", "left")
        .prop("dx", 6);
    l.points.push(at(to, y));
    l
}

impl Panel for Gallery {
    fn view(&mut self, _: &Cx) -> Node {
        let shown = TABS.iter().map(|(value, label)| {
            let inside = match *value {
                _ if *value != self.tab => None,
                "text" => Some(self.text()),
                "controls" => Some(self.controls()),
                "lists" => Some(self.lists()),
                "canvas" => Some(self.canvas()),
                "over" => Some(self.over()),
                _ => Some(self.trouble()),
            };
            tab(*value, *label, inside)
        });
        let heard = self.heard.first().cloned().unwrap_or("Nothing heard yet".into());
        column([
            tabs("tabs", &self.tab, shown).grow(),
            divider(),
            row([
                text("Heard:").style("small").muted(),
                text(heard).style("mono").prop("lines", 1),
            ])
            .prop("pad-x", 12)
            .prop("pad-y", 4),
        ])
        .gap(0.)
    }

    fn rows(&mut self, list: &str, range: Range<usize>, _: &Cx) -> Vec<Node> {
        let ages = |i: usize| (i * 37) % 90 + 4;
        range
            .map(|i| match list {
                "tree" => {
                    let (name, depth, folds) = self.shown()[i];
                    let pic = if folds { "folder" } else { "file-text" };
                    item(
                        format!("tree-{name}"),
                        [icon(pic).colour("muted"), text(name).prop("lines", 1)],
                    )
                    .prop("depth", depth)
                    .when(folds, |n| n.prop("open", !self.folded.contains(&name)))
                }
                "table" => {
                    let i = if self.descending { PARTS - 1 - i } else { i };
                    item(
                        format!("part-{i}"),
                        [
                            text(format!("Part {i:02}")).prop("lines", 1),
                            badge(["cog", "spring", "wheel"][i % 3]),
                            text(ages(i).to_string()),
                        ],
                    )
                }
                "tiles" => item(
                    format!("tile-{i}"),
                    [column([
                        icon("gem").colour("accent"),
                        text(format!("Tile {i}")).style("small"),
                    ])
                    .align("center")
                    .grow()],
                )
                .prop("clicks", true)
                .prop("border", "border"),
                _ => item(
                    format!("row-{i}"),
                    [
                        text(format!("Row {i}")),
                        space().grow(),
                        text(ages(i).to_string()).muted(),
                    ],
                )
                .prop("drag", format!("row:{i}")),
            })
            .collect()
    }

    fn keys(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<String> {
        match list {
            // No need to build ten thousand rows to name them.
            "rows" => range.map(|i| format!("row-{i}")).collect(),
            _ => self.rows(list, range, cx).into_iter().map(|r| r.key).collect(),
        }
    }

    fn layer(&mut self, _: &str, layer: &str, _: &Cx) -> Vec<Shape> {
        let spots: Vec<Point> = (0..3).map(|i| self.spot(i)).collect();
        match layer {
            "lines" => vec![
                line(spots, 2.)
                    .colour("muted")
                    .prop("dash", true)
                    .prop("curve", "smooth"),
            ],
            "bars" => vec![
                bar(20., 260., 12.).fill("accent"),
                bar(180., 400., 42.).fill("muted").prop("hatch", true),
                bar(300., 360., 72.).fill("accent"),
                along(20., 260., 12., "A long reign, named along its bar"),
                along(300., 360., 72., "A short one, cut to fit").prop("width", 400),
            ],
            // The rulers cover what slides under them.
            "names" => {
                let mut all = vec![rect(at(0., 0.), at(80., 1000.)).fill("background")];
                let named = ["Reigns", "Unsure", "Wars"].iter().zip([12., 42., 72.]);
                all.extend(named.map(|(n, y)| label(at(8., 24. + y), *n).prop("anchor", "left")));
                all
            }
            "years" => {
                let mut all = vec![rect(at(0., 0.), at(400., 24.)).fill("surface")];
                all.extend((0..=4).map(|i| {
                    let x = f64::from(i) * 100.;
                    let name = format!("Year {x}");
                    label(at(x, 12.), name)
                        .colour("muted")
                        .prop("anchor", "left")
                        .prop("dx", 4)
                }));
                all
            }
            _ => ["One", "Two", "Three"]
                .iter()
                .enumerate()
                .flat_map(|(i, name)| {
                    [
                        circle(spots[i], 9.)
                            .key(format!("dot-{i}"))
                            .fill("accent")
                            .prop("drag", "free")
                            .prop("hover-size", 11)
                            .tip("Drag me"),
                        circle(spots[i], 16.)
                            .colour("accent")
                            .prop("near", vec![format!("dot-{i}")])
                            .prop("only-near", true),
                        label(spots[i], *name)
                            .key(format!("dot-{i}"))
                            .prop("anchor", "left")
                            .prop("dx", 14),
                    ]
                })
                .collect(),
        }
    }

    fn blob(&mut self, _: &str, _: &Cx) -> Vec<u8> {
        const HILLS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="320" height="160" viewBox="0 0 320 160">
<rect width="320" height="160" fill="#c9b48a"/>
<path d="M0 160 L90 50 L170 160 Z M130 160 L220 70 L320 160 Z" fill="#7a5c3a"/></svg>"##;
        HILLS.into()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        if let Some(line) = said(&event) {
            self.heard.insert(0, line);
            self.heard.truncate(50);
        }
        match event {
            Event::Clicked(c) => match c.key.as_str() {
                "open-dialog" => self.dialog = true,
                "dialog-ok" => {
                    self.dialog = false;
                    cx.say(format!("Saved {}", self.name));
                }
                "dialog-cancel" => self.dialog = false,
                "open-popover" => self.popover = !self.popover,
                "say" => cx.say("Something"),
                "fail" => cx.say_error("It went wrong"),
                "slow" => std::thread::sleep(Duration::from_secs(3)),
                "stuck" => loop {
                    std::thread::sleep(Duration::from_secs(3600));
                },
                "crash" => panic!("someone pressed Crash"),
                "job" => {
                    self.job = Some(("Starting".into(), None));
                    cx.start("job", "count", &());
                }
                "stop" => cx.request(Request::Stop { key: "job".into() }),
                key => {
                    if let Some(column) = key.strip_prefix("sort-") {
                        self.descending = self.sort == column && !self.descending;
                        self.sort = column.into();
                    }
                }
            },
            Event::Changed { key, value, done } => self.set(&key, value, done),
            Event::Selected { key, keys } if key == "rows" => self.chosen = keys,
            Event::Folded { row, open, .. } => {
                let name = row.trim_start_matches("tree-");
                match TREE.iter().find(|(n, ..)| *n == name) {
                    Some((n, ..)) if !open => self.folded.push(n),
                    _ => self.folded.retain(|n| *n != name),
                }
            }
            Event::Dismissed { key } if key == "dialog" => self.dialog = false,
            Event::Dismissed { .. } => self.popover = false,
            Event::Dragged(d) if d.ended => {
                if let Some(i) = d.shape.strip_prefix("dot-").and_then(|i| i.parse().ok()) {
                    self.moved.push((i, d.to));
                }
            }
            Event::Command { name, .. } if name == "next-tab" => {
                let now = TABS.iter().position(|(t, _)| *t == self.tab).unwrap_or(0);
                self.tab = TABS[(now + 1) % TABS.len()].0.into();
            }
            Event::Command { .. } => self.count += 1,
            Event::Progress { line, part, .. } => self.job = Some((line, part)),
            Event::Done { key, result } if key == "job" => {
                self.job = None;
                match result {
                    Ok(a) => cx.say(a.line),
                    Err(e) => cx.say_error(e),
                }
            }
            _ => {}
        }
    }

    fn save(&self) -> Saved {
        Saved {
            shared: Props::new().with("tab", self.tab.clone()),
            own: String::new(),
        }
    }
}

impl Gallery {
    fn set(&mut self, key: &str, value: Value, done: bool) {
        match (key, value) {
            ("tabs", Value::Text(t)) => self.tab = t,
            ("switch" | "check" | "in-popover", Value::Flag(on)) => self.on = on,
            ("choice", Value::Text(t)) => self.style = t,
            ("select", Value::Text(t)) => self.fruit = t,
            ("slider" | "number", Value::Number(n)) => self.size = n,
            ("colour", Value::Text(t)) => self.colour = t,
            ("pick", Value::Text(t)) => self.note = t,
            ("name" | "dialog-name", Value::Text(t)) => self.name = t,
            ("live", Value::Text(t)) => self.typed = t,
            ("suggest", Value::Text(t)) => self.filter = if done { String::new() } else { t },
            ("add", Value::Text(t)) if done && !t.trim().is_empty() => self.added.push(t),
            _ => {}
        }
    }
}

/// An event as a line for the foot of the panel; None for ones that come by themselves.
fn said(event: &Event) -> Option<String> {
    Some(match event {
        Event::Clicked(c) if !c.shape.is_empty() => format!("Clicked {} in {}", c.shape, c.key),
        Event::Clicked(c) => format!("Clicked {}", c.key),
        Event::Changed { key, value, done } => {
            let on = if *done { "" } else { " so far" };
            match value {
                Value::Text(t) => format!("{key} is '{t}'{on}"),
                Value::Number(n) => format!("{key} is {n}{on}"),
                Value::Int(n) => format!("{key} is {n}{on}"),
                Value::Flag(f) => format!("{key} is {f}"),
                Value::Texts(t) => format!("{key} is {t:?}"),
                _ => format!("{key} is something newer"),
            }
        }
        Event::Selected { key, keys } if keys.len() > 3 => format!("Selected {} in {key}", keys.len()),
        Event::Selected { key, keys } => format!("Selected {} in {key}", keys.join(", ")),
        Event::Opened { row, .. } => format!("Opened {row}"),
        Event::Folded { row, open, .. } => format!("{} {row}", if *open { "Unfolded" } else { "Folded" }),
        Event::Dropped(d) => format!("Dropped {} on {}", d.items.join(", "), d.key),
        Event::Dragged(d) if d.ended => format!("Moved {} to {:.0}, {:.0}", d.shape, d.to.x, d.to.y),
        Event::Dismissed { key } => format!("Dismissed {key}"),
        Event::Command { name, key, shape } if !shape.is_empty() => {
            format!("Command {name} on {shape} in {key}")
        }
        Event::Command { name, .. } => format!("Command {name}"),
        Event::Done { key, result } => match result {
            Ok(_) => format!("Done {key}"),
            Err(e) => format!("Failed {key}: {e}"),
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use lorewright_core::Vault;

    use super::*;

    fn open() -> Driver {
        Driver::open(|cx, s| (spec().make)(cx, s), Vault::empty(), None)
    }

    /// A widget added to the interface is added here, so there is somewhere to see it.
    #[test]
    fn it_shows_every_widget() {
        let mut d = open();
        let mut seen = BTreeSet::new();
        for (t, _) in TABS {
            d.set("tabs", *t);
            if *t == "over" {
                d.click("open-dialog");
                d.click("open-popover");
                d.click("job");
            }
            if *t == "lists" {
                seen.insert("item".to_string());
            }
            seen.extend(d.tree().walk().map(|n| n.kind.clone()));
        }
        let missing: Vec<_> = (WIDGETS.iter().map(|w| w.kind))
            .filter(|k| !seen.contains(*k))
            .collect();
        assert!(missing.is_empty(), "not in the gallery: {missing:?}");
    }

    #[test]
    fn the_controls_answer() {
        let mut d = open();
        d.set("tabs", "controls");
        d.typing("live", "abc");
        assert!(d.shows("3 letters"));
        d.enter("add", "bone");
        assert!(d.shows("bone"));
        d.set("slider", 95.);
        assert!(d.node("number").props.text("error").is_some());

        d.set("tabs", "lists");
        d.fold("tree-Dwarves");
        assert!(
            d.tree()
                .find("tree")
                .is_some_and(|t| t.props.number("count") == Some(6.))
        );
        d.click("sort-name");
        assert!(d.node("table").props.flag("descending"));
    }
}
