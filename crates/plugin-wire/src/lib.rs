//! What crosses between Lorewright and a plugin in its sandbox.
//!
//! `wit/plugin.wit` is the interface. Each side generates its own Rust types from it: the kit with
//! `wit-bindgen`, the host with `wasmtime`. The two look alike and are different types, so the
//! conversions to and from Lorewright's own ([`lorewright_panel::Node`], `Change`...) are written
//! once here, as a macro that each side runs over its own.

#[doc(hidden)]
pub use {lorewright_core, lorewright_panel, lorewright_plugin, serde_json};

/// The `more` props an imported note's pictures cross in: the files in the source, and beside them the
/// names to keep them under.
pub const PICTURES: [&str; 2] = ["pictures-from", "pictures-name"];

/// Makes `to_*` and `from_*` functions between Lorewright's types and the generated ones, given
/// the paths of the generated `types` and `panels` interfaces.
#[macro_export]
macro_rules! conversions {
    (types: $types:path, panels: $panels:path) => {
        use $crate::lorewright_core::ops::Change;
        use $crate::lorewright_core::visibility::Trust;
        use $crate::lorewright_panel as p;
        use $crate::lorewright_plugin::contract::Problem;
        use $panels as wp;
        use $types as wt;

        pub fn to_trust(t: Trust) -> wt::Trust {
            match t {
                Trust::Public => wt::Trust::Public,
                Trust::Shared => wt::Trust::Shared,
                Trust::Full => wt::Trust::Full,
            }
        }

        pub fn from_trust(t: wt::Trust) -> Trust {
            match t {
                wt::Trust::Public => Trust::Public,
                wt::Trust::Shared => Trust::Shared,
                wt::Trust::Full => Trust::Full,
            }
        }

        pub fn to_problem(e: Problem) -> wt::Problem {
            match e {
                Problem::Unavailable => wt::Problem::Unavailable,
                Problem::Failed(why) => wt::Problem::Failed(why),
            }
        }

        pub fn from_problem(e: wt::Problem) -> Problem {
            match e {
                wt::Problem::Unavailable => Problem::Unavailable,
                wt::Problem::Failed(why) => Problem::Failed(why),
            }
        }

        pub fn to_edit(e: $crate::lorewright_core::tx::Edit) -> wt::Edit {
            wt::Edit {
                path: e.rel,
                before: e.before,
                after: e.after,
            }
        }

        pub fn from_edit(e: wt::Edit) -> $crate::lorewright_core::tx::Edit {
            $crate::lorewright_core::tx::Edit::new(e.path, e.before, e.after)
        }

        pub fn to_change(c: Change) -> wt::Change {
            wt::Change {
                label: c.label,
                edits: c.edits.into_iter().map(to_edit).collect(),
                moved: c.moved,
                created: c.created,
                log: c.log,
                more: Vec::new(),
            }
        }

        pub fn from_change(c: wt::Change) -> Change {
            let mut change = Change::default();
            change.label = c.label;
            change.edits = c.edits.into_iter().map(from_edit).collect();
            change.moved = c.moved;
            change.created = c.created;
            change.log = c.log;
            change
        }

        fn to_value(v: p::Value) -> wt::Value {
            match v {
                p::Value::Flag(b) => wt::Value::Flag(b),
                p::Value::Int(n) => wt::Value::Int(n),
                p::Value::Number(n) => wt::Value::Number(n),
                p::Value::Text(t) => wt::Value::Text(t),
                p::Value::Texts(t) => wt::Value::Texts(t),
                // `Value` may grow, but this crate is built with the one it converts.
                other => wt::Value::Text(format!("{other:?}")),
            }
        }

        fn from_value(v: wt::Value) -> p::Value {
            match v {
                wt::Value::Flag(b) => p::Value::Flag(b),
                wt::Value::Int(n) => p::Value::Int(n),
                wt::Value::Number(n) => p::Value::Number(n),
                wt::Value::Text(t) => p::Value::Text(t),
                wt::Value::Texts(t) => p::Value::Texts(t),
            }
        }

        pub fn to_props(props: p::Props) -> Vec<wt::Prop> {
            props
                .into_iter()
                .map(|(name, v)| wt::Prop {
                    name,
                    value: to_value(v),
                })
                .collect()
        }

        pub fn from_props(props: Vec<wt::Prop>) -> p::Props {
            props
                .into_iter()
                .map(|x| (x.name, from_value(x.value)))
                .collect()
        }

        /// A tree as a flat list, the root first.
        pub fn to_nodes(root: p::Node) -> Vec<wp::Node> {
            fn add(n: p::Node, out: &mut Vec<wp::Node>) -> u32 {
                let i = out.len();
                out.push(wp::Node {
                    kind: n.kind,
                    key: n.key,
                    props: to_props(n.props),
                    children: Vec::new(),
                });
                let children = n.children.into_iter().map(|c| add(c, out)).collect();
                out[i].children = children;
                i as u32
            }
            let mut out = Vec::new();
            add(root, &mut out);
            out
        }

        /// The tree again; an error when the list isn't one.
        pub fn from_nodes(list: Vec<wp::Node>) -> Result<p::Node, String> {
            if list.is_empty() {
                return Err("an empty tree".into());
            }
            if list.len() > $crate::lorewright_panel::MOST_WIDGETS {
                return Err(format!(
                    "a tree of {} widgets; {} is the most",
                    list.len(),
                    $crate::lorewright_panel::MOST_WIDGETS
                ));
            }
            // Last to first: every child is ready by the time its parent wants it.
            let mut done: Vec<Option<(p::Node, usize)>> = Vec::new();
            done.resize_with(list.len(), || None);
            for (i, n) in list.into_iter().enumerate().rev() {
                let mut children = Vec::with_capacity(n.children.len());
                let mut deep = 0;
                for c in n.children {
                    let c = c as usize;
                    let child = if c > i {
                        done.get_mut(c).and_then(Option::take)
                    } else {
                        None
                    };
                    let (child, d) = child.ok_or("a tree whose widgets don't form one")?;
                    deep = deep.max(d);
                    children.push(child);
                }
                if deep >= $crate::lorewright_panel::MOST_NESTED {
                    return Err(format!(
                        "widgets nested more than {} deep",
                        $crate::lorewright_panel::MOST_NESTED
                    ));
                }
                let node = p::Node {
                    kind: n.kind,
                    key: n.key,
                    props: from_props(n.props),
                    children,
                };
                done[i] = Some((node, deep + 1));
            }
            let root = done[0].take().expect("made last");
            if done.iter().any(Option::is_some) {
                return Err("a tree whose widgets don't form one".into());
            }
            Ok(root.0)
        }

        fn to_point(a: p::Point) -> wp::Point {
            wp::Point { x: a.x, y: a.y }
        }

        fn from_point(a: wp::Point) -> p::Point {
            p::Point { x: a.x, y: a.y }
        }

        pub fn to_shape(s: p::Shape) -> wp::Shape {
            wp::Shape {
                kind: s.kind,
                key: s.key,
                points: s.points.into_iter().map(to_point).collect(),
                size: s.size,
                colour: s.colour,
                text: s.text,
                props: to_props(s.props),
            }
        }

        pub fn from_shape(s: wp::Shape) -> p::Shape {
            p::Shape {
                kind: s.kind,
                key: s.key,
                points: s.points.into_iter().map(from_point).collect(),
                size: s.size,
                colour: s.colour,
                text: s.text,
                props: from_props(s.props),
            }
        }

        fn to_camera(c: p::Camera) -> wp::Camera {
            wp::Camera {
                x: c.x,
                y: c.y,
                zoom_x: c.zoom_x,
                zoom_y: c.zoom_y,
            }
        }

        fn from_camera(c: wp::Camera) -> p::Camera {
            p::Camera {
                x: c.x,
                y: c.y,
                zoom_x: c.zoom_x,
                zoom_y: c.zoom_y,
            }
        }

        fn to_mods(m: p::Mods) -> wp::Mods {
            let mut out = wp::Mods::empty();
            for (on, flag) in [
                (m.shift, wp::Mods::SHIFT),
                (m.ctrl, wp::Mods::CTRL),
                (m.alt, wp::Mods::ALT),
            ] {
                if on {
                    out |= flag;
                }
            }
            out
        }

        fn from_mods(m: wp::Mods) -> p::Mods {
            p::Mods {
                shift: m.contains(wp::Mods::SHIFT),
                ctrl: m.contains(wp::Mods::CTRL),
                alt: m.contains(wp::Mods::ALT),
            }
        }

        pub fn to_answer(a: p::Answer) -> wp::Answer {
            wp::Answer {
                line: a.line,
                json: a.json,
                more: Vec::new(),
            }
        }

        pub fn from_answer(a: wp::Answer) -> p::Answer {
            let mut answer = p::Answer::new(a.line);
            answer.json = a.json;
            answer
        }

        pub fn to_saved(s: p::Saved) -> wp::Saved {
            wp::Saved {
                shared: to_props(s.shared),
                own: s.own,
            }
        }

        pub fn from_saved(s: wp::Saved) -> p::Saved {
            p::Saved::own(s.own).with(from_props(s.shared))
        }

        pub fn to_status(s: p::Status) -> wp::Status {
            wp::Status {
                text: s.text,
                icon: s.icon,
                tip: s.tip,
                loud: s.loud,
                more: Vec::new(),
            }
        }

        pub fn from_status(s: wp::Status) -> p::Status {
            p::Status::new(s.text).icon(s.icon).tip(s.tip).loud(s.loud)
        }

        pub fn to_event(e: p::Event) -> wp::Event {
            use p::Event as E;
            use wp::Event as W;
            match e {
                E::Clicked(c) => W::Clicked(wp::Click {
                    key: c.key,
                    shape: c.shape,
                    at: to_point(c.at),
                    count: c.count,
                    right: c.right,
                    middle: c.middle,
                    mods: to_mods(c.mods),
                    more: Vec::new(),
                }),
                E::Changed {
                    key, value, done, ..
                } => W::Changed(wp::ChangeOf {
                    key,
                    value: to_value(value),
                    done,
                    more: Vec::new(),
                }),
                E::Selected { key, keys, .. } => W::Selected((key, keys)),
                E::Opened { key, row, .. } => W::Opened((key, row)),
                E::Folded { key, row, open, .. } => W::Folded((key, row, open)),
                E::Dragged(d) => W::Dragged(wp::Drag {
                    canvas: d.canvas,
                    shape: d.shape,
                    start: to_point(d.from),
                    now: to_point(d.to),
                    ended: d.ended,
                    mods: to_mods(d.mods),
                    more: Vec::new(),
                }),
                E::Dropped(d) => W::Dropped(wp::Drop {
                    items: d.items,
                    key: d.key,
                    shape: d.shape,
                    at: to_point(d.at),
                    more: Vec::new(),
                }),
                E::Hovered {
                    canvas, shape, at, ..
                } => W::Hovered(wp::Hover {
                    canvas,
                    shape,
                    at: to_point(at),
                    more: Vec::new(),
                }),
                E::Camera {
                    canvas,
                    camera,
                    width,
                    height,
                    ..
                } => W::Camera(wp::Sight {
                    canvas,
                    camera: to_camera(camera),
                    width,
                    height,
                    more: Vec::new(),
                }),
                E::Dismissed { key, .. } => W::Dismissed(key),
                E::Command {
                    name, key, shape, ..
                } => W::Command(wp::Pressed {
                    name,
                    key,
                    shape,
                    more: Vec::new(),
                }),
                E::Tick { key, .. } => W::Tick(key),
                E::Started => W::Started,
                E::NoteOpened => W::NoteOpened,
                E::VaultChanged => W::VaultChanged,
                E::Checked => W::Checked,
                E::ViewsChanged => W::ViewsChanged,
                E::SettingsChanged => W::SettingsChanged,
                E::Query(q) => W::Query(q),
                E::View { name, query, .. } => W::View((name, query)),
                E::Shared { topic, json, .. } => W::Shared((topic, json)),
                E::Done { key, result, .. } => W::Done((key, result.map(to_answer))),
                E::Progress {
                    key, line, part, ..
                } => W::Progress((key, line, part)),
                E::Other { name, props, .. } => W::Other(wp::Named {
                    name,
                    props: to_props(props),
                }),
                // A kind added without a case here: its name is lost, but not the plugin.
                _ => W::Other(wp::Named {
                    name: String::new(),
                    props: Vec::new(),
                }),
            }
        }

        pub fn from_event(e: wp::Event) -> p::Event {
            use p::Event as E;
            use wp::Event as W;
            match e {
                W::Clicked(c) => E::Clicked({
                    let mut click = p::Click::on(c.key);
                    click.shape = c.shape;
                    click.at = from_point(c.at);
                    click.count = c.count;
                    click.right = c.right;
                    click.middle = c.middle;
                    click.mods = from_mods(c.mods);
                    click
                }),
                W::Changed(c) => E::changed(c.key, from_value(c.value), c.done),
                W::Selected((key, keys)) => E::selected(key, keys),
                W::Opened((key, row)) => E::opened(key, row),
                W::Folded((key, row, open)) => E::folded(key, row, open),
                W::Dragged(d) => E::Dragged({
                    let mut drag = p::Drag::new(d.canvas, d.shape, from_point(d.start), from_point(d.now));
                    drag.ended = d.ended;
                    drag.mods = from_mods(d.mods);
                    drag
                }),
                W::Dropped(d) => E::Dropped({
                    let mut drop = p::Drop::on(d.key, d.items);
                    drop.shape = d.shape;
                    drop.at = from_point(d.at);
                    drop
                }),
                W::Hovered(h) => E::hovered(h.canvas, h.shape, from_point(h.at)),
                W::Camera(s) => E::camera(s.canvas, from_camera(s.camera), s.width, s.height),
                W::Dismissed(key) => E::dismissed(key),
                W::Command(c) => E::command(c.name, c.key, c.shape),
                W::Tick(key) => E::tick(key),
                W::Started => E::Started,
                W::NoteOpened => E::NoteOpened,
                W::VaultChanged => E::VaultChanged,
                W::Checked => E::Checked,
                W::ViewsChanged => E::ViewsChanged,
                W::SettingsChanged => E::SettingsChanged,
                W::Query(q) => E::Query(q),
                W::View((name, query)) => E::view(name, query),
                W::Shared((topic, json)) => E::shared(topic, json),
                W::Done((key, result)) => E::done(key, result.map(from_answer)),
                W::Progress((key, line, part)) => E::progress(key, line, part),
                W::Other(o) => E::other(o.name, from_props(o.props)),
            }
        }

        pub fn to_request(r: p::Request) -> wp::Request {
            use p::Request as R;
            use wp::Request as W;
            match r {
                R::Change {
                    key,
                    change,
                    warned,
                } => W::Change(wp::ChangeRequest {
                    key,
                    change: to_change(change),
                    warned,
                    more: Vec::new(),
                }),
                R::Undo { key } => W::Undo(key),
                R::OpenNote { note, tab, front } => W::OpenNote(wp::OpenRequest {
                    note,
                    tab,
                    front,
                    more: Vec::new(),
                }),
                R::Ask { what, props } => W::Ask(wp::Named {
                    name: what,
                    props: to_props(props),
                }),
                R::Hand { to, query } => W::Hand((to, query)),
                R::HandView { to, name, query } => W::HandView((to, name, query)),
                R::EditViews(edit) => W::EditViews($crate::serde_json::to_string(&edit).unwrap_or_default()),
                R::Share { topic, json } => W::Share((topic, json)),
                R::Start {
                    key,
                    job,
                    json,
                    picked,
                    quiet,
                } => W::Start(wp::StartRequest {
                    key,
                    job,
                    json,
                    picked,
                    quiet,
                    more: Vec::new(),
                }),
                R::After { key, ms } => W::After((key, ms)),
                R::Stop { key } => W::Stop(key),
                R::Show {
                    canvas,
                    points,
                    camera,
                } => W::Show(wp::ShowRequest {
                    canvas,
                    points: points.into_iter().map(to_point).collect(),
                    camera: camera.map(to_camera),
                    more: Vec::new(),
                }),
                R::Focus { key } => W::Focus(key),
                R::Reveal { key, row } => W::Reveal((key, row as u32)),
                R::Copy(t) => W::Copy(t),
                R::OpenUrl(u) => W::OpenUrl(u),
                R::OpenFile(f) => W::OpenFile(f),
                R::Pick {
                    key,
                    save,
                    folder,
                    name,
                } => W::Pick(wp::PickRequest {
                    key,
                    save,
                    folder,
                    name,
                    more: Vec::new(),
                }),
                R::Say { line, error } => W::Say((line, error)),
                R::Other { name, props } => W::Other(wp::Named {
                    name,
                    props: to_props(props),
                }),
                _ => W::Other(wp::Named {
                    name: String::new(),
                    props: Vec::new(),
                }),
            }
        }

        pub fn from_request(r: wp::Request) -> p::Request {
            use p::Request as R;
            use wp::Request as W;
            match r {
                W::Change(c) => R::Change {
                    key: c.key,
                    change: from_change(c.change),
                    warned: c.warned,
                },
                W::Undo(key) => R::Undo { key },
                W::OpenNote(o) => R::OpenNote {
                    note: o.note,
                    tab: o.tab,
                    front: o.front,
                },
                W::Ask(a) => R::Ask {
                    what: a.name,
                    props: from_props(a.props),
                },
                W::Hand((to, query)) => R::Hand { to, query },
                W::HandView((to, name, query)) => R::HandView { to, name, query },
                W::EditViews(json) => match $crate::serde_json::from_str(&json) {
                    Ok(edit) => R::EditViews(edit),
                    Err(e) => R::Say {
                        line: format!("the saved views weren't changed: {e}"),
                        error: true,
                    },
                },
                W::Share((topic, json)) => R::Share { topic, json },
                W::Start(s) => R::Start {
                    key: s.key,
                    job: s.job,
                    json: s.json,
                    picked: s.picked,
                    quiet: s.quiet,
                },
                W::After((key, ms)) => R::After { key, ms },
                W::Stop(key) => R::Stop { key },
                W::Show(s) => R::Show {
                    canvas: s.canvas,
                    points: s.points.into_iter().map(from_point).collect(),
                    camera: s.camera.map(from_camera),
                },
                W::Focus(key) => R::Focus { key },
                W::Reveal((key, row)) => R::Reveal {
                    key,
                    row: row as usize,
                },
                W::Copy(t) => R::Copy(t),
                W::OpenUrl(u) => R::OpenUrl(u),
                W::OpenFile(f) => R::OpenFile(f),
                W::Pick(k) => R::Pick {
                    key: k.key,
                    save: k.save,
                    folder: k.folder,
                    name: k.name,
                },
                W::Say((line, error)) => R::Say { line, error },
                W::Other(o) => R::Other {
                    name: o.name,
                    props: from_props(o.props),
                },
            }
        }
    };
}
