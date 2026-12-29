# Panels

A panel is plain data. It returns a tree of widgets, Lorewright draws it, and what the user does
comes back as events. The panel never touches the window, so it can't slow typing or take the app
down, and anyone's panel can stand in for a bundled one.

Everything here is in `crates/panel` (`lorewright-panel`). All of 2.x only adds
to it. If a panel can't be written well with it, open an issue rather than work round it.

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
`roles::ROLES` lists Lorewright's roles and what each promises: the modes it has, and whether it takes
a query. That is what `Saved::shared` holds, so a panel put in another's place starts where the last
one was. Everything else a panel keeps goes in `own`. A panel of a new kind has the role
`<plugin id>.<name>`.

| Method | Asked for |
|---|---|
| `view` | after every event, unless the event called `cx.same()` |
| `layer` | when a canvas layer's `rev` changes |
| `rows` | when rows of a list or table come into view |
| `keys` | when a Shift click or Ctrl A chooses rows that were never drawn |
| `blob` | once per name, for a picture the panel makes itself |
| `event` | whenever something happens |
| `save` | when the panel shuts, and now and then before |

`cx` has the vault, its types, the open note and what the checker found in it. In `event` it also takes requests: change notes
(`cx.change`, or `cx.change_here` to stay on the open note when it makes another), open one, hand a query to another panel, start a job. They are done after `event`
returns, and a change's or a job's outcome arrives as `Event::Done`.

**A note is its path** (`People/Edda Vey.md`) in every event, request, prop and drop: names can be
shared by two notes. `cx.note` is the open one.

`cx` also knows a little of the panels around it. `cx.takers()` lists the ones a query can be handed
to, for "Show on timeline" buttons. A panel can `cx.share` a value under a topic of its plugin's own;
others read it with `cx.shared("<plugin>/<topic>")`, and hear `Event::Shared` when it changes.

The vault's saved views belong to Lorewright. `cx.saved_views()` reads them and `cx.edit_views(edit)`
asks for one change (`views::Edit`: save, rename, delete, move...), made to the list as it then is, so
two panels never undo each other's. Every panel hears `Event::ViewsChanged`.

A panel reads its plugin's settings when it draws, and hears `Event::SettingsChanged` when the user
changes one.

Panels have no clock of their own: `cx.after(key, wait)` sends `Event::Tick` later.

## Widgets

`WIDGETS` in `src/node.rs` lists every kind with its props, and `COMMON` the props they all take.
Three rules:

- **Give a key to anything clicked, typed in or scrolled,** the same key for as long as it is the same
  thing. Lorewright keeps focus, scroll position and half-typed text by it.
- **Colours are roles** (`muted`, `accent`, `danger`, `trait:Character`; `COLOURS` lists them), so a
  panel follows the theme. Use `#rrggbb` only for colours that come from the vault.
- **Keep typing to yourself only when done.** An input sends its value on Enter and on leaving it.
  Pressing a button counts as leaving it, and so does a key of the panel's own but Escape: the value
  comes first. With `live` it sends every change, and Lorewright still owns the text in the box: the
  `value` a tree gives back replaces it only when it differs from what was last sent. So give back what was
  typed until the change is made (`Done`), or the box shows the old value for a moment. With `enter`
  it sends on Enter alone, for a box that adds to a list: leaving it doesn't add half a word. The
  button beside it marked `enter` sends it too. Never answer typing you keep with `cx.same()`: the box goes back to the last tree, and the letter is
  gone. `Driver::typing` fails on that.

Dialogs and popovers are widgets too: put a `dialog` in the tree to open it, leave it out to shut it.
`note` links open their note by themselves, and offer to make one that isn't written yet; `cx.link`
makes one that is right even when two notes share a name. `pick-note` is a button that lets the user
choose a note.

A box, or a button that changes something, should have **the note's path in its key**: leaving a box
by opening another note sends its text after that note is open.

An input is also done when the user leaves it, on the way to Cancel perhaps, so never act on that:
give the button that acts `enter`, and Enter presses it.

Tab goes from one control to the next. Mark a small button between text boxes, such as the × that takes
an item off a list, with `no-tab` and Tab passes over it. Then only the mouse reaches it, so do that
only where the keyboard has another way, or can do without.

A panel can't know how wide it is. Say what should happen instead: a `row` that may `wrap`, or one
with `stack-under`, whose children go one under another when there is less room than that.

## Lists

A `list`, `table` or tree says how many rows it has, and Lorewright asks `rows` for the ones on
screen. Raise its `rev` when the rows change. With `select`, Lorewright does the arrow keys, Home and
End, Ctrl and Shift clicks and Ctrl A, and sends what is chosen; the panel gives it back as
`selected`.

| The user | The panel hears |
|---|---|
| clicks a row, or moves with the arrows | `Selected`, the row clicked last at the end |
| clicks a row with `clicks` | `Selected`, then `Clicked` with the row's key, the keys held and the count |
| double-clicks a row | `Opened`, or `Clicked` with a count of 2 if it has `clicks` |
| presses Enter or Space on a row | `Opened` |
| middle-clicks a row with `clicks` | `Clicked` with `middle`, and nothing is chosen |
| clicks the arrow of a row that folds, or presses Left or Right on it | `Folded`: change the rows to match |
| right-clicks a row | `Selected` if it wasn't chosen, then the menu from the tree that comes back |
| picks from the menu | `Changed` on the `context-menu` |
| drags a row with `drag` | nothing; the widget it lands on hears `Dropped`, with every chosen row's `drag` |

A list keeps the rows it has for as long as its `rev` stays the same. With no `rev` they are asked for
again after every `view`. Set `reveal` to a row's number to bring it into sight; it is acted on when
it changes. `columns` gives tiles a fixed number across.

### Tables one types in

With `select` set to `cells`, a `table` works as a spreadsheet does. Lorewright moves about, draws what is chosen and reads the
clipboard; the panel says what is in the cells and does the writing.

A cell's key is its row's key, a tab, and its column's `value`. `selected` is two of them: where choosing
began, and the other corner. A column marked `label` only names its rows, and an `item` marked `whole` is
a heading that no cell of is chosen.

| The user | The panel hears |
|---|---|
| clicks, drags or moves over cells, or presses Tab | `Selected` with the two corners |
| presses Enter or double-clicks | `Opened` with the cell |
| types on a cell, or presses F2 | `Other`, `typed`, with the `cell`, and `text` when something was typed |
| presses Ctrl V | `Other`, `pasted`, with the `text`, a tab between cells |
| drags the corner of what is chosen | `Other`, `filled`, with the `cell` it was dragged to (`fills: false` on the table takes the corner away) |

To let a cell be typed in, put an `input` there with `focus` and `style` set to `plain`, and with `text` as
its value if there was any. What is typed before the box is there isn't lost. When it is done, take the
box out and give the keyboard back with `cx.focus(table)`. Choosing another cell means this one is done
too, so write what is in it then as well.

Copy, clear and undo are keys of the panel's own (`PanelSpec::keys`), as they are about its data.
`crates/plugins/tables` is a whole one, and `crates/fields` has the typed boxes it uses.

## In a note

`PanelSpec::block("table")` has the panel stand in for ` ```table ` blocks in notes, and for the views
that types carry. It is then opened with two values in `Saved::shared`: `block`, the text between the fences, and
`note`, the path of the note it is in. Give it no toolbar it could do without: it is as tall as its contents,
up to 640 pixels, and scrolls within that.

Change the block with `lorewright_note_block::rewrite`, and only when that finds it: a view that
a type carries isn't in the note. Make other changes with `cx.change_here`, which leaves the user where they are when
notes are made.

Everything that isn't the app asks the plugin for the block as Markdown: give the contract
`lorewright.note-view` ([Plugins.md](Plugins.md#live-blocks)).

A block says what it shows with the keys `crates/note-block` reads (`from`, `via`, `where`, `sort`,
`group`, `title`), and a view adds its own. Use it, so that blocks are all written alike.

A block that is a canvas takes three lines. Pass it through `lorewright_parts::in_a_note`, which sets `fit`: the
canvas is as tall as its picture at the width of the note, and the wheel scrolls the note over it. Put what is known
of the chosen thing under it with `under`, and a form to fill in in a `dialog`, since there is no side. **Open as
tab** hands the panel of its own a query with `cx.hand`. The system map and Conversations do all of this.

## Looking like the others

The built-in panels are put together from the same few pieces, so that they look and behave alike:

- `crates/parts` has the bar above and the foot below, the side that tells about the thing chosen, the
  heading and **Open as tab** of a block in a note, the **Filter** box (words, or a query), **Open note**
  with its menu, and Ctrl Z.
- `crates/drawing` lays out boxes and arrows, and its `look` draws them: their corners, their colours, and
  what is chosen.
- `crates/fields` has a box to edit each type of field.

And these habits:

- A click chooses a thing and says what is known of it; a double click opens it. On a link or a card, the middle
  button, or Ctrl and a click, opens the note in a new tab.
- Ctrl Z, outside a text box, takes back the last change made in that panel, and a notice says what it was.
  So name a change for what it did and to what: `Saves lose the weather to Done`.
- One word for one thing: **Open note**, **Filter**, **Open as tab**.

## How it is drawn

`crates/panel-view` draws the tree. What it does when a panel doesn't say:

- A `column` and a `row` leave the same small gap between their children, and a `row` lines them up on
  their middles.
- Lists, tables, canvases, scrolls and tabs fill what room is left. In a row, siblings that all
  `grow` by 1 are equally wide. With `fit`, a scroll and a column round it are only as tall as what is in
  them until that is all the room there is. When both a `fit` column and the one round it `accept`, only the
  inner one lights up, for either.
- With `hold`: `left` or `top`, a widget stays in view at that edge of the scroll it is in, over what passes
  under it: the names down the side of a wide grid. Give it a `background`.
- A `card` with `drag` follows the pointer as it looks, and leaves an empty place behind. Anything else is
  carried by its name.
- A box in a row is 180 pixels wide, and in a column as wide as the column.
- A `number` input sends a number when what is typed reads as one, and otherwise the text, so the
  panel can say what is wrong with it.
- A tab that comes back empty shows the last one's contents until the panel answers.

Each panel has a thread of its own. The window shows the last tree until the next one comes, with a
sign when that takes more than a second. A panel that crashes, or hasn't answered in 15 seconds, is
stopped and shows why, with a Restart button; nothing else notices. A panel's Markdown can't hold raw
HTML, its pictures come from the vault or the panel itself, and a dialog says whose it is.

A change that would add problems the checker finds isn't refused outright: Lorewright lists them and
the user chooses, and the panel hears the answer as `Done`.

## Seeing it

`cargo run -p lorewright-panel-view --example gallery` opens the widget gallery, a panel with every
widget in it, and `-- shots <folder>` writes pictures of it in both themes. The app has it too, once
the `widget-gallery` plugin is on.

`crates/panel-view/tests/window.rs` tests the drawing side, with a real window, mouse and keyboard.

## The canvas

Maps, graphs and timelines draw shapes in layers on a `canvas`. Lorewright pans, zooms, finds what is
under the pointer, shows tips and moves dragged shapes, without asking the panel. Points are in units
of the panel's choosing. A shape with a key can be clicked; with `drag` it can be dragged.

Pointing at things needs no answer from the panel. A shape's `hover-colour`, `hover-fill` and
`hover-size` are how it looks while the user points at it or at a shape it names in `near`; one with
`only-near` is drawn only then; and with `focus-hover` on the canvas, everything else fades.

Rulers are layers of their own: `space: x` follows the view sideways and stays put up and down, and
`screen` stays put altogether. Say with `inset-top`, `inset-left` and so on how many pixels they cover,
and the first view, `keep-inside` and the names of long bars keep clear of them.

Where a click opens something beside the canvas, give the canvas `steady`. What it shows then stays where it
is on screen, and the second click of a double click lands on the same shape.

Split what changes often from what doesn't: a map's painted picture, its places and the editing
handles are three layers, so moving a handle asks only for the last one again.

With `fit`, a canvas has no view of its own to pan or zoom: it is drawn whole, as wide as there is room for and
never larger than life.

## Testing

`Driver` opens a panel on a vault with no window (open the vault from a folder if the test changes notes). It asks for what the app would ask for, and fails
the test on a widget, prop or shape the interface doesn't have.

```rust
let mut d = Driver::open(make, vault, None);
d.click("add");
assert!(d.shows("1 so far"));
```

`d.set` gives a control a value, `d.typing` types without finishing and `d.enter` presses Enter.
`d.drag_shape` drags a shape. `d.asked()` returns the requests made, and `d.done` answers one.
`d.make_changes` makes the changes asked for in memory, so a test can go on from there.

A row is clicked by its key like anything else, and chosen as the app would choose it;
`d.click_as` holds Ctrl or Shift. `d.right_click(row, "rename")` picks from its menu, `d.drag_onto`
drags one widget to another, `d.choose_cells`, `d.type_over`, `d.paste` and `d.fill_to` work a table one
types in, and `d.double_click`, `d.open_row`, `d.fold`, `d.choose` and
`d.choose_all` do the rest. Each fails the test where the app would have done nothing.
