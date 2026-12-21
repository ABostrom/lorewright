# Panels

A 2.0 panel is plain data. It returns a tree of widgets, Lorewright draws it, and what the user does
comes back as events. The panel never touches the window, so it can't slow typing or take the app
down, and anyone's panel can stand in for a bundled one.

Everything here is in `crates/panel` (`lorewright-panel`). It is an alpha: until 2.0.0 is frozen, a
panel that can't be written well with it is a reason to change it. Say so rather than work round it.

## A panel

```rust
struct Counter(u32);

impl Panel for Counter {
    fn view(&mut self, _: &Cx) -> Node {
        column([text(format!("{} so far", self.0)), button("add", "Add one")])
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        if matches!(&event, Event::Clicked(c) if c.key == "add") {
            self.0 += 1;
        }
    }
}
```

`PanelSpec` describes it: its role, title, home and place in the workspaces, and the function that
makes it. Layouts and hand-overs find a panel by its **role** (`map`, `graph`), never by plugin.

| Method | Asked for |
|---|---|
| `view` | after every event, unless the event called `cx.same()` |
| `layer` | when a canvas layer's `rev` changes |
| `rows` | when rows of a list or table come into view |
| `blob` | once per name, for a picture the panel makes itself |
| `event` | whenever something happens |
| `save` | when the panel shuts, and now and then before |

`cx` has the vault, its types, the open note and what the checker found in it. In `event` it also takes requests: change notes
(`cx.change`), open one, hand a query to another panel, start a job. They are done after `event`
returns, and a change's or a job's outcome arrives as `Event::Done`.

## Widgets

`WIDGETS` in `src/node.rs` lists every kind with its props, and `COMMON` the props they all take.
Three rules:

- **Give a key to anything clicked, typed in or scrolled,** the same key for as long as it is the same
  thing. Lorewright keeps focus, scroll position and half-typed text by it.
- **Colours are roles** (`muted`, `accent`, `danger`, `trait:Character`; `COLOURS` lists them), so a
  panel follows the theme. Use `#rrggbb` only for colours that come from the vault.
- **Keep typing to yourself only when done.** An input sends its value on Enter and on leaving it.
  With `live` it sends every change, and Lorewright still owns the text in the box: the `value` a
  tree gives back replaces it only when it differs from what was last sent. So give back what was
  typed until the change is made (`Done`), or the box shows the old value for a moment. With `enter`
  it sends on Enter alone, for a box that adds to a list: leaving it doesn't add half a word.

Dialogs and popovers are widgets too: put a `dialog` in the tree to open it, leave it out to shut it.
`note` links open their note by themselves, and offer to make one that isn't written yet; `cx.link`
makes one that is right even when two notes share a name. `pick-note` is a button that lets the user
choose a note.

A box, or a button that changes something, should have **the note's path in its key**: leaving a box
by opening another note sends its text after that note is open.

A panel can't know how wide it is. Say what should happen instead: a `row` that may `wrap`, or one
with `stack-under`, whose children go one under another when there is less room than that.

## The canvas

Maps, graphs and timelines draw shapes in layers on a `canvas`. Lorewright pans, zooms, finds what is
under the pointer, shows tips and moves dragged shapes, without asking the panel. Points are in units
of the panel's choosing. A shape with a key can be clicked; with `drag` it can be dragged.

Split what changes often from what doesn't: a map's painted picture, its places and the editing
handles are three layers, so moving a handle asks only for the last one again.

## Testing

`Driver` opens a panel on a vault with no window. It asks for what the app would ask for, and fails
the test on a widget, prop or shape the interface doesn't have.

```rust
let mut d = Driver::open(make, vault, None);
d.click("add");
assert!(d.shows("1 so far"));
```

`d.set` gives a control a value, `d.drag_shape` drags, `d.asked()` returns the requests made, and
`d.done` answers one. `d.make_changes` makes the changes asked for in memory, so a test can go on from
there.

## Moving an old gpui panel across

1. Keep the logic that takes a `&Vault`. Only the view changes.
2. Copy the old view's state struct, without inputs, focus handles, scroll handles and
   subscriptions. Lorewright owns those now.
3. Turn `render` into `view`. Work out expensive things in `event` or once per vault change, not in
   `view`.
4. Turn each `on_click` into a key and an arm of `event`.
5. Turn background tasks into plain calls, since the panel is already off the window's thread, or into
   a job when they take seconds.
6. Test every button and control of the old panel with the driver.
