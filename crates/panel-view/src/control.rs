//! What Lorewright keeps for a panel's widgets between two trees, by key: half-typed text, open
//! sections, where a list is scrolled to, which widget has the keyboard.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{ActiveTheme as _, IndexPath, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_panel::{Camera, Event, Node, Value};

use crate::view::{After, PanelView};

#[derive(Default)]
pub(crate) struct Controls {
    /// Values sent that the panel hasn't answered yet, each with its event's number: shown meanwhile.
    pub pending: HashMap<String, (Value, u64)>,
    /// Where canvases not on show were left.
    pub cameras: BTreeMap<String, Camera>,
    pub inputs: HashMap<String, TextBox>,
    pub selects: HashMap<String, Choose>,
    pub sliders: HashMap<String, (Entity<SliderState>, Subscription)>,
    pub colours: HashMap<String, (Entity<ColorPickerState>, Subscription)>,
    /// Sections the user folded or unfolded.
    pub folded: HashMap<String, bool>,
    pub splits: HashMap<String, Entity<ResizableState>>,
    pub scrolls: HashMap<String, ScrollHandle>,
    /// The scrolls round what is being drawn, the nearest last.
    pub within: Vec<ScrollHandle>,
    pub handles: HashMap<String, FocusHandle>,
    /// Where the widgets that popovers sit beside are.
    pub places: HashMap<String, Bounds<Pixels>>,
    /// How wide each `stack-under` row is, by its place in the tree.
    pub widths: HashMap<u64, Pixels>,
    /// An input that asked for the keyboard as it came.
    pub wants_focus: Option<String>,
}

impl Controls {
    /// What a control shows: what the user just did, or else what the panel says.
    pub fn value(&self, node: &Node, prop: &str) -> Option<Value> {
        let pending = self.pending.get(&node.key).map(|(v, _)| v);
        pending.or(node.props.get(prop)).cloned()
    }

    pub fn handle(&mut self, key: &str, cx: &mut App) -> FocusHandle {
        let h = self.handles.entry(key.to_string());
        h.or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Whether the keyboard is in a text box.
    pub fn typing(&self, window: &Window, cx: &App) -> bool {
        let mut inputs = self.inputs.values();
        inputs.any(|i| i.focus_handle(cx).is_focused(window))
    }

    /// The control that has the keyboard.
    pub fn focused(&self, window: &Window, cx: &App) -> Option<String> {
        let inputs = self.inputs.iter().map(|(k, i)| (k, i.focus_handle(cx)));
        let handles = self.handles.iter().map(|(k, h)| (k, h.clone()));
        let mut all = inputs.chain(handles);
        all.find(|(_, h)| h.is_focused(window)).map(|(k, _)| k.clone())
    }

    /// Forget the widgets that aren't there any more.
    fn keep(&mut self, keys: &HashSet<&str>) {
        fn cut<T>(m: &mut HashMap<String, T>, keys: &HashSet<&str>) {
            m.retain(|k, _| keys.contains(k.as_str()));
        }
        cut(&mut self.selects, keys);
        cut(&mut self.sliders, keys);
        cut(&mut self.colours, keys);
        cut(&mut self.folded, keys);
        cut(&mut self.splits, keys);
        cut(&mut self.scrolls, keys);
        cut(&mut self.handles, keys);
        cut(&mut self.places, keys);
    }
}

// ---- Text boxes ----

/// What a text box and its panel know of each other: whose text wins when they differ.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Draft {
    /// The text the panel had last, from here or its own.
    sent: String,
    /// The event that carried it.
    seq: u64,
    /// The last text it was told is done.
    done: String,
}

impl Draft {
    fn new(value: &str) -> Self {
        Draft {
            sent: value.into(),
            seq: 0,
            done: value.into(),
        }
    }

    /// A tree that answers event `seq` gives the box `value`: whether that replaces the text. It
    /// doesn't when it is only what was sent, since the user may have typed on, nor when the
    /// panel hasn't yet heard the last that was sent.
    fn given(&mut self, value: &str, seq: u64) -> bool {
        if seq < self.seq || value == self.sent {
            return false;
        }
        self.sent = value.into();
        self.done = value.into();
        true
    }
}

pub(crate) enum TextState {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

pub(crate) struct TextBox {
    pub state: TextState,
    draft: Draft,
    hint: String,
    live: bool,
    /// Sends on Enter alone.
    enter: bool,
    number: bool,
    /// The suggestions' values.
    offers: Vec<String>,
    /// The suggestion that Enter takes.
    pub lit: usize,
    /// Its suggestions were waved away, until more is typed.
    shut: bool,
    _heard: Subscription,
}

impl TextBox {
    pub fn text(&self, cx: &App) -> String {
        match &self.state {
            TextState::Line(s) => s.read(cx).value().to_string(),
            TextState::Lines(s) => s.read(cx).value().to_string(),
        }
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.state {
            TextState::Line(s) => s.focus_handle(cx),
            TextState::Lines(s) => s.focus_handle(cx),
        }
    }

    fn set_text(&self, text: &str, window: &mut Window, cx: &mut App) {
        let text = text.to_string();
        match &self.state {
            TextState::Line(s) => s.update(cx, |s, cx| s.set_value(text, window, cx)),
            TextState::Lines(s) => s.update(cx, |s, cx| s.set_value(text, window, cx)),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match &self.state {
            TextState::Line(s) => s.update(cx, |s, cx| s.focus(window, cx)),
            TextState::Lines(s) => s.update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    /// Whether its suggestions are on show.
    pub fn offering(&self, window: &Window, cx: &App) -> bool {
        !self.shut && !self.offers.is_empty() && self.focus_handle(cx).is_focused(window)
    }

    /// The text as the panel gets it: a number box gives a number when what is in it reads as one.
    fn value_of(&self, text: &str) -> Value {
        match text.trim().parse::<f64>() {
            Ok(n) if self.number && n.is_finite() => Value::Number(n),
            _ => Value::Text(text.into()),
        }
    }
}

/// A value as the text a box shows for it.
pub(crate) fn words(v: Option<&Value>) -> String {
    match v {
        Some(Value::Text(t)) => t.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Int(n)) => n.to_string(),
        Some(Value::Flag(b)) => b.to_string(),
        Some(Value::Texts(t)) => t.join(", "),
        _ => String::new(),
    }
}

impl PanelView {
    /// Bring the controls into line with the tree and the rows on hand.
    pub(crate) fn sync_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.clone();
        let rows: Vec<Arc<Node>> = (self.lists.values())
            .flat_map(|l| l.rows.values().cloned())
            .collect();
        let nodes = || tree.walk().chain(rows.iter().flat_map(|r| r.walk()));
        let keys: HashSet<&str> = nodes()
            .map(|n| n.key.as_str())
            .filter(|k| !k.is_empty())
            .collect();
        let focused = self.controls.focused(window, cx);

        let gone: Vec<String> = (self.controls.inputs.keys())
            .filter(|k| !keys.contains(k.as_str()))
            .cloned()
            .collect();
        for key in gone {
            // What was typed isn't lost with its box.
            self.finish_typing(&key, cx);
            self.controls.inputs.remove(&key);
        }
        for node in nodes().filter(|n| !n.key.is_empty()) {
            match node.kind.as_str() {
                "input" => self.sync_input(node, window, cx),
                "select" => self.sync_select(node, window, cx),
                "slider" => self.sync_slider(node, window, cx),
                "colour" => self.sync_colour(node, window, cx),
                _ => {}
            }
        }
        self.controls.keep(&keys);
        // The keyboard stays in the panel when the widget that had it goes away.
        if focused.is_some_and(|k| !keys.contains(k.as_str())) {
            self.focus.focus(window, cx);
        }
    }

    fn sync_input(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) {
        let value = words(node.props.get("value"));
        let hint = node.props.text("placeholder").unwrap_or_default().to_string();
        let mode = node.props.text("mode").unwrap_or("text");
        let seq = self.seq;
        let mut ahead = None;
        let new = !self.controls.inputs.contains_key(&node.key);
        if !self.controls.inputs.contains_key(&node.key) {
            let key = node.key.clone();
            let on = move |v: &mut Self, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
                v.input_event(&key, ev, window, cx)
            };
            let (state, _heard) = if mode == "lines" {
                let s = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(2, 12)
                        .default_value(value.clone())
                });
                let sub = cx.subscribe_in(&s, window, move |v, _, ev, window, cx| on(v, ev, window, cx));
                (TextState::Lines(s), sub)
            } else {
                let s = cx.new(|cx| InputState::new(window, cx).default_value(value.clone()));
                let sub = cx.subscribe_in(&s, window, move |v, _, ev, window, cx| on(v, ev, window, cx));
                (TextState::Line(s), sub)
            };
            if node.props.flag("focus") {
                self.controls.wants_focus = Some(node.key.clone());
                // Keys typed in a table's cell before its box was there.
                let mut typed = self.lists.values_mut().filter_map(|l| l.grid.typed.take());
                if let Some((_, text)) = typed.next() {
                    ahead = Some(text);
                }
            }
            let new = TextBox {
                state,
                draft: Draft::new(&value),
                hint: String::new(),
                live: false,
                enter: false,
                number: false,
                offers: Vec::new(),
                lit: 0,
                shut: false,
                _heard,
            };
            self.controls.inputs.insert(node.key.clone(), new);
        }
        let Some(input) = self.controls.inputs.get_mut(&node.key) else {
            return;
        };
        input.live = node.props.flag("live");
        input.enter = node.props.flag("enter");
        input.number = mode == "number";
        let offers: Vec<String> = (node.children.iter())
            .filter(|o| o.kind == "option")
            .map(|o| words(o.props.get("value")))
            .collect();
        if offers != input.offers {
            input.offers = offers;
            input.lit = 0;
        }
        if input.hint != hint {
            input.hint = hint.clone();
            match &input.state {
                TextState::Line(s) => s.update(cx, |s, cx| s.set_placeholder(hint, window, cx)),
                TextState::Lines(s) => s.update(cx, |s, cx| s.set_placeholder(hint, window, cx)),
            }
        }
        if input.draft.given(&value, seq) && input.text(cx) != value {
            input.set_text(&value, window, cx);
        }
        let typed = ahead.is_some();
        let ahead = ahead.filter(|t| *t != value);
        if let Some(text) = &ahead {
            input.set_text(text, window, cx);
        }
        // Typing on a cell goes on after what was typed; opening it is to write it anew.
        if new
            && node.props.text("style") == Some("plain")
            && let TextState::Line(s) = &input.state
        {
            s.update(cx, |s, cx| {
                let end = s.value().len();
                s.set_selected_range(if typed { end..end } else { 0..end }, cx);
            });
        }
        if let Some(text) = ahead {
            self.send_text(&node.key, text, false, cx);
        }
    }

    fn input_event(&mut self, key: &str, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            InputEvent::Change => {
                let Some(input) = self.controls.inputs.get_mut(key) else {
                    return;
                };
                input.shut = false;
                let text = input.text(cx);
                if input.live && text != input.draft.sent {
                    self.send_text(key, text, false, cx);
                }
            }
            InputEvent::PressEnter { shift, secondary } => {
                let Some(input) = self.controls.inputs.get(key) else {
                    return;
                };
                // In a box of several lines Enter is a new line, and Ctrl Enter is done.
                if matches!(input.state, TextState::Lines(_)) && !secondary {
                    return;
                }
                if input.offering(window, cx) && !shift {
                    self.take_offer(key, input.lit, window, cx);
                    return;
                }
                let text = input.text(cx);
                let seq = self.send_text(key, text, true, cx);
                if let Some(button) = enter_button(&self.tree, key) {
                    // The panel may only now see that there is something to do.
                    self.after(seq, After::Press(button));
                }
            }
            InputEvent::Blur => self.finish_typing(key, cx),
            InputEvent::Focus => {}
        }
        cx.notify();
    }

    fn send_text(&mut self, key: &str, text: String, done: bool, cx: &mut Context<Self>) -> u64 {
        let Some(input) = self.controls.inputs.get(key) else {
            return 0;
        };
        let event = Event::changed(key, input.value_of(&text), done);
        let seq = self.send(event, cx);
        if let Some(input) = self.controls.inputs.get_mut(key) {
            input.draft.seq = seq;
            if done {
                input.draft.done = text.clone();
            }
            input.draft.sent = text;
        }
        seq
    }

    /// The user has left the box: what is in it is done, unless it waits for Enter.
    fn finish_typing(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(input) = self.controls.inputs.get_mut(key) else {
            return;
        };
        input.shut = false;
        let text = input.text(cx);
        if !input.enter && text != input.draft.done {
            self.send_text(key, text, true, cx);
        }
    }

    /// Something was done outside the boxes, which counts as leaving them; `pressed` is the button, if
    /// it was one. The button that goes with a box that waits for Enter is as good as Enter.
    pub(crate) fn finish_all(&mut self, pressed: Option<&str>, cx: &mut Context<Self>) {
        let keys: Vec<String> = self.controls.inputs.keys().cloned().collect();
        for key in keys {
            let enters = pressed.is_some() && enter_button(&self.tree, &key).as_deref() == pressed;
            let text = self.controls.inputs[&key].text(cx);
            if enters && text != self.controls.inputs[&key].draft.done {
                self.send_text(&key, text, true, cx);
            } else {
                self.finish_typing(&key, cx);
            }
        }
    }

    /// Take suggestion `ix` of an input.
    pub(crate) fn take_offer(&mut self, key: &str, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.controls.inputs.get_mut(key) else {
            return;
        };
        let Some(value) = input.offers.get(ix).cloned() else {
            return;
        };
        input.shut = true;
        input.set_text(&value, window, cx);
        self.send_text(key, value, true, cx);
        cx.notify();
    }

    /// Light another suggestion; false when there are none on show.
    pub(crate) fn move_offer(
        &mut self,
        key: &str,
        by: isize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(input) = self.controls.inputs.get_mut(key) else {
            return false;
        };
        if !input.offering(window, cx) {
            return false;
        }
        input.lit = (input.lit as isize + by).rem_euclid(input.offers.len() as isize) as usize;
        cx.notify();
        true
    }

    /// Put the suggestions away; false when there are none on show.
    pub(crate) fn shut_offers(&mut self, key: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        match self.controls.inputs.get_mut(key) {
            Some(i) if i.offering(window, cx) => {
                i.shut = true;
                cx.notify();
                true
            }
            _ => false,
        }
    }

    pub(crate) fn put_focus(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.controls.inputs.get(key) {
            i.focus(window, cx);
        } else if let Some(l) = self.lists.get(key) {
            l.focus.focus(window, cx);
        } else if let Some(s) = self.controls.selects.get(key) {
            s.state.focus_handle(cx).focus(window, cx);
        } else if let Some(c) = self.canvases.get(key) {
            c.focus_handle(cx).focus(window, cx);
        } else if self.find(key).is_some() {
            self.controls.handle(key, cx).focus(window, cx);
        }
    }

    // ---- Drop-downs, sliders, colours ----

    fn sync_select(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) {
        let options: Vec<Choice> = (node.children.iter())
            .filter(|o| o.kind == "option")
            .map(Choice::of)
            .collect();
        let value = words(self.controls.value(node, "value").as_ref());
        let search = node.props.flag("search");
        if !self.controls.selects.contains_key(&node.key) {
            let at = options.iter().position(|o| o.value == value);
            let items = SearchableVec::new(options.clone());
            let state = cx.new(|cx| {
                SelectState::new(items, at.map(|i| IndexPath::default().row(i)), window, cx)
                    .searchable(search)
            });
            let key = node.key.clone();
            let heard = cx.subscribe(
                &state,
                move |v, _, SelectEvent::Confirm(value): &SelectEvent<Choices>, cx| {
                    let Some(value) = value.clone() else { return };
                    if let Some(s) = v.controls.selects.get_mut(&key) {
                        s.value = value.clone();
                    }
                    v.changed(&key, value.into(), true, cx);
                },
            );
            self.controls.selects.insert(
                node.key.clone(),
                Choose {
                    state,
                    width: px(0.),
                    widest: widest(&options, window, cx),
                    options,
                    value,
                    _heard: heard,
                },
            );
            return;
        }
        let Some(s) = self.controls.selects.get_mut(&node.key) else {
            return;
        };
        let new = options != s.options;
        if new {
            s.widest = widest(&options, window, cx);
            s.options = options.clone();
            let items = SearchableVec::new(options);
            s.state.update(cx, |s, cx| s.set_items(items, window, cx));
        }
        if new || s.value != value {
            s.value = value.clone();
            s.state
                .update(cx, |s, cx| s.set_selected_value(&value, window, cx));
        }
    }

    fn sync_slider(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) {
        let of = |p: &str, or: f64| node.props.number(p).unwrap_or(or) as f32;
        let (min, max) = (of("min", 0.), of("max", 1.));
        let step = of("step", f64::from(max - min) / 100.);
        let value = match self.controls.value(node, "value") {
            Some(Value::Number(n)) => n as f32,
            Some(Value::Int(n)) => n as f32,
            _ => min,
        };
        if let Some((s, _)) = self.controls.sliders.get(&node.key) {
            s.clone().update(cx, |s, cx| {
                if (s.min_value(), s.max_value(), s.step_value()) != (min, max, step) {
                    s.set_min(min, window, cx);
                    s.set_max(max, window, cx);
                    s.set_step(step, window, cx);
                }
                if s.value().start() != value {
                    s.set_value(value, window, cx);
                }
            });
            return;
        }
        let state = cx.new(|_| {
            SliderState::new()
                .min(min)
                .max(max)
                .step(step)
                .default_value(value)
        });
        let key = node.key.clone();
        let heard = cx.subscribe(&state, move |v, _, ev: &SliderEvent, cx| {
            let (value, done) = match ev {
                SliderEvent::Change(v) => (v, false),
                SliderEvent::Release(v) => (v, true),
            };
            let SliderValue::Single(n) = value else { return };
            v.changed(&key, Value::Number(tidy(*n)), done, cx);
        });
        self.controls.sliders.insert(node.key.clone(), (state, heard));
    }

    fn sync_colour(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) {
        let value = words(self.controls.value(node, "value").as_ref());
        let now = crate::look::colour(&value, &self.env.host, cx);
        if let Some((s, _)) = self.controls.colours.get(&node.key) {
            let shown = s.read(cx).value();
            if shown.map(hex) != now.map(hex) {
                s.clone().update(cx, |s, cx| match now {
                    Some(c) => s.set_value(c, window, cx),
                    None => s.clear_value(window, cx),
                });
            }
            return;
        }
        let state = cx.new(|cx| {
            let s = ColorPickerState::new(window, cx);
            match now {
                Some(c) => s.default_value(c),
                None => s,
            }
        });
        let key = node.key.clone();
        let heard = cx.subscribe(&state, move |v, _, ev: &ColorPickerEvent, cx| {
            let ColorPickerEvent::Change(c) = ev;
            v.changed(&key, c.map(hex).unwrap_or_default().into(), true, cx);
        });
        self.controls.colours.insert(node.key.clone(), (state, heard));
    }
}

/// The button Enter presses from the input `key`: one in its dialog, beside it, or in a row
/// beside it as the buttons under a form are.
fn enter_button(tree: &Node, key: &str) -> Option<String> {
    let is = |n: &&Node| n.kind == "button" && n.props.flag("enter");
    let mut dialogs = tree.walk().filter(|n| n.kind == "dialog");
    if let Some(d) = dialogs.find(|d| d.find(key).is_some())
        && let Some(b) = d.walk().find(is)
    {
        return Some(b.key.clone());
    }
    let mut around = tree.walk().filter(|n| n.children.iter().any(|c| c.key == key));
    let found = around.find_map(|p| {
        let rows = || p.children.iter().filter(|c| c.kind == "row");
        let beside = p.children.iter().find(is);
        beside.or_else(|| rows().flat_map(|r| &r.children).find(is))
    });
    found.map(|b| b.key.clone())
}

/// `#rrggbb`.
fn hex(c: Hsla) -> String {
    let c = c.to_rgb();
    let of = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", of(c.r), of(c.g), of(c.b))
}

/// A slider's single-precision number without the noise it picks up as a double.
fn tidy(n: f32) -> f64 {
    n.to_string().parse().unwrap_or(f64::from(n))
}

type Choices = SearchableVec<Choice>;

pub(crate) struct Choose {
    pub state: Entity<SelectState<Choices>>,
    /// How wide its box was when last drawn, and how wide its longest option is.
    pub width: Pixels,
    pub widest: Pixels,
    options: Vec<Choice>,
    value: String,
    _heard: Subscription,
}

/// One entry of a drop-down.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    value: String,
    text: SharedString,
    about: SharedString,
    icon: Option<String>,
    disabled: bool,
}

impl Choice {
    fn of(o: &Node) -> Self {
        let value = words(o.props.get("value"));
        Choice {
            text: o.props.text("text").unwrap_or(&value).to_string().into(),
            about: o.props.text("about").unwrap_or_default().to_string().into(),
            icon: o.props.text("icon").map(str::to_string),
            disabled: o.props.flag("disabled"),
            value,
        }
    }
}

/// The width of a drop-down's longest line, with the room round it and for the tick beside it.
fn widest(options: &[Choice], window: &Window, cx: &App) -> Pixels {
    let mut style = window.text_style();
    style.font_family = cx.theme().font_family.clone();
    let rem = window.rem_size();
    let wide = |text: &SharedString, rems: f32| match text.contains('\n') || text.is_empty() {
        true => px(0.),
        false => {
            let run = style.to_run(text.len());
            let line = window
                .text_system()
                .shape_line(text.clone(), rem * rems, &[run], None);
            line.width
        }
    };
    let line = |o: &Choice| {
        let icon = if o.icon.is_some() { px(24.) } else { px(0.) };
        let about = if o.about.is_empty() { px(0.) } else { px(8.) };
        // `text_sm` and `text_xs`, as it is drawn.
        icon + wide(&o.text, 0.875) + about + wide(&o.about, 0.75)
    };
    options.iter().map(line).fold(px(0.), Pixels::max) + px(56.)
}

impl SelectItem for Choice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.text.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = self.value.clone();
        h_flex()
            .debug_selector(move || format!("option:{value}"))
            .gap_2()
            .children(self.icon.as_deref().map(crate::look::icon))
            .child(self.text.clone())
            .when(!self.about.is_empty(), |r| {
                r.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.about.clone()),
                )
            })
    }

    fn value(&self) -> &String {
        &self.value
    }

    fn disabled(&self) -> bool {
        self.disabled
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use lorewright_panel::{button, column, dialog, input, row};

    use super::*;

    #[test]
    fn a_tree_replaces_text_only_with_something_new() {
        let mut d = Draft::new("old");
        // The same again: the user may be half way through a word.
        assert!(!d.given("old", 3));
        // Typed and sent as events 4 and 5. The tree for 4 is behind, the one for 5 agrees.
        d.sent = "abc".into();
        d.seq = 5;
        assert!(!d.given("ab", 4));
        assert!(!d.given("abc", 5));
        // The panel turned it down, or tidied it.
        assert!(d.given("old", 6));
        assert_eq!(d.done, "old");
    }

    #[test]
    fn enter_presses_the_button_beside_the_box_or_in_its_dialog() {
        let ok = |key: &str| button(key, "OK").prop("enter", true);
        let tree = column([
            row([input("a", ""), ok("add")]),
            row([input("b", ""), button("plain", "No")]),
            ok("elsewhere"),
            column([input("e", ""), row([button("no", "Cancel"), ok("under")])]),
            dialog("d", "Name it", [column([input("c", "")]), row([ok("save")])]),
        ]);
        assert_eq!(enter_button(&tree, "a").as_deref(), Some("add"));
        assert_eq!(enter_button(&tree, "b"), None);
        assert_eq!(enter_button(&tree, "e").as_deref(), Some("under"));
        assert_eq!(enter_button(&tree, "c").as_deref(), Some("save"));
    }

    #[test]
    fn numbers_come_out_as_they_look() {
        assert_eq!(tidy(0.1), 0.1);
        assert_eq!(words(Some(&Value::Number(3.))), "3");
        assert_eq!(words(Some(&Value::Int(3))), "3");
        assert_eq!(hex(rgb(0x12ab9f).into()), "#12ab9f");
    }
}
