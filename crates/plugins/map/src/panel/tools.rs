//! What is round and over the map: the toolbar, the editing tools, the key and the card by a place.

use lorewright_core::note::{opening, plain_links, shorten};
use lorewright_panel::{Cx, Node, Point, button, card, column, input, row, space, text};

use super::{Keep, MapPanel, shapes};
use crate::edit::{Shape, parts};
use crate::map::Feature;

fn small(t: impl Into<String>) -> Node {
    text(t).style("small")
}

fn quiet(key: impl Into<String>, name: impl Into<String>) -> Node {
    button(key, name).style("ghost").small()
}

/// Side by side, running on to more lines.
fn flow(children: impl IntoIterator<Item = Node>) -> Node {
    row(children).prop("wrap", true).align("center").gap(4.)
}

impl MapPanel {
    pub(super) fn toolbar(&self, cx: &Cx) -> Node {
        let maps = &self.atlas.maps;
        let mut bar = Vec::new();
        let Some(s) = &self.shown else {
            return flow(bar);
        };
        // Where this map sits: world › city › district. Each goes back up.
        if maps.len() > 1 {
            let trail = self.atlas.trail(s.at);
            for (k, &i) in trail.iter().enumerate() {
                if k > 0 {
                    bar.push(small("›").muted());
                }
                let last = i == s.at;
                bar.push(
                    button(format!("open-map:{i}"), maps[i].name.as_str())
                        .small()
                        .when(!last, |b| b.style("ghost"))
                        .tip(if last {
                            "The map showing"
                        } else {
                            "Go back to this map"
                        }),
                );
            }
        }
        // The open note has a map of its own: a way in.
        if let Some(note) = cx.note
            && let Some(k) = self.atlas.of_place(&note.stem).filter(|k| *k != s.at)
        {
            let name = format!("Open {}'s map", note.stem);
            bar.push(button(format!("into-map:{k}"), name).style("primary").small());
        }
        let inside = self.atlas.children(s.at);
        if !inside.is_empty() {
            let names: Vec<&str> = inside.iter().map(|&k| maps[k].name.as_str()).collect();
            let tip = format!("{}: double-click a ringed place to go in", names.join(", "));
            bar.push(small(format!("Maps here ({})", inside.len())).tip(tip));
        }
        bar.extend([
            quiet("zoom-out", "−").tip("Zoom out"),
            quiet("zoom-in", "+").tip("Zoom in"),
            quiet("fit", "Fit").tip("Show the whole map"),
            quiet("names", if self.names { "Hide names" } else { "Show names" }),
            quiet("key", if self.key { "Hide key" } else { "Key" }),
            button("edit", if self.editing { "Editing" } else { "Edit map" })
                .style(if self.editing { "primary" } else { "ghost" })
                .small()
                .tip("Drag places to move them; select a river or region to reshape it"),
            input("narrow", self.narrow.as_str())
                .prop("placeholder", "Narrow: a query, e.g. settlement")
                .prop("live", true)
                .prop("clear", true)
                .maybe(
                    "error",
                    match &self.keep {
                        Keep::Bad(why) => Some(shorten(why, 60)),
                        _ => None,
                    },
                )
                .small()
                .width(190.),
            small(self.status()).muted(),
        ]);
        if let Some(b) = &self.busy {
            let line = match b.part {
                Some(p) => format!("{} ({:.0}%)", b.line, p * 100.),
                None => b.line.clone(),
            };
            bar.extend([small(line).colour("accent"), quiet("stop-job", "Stop")]);
        } else if !self.said.is_empty() {
            bar.push(small(self.said.as_str()).colour("accent"));
        }
        flow(bar).prop("pad-x", 6).prop("pad-y", 4)
    }

    fn status(&self) -> String {
        let all = self.sheet.places().len();
        let places = match &self.keep {
            Keep::Some(_) => {
                let some = self.sheet.places().keys().filter(|n| self.shows(n)).count();
                format!("{some} of {all} places")
            }
            _ => format!("{all} places"),
        };
        match self.drawn() {
            0. => places,
            d => format!("{places}  ·  {:.0}%", d * 100.),
        }
    }

    /// The card by the place that was clicked: the note's name, what it is and its opening lines, with
    /// a way to the note itself (often behind the map) and into the place's own map.
    pub(super) fn card(&self, cx: &Cx) -> Option<(Point, Node)> {
        let note = cx
            .note
            .filter(|n| self.card.as_ref() == Some(&n.rel) && !self.editing)?;
        let (name, f) = self.marked_place()?;
        let at = self.shown.as_ref()?.point(f.label_at());
        let words = plain_links(&opening(&note.body, None));
        let words = shorten(words.trim(), 260);
        let inner = self.pins.get(name).and_then(|p| p.inner);
        let mut lines = vec![
            row([
                text(note.stem.as_str()).style("strong").grow(),
                button("card-close", "")
                    .icon("x")
                    .style("ghost")
                    .small()
                    .tip("Close (Esc)"),
            ])
            .align("start")
            .gap(8.),
        ];
        if !note.components.is_empty() {
            lines.push(small(note.components.join(", ")).muted());
        }
        lines.push(match words.is_empty() {
            true => text("Nothing written yet.").prop("italic", true).muted(),
            false => text(words),
        });
        let mut ways = vec![
            button("card-read", "Read note")
                .style("primary")
                .small()
                .tip("Bring the note to the front"),
        ];
        ways.extend(inner.map(|k| button(format!("card-map:{k}"), "Open its map").small()));
        lines.push(row(ways).gap(8.));
        Some((at, card([column(lines).gap(4.)]).width(280.)))
    }

    /// Each kind on the map, with its pin and how many there are; click one to hide or show it.
    pub(super) fn legend(&self) -> Node {
        let kinds = shapes::kinds_on(self).into_iter().map(|(kind, says, count)| {
            let off = self.hidden.contains(kind);
            let round = if shapes::is_round(kind) { 4.5 } else { 1. };
            let dot = space()
                .width(9.)
                .height(9.)
                .prop("rounded", round)
                .background(shapes::colour(kind));
            row([dot, small(says).grow(), small(count.to_string()).muted()])
                .key(format!("kind:{kind}"))
                .prop("clicks", true)
                .tip(if off { "Show these" } else { "Hide these" })
                .when(off, |n| n.prop("opacity", 0.45))
                .align("center")
                .gap(8.)
        });
        let head = small("Key").muted();
        over(std::iter::once(head).chain(kinds), 190.)
    }

    /// Undo and save, then what can be done with the open note's place.
    pub(super) fn toolbox(&self, cx: &Cx) -> Node {
        let changed = self.sheet.changed.len();
        let save = match changed {
            0 => "Saved".to_string(),
            n => format!("Save ({n})"),
        };
        let mut tools = vec![
            small("Tools").muted(),
            row([
                quiet("undo", "Undo").disabled(!self.sheet.can_undo()),
                quiet("redo", "Redo").disabled(!self.sheet.can_redo()),
                button("save", save)
                    .style("primary")
                    .small()
                    .disabled(changed == 0 || !self.saving.is_empty()),
            ])
            .gap(4.),
        ];
        if let Some(name) = &self.filling {
            tools.extend(self.filling_tools(name));
        } else if let Some(d) = &self.drawing {
            if d.shape != Shape::Point {
                let busy = self.waiting.is_some();
                tools.push(
                    button(
                        "follow",
                        if busy {
                            "Following the map…"
                        } else {
                            "Follow the map"
                        },
                    )
                    .small()
                    .style(if self.follow { "primary" } else { "plain" })
                    .tip("Between clicks, the line follows the painted map (a river's channel, a road)"),
                );
            }
            tools.push(small(self.hint()).colour("accent"));
        } else if let Some(name) = self.open_place(cx) {
            tools.extend(self.place_tools(&name, cx));
        } else {
            tools.push(small("Open a note, or click a place, to draw or change it.").muted());
        }
        over(tools, 220.)
    }

    fn filling_tools(&self, name: &str) -> [Node; 2] {
        let how = format!(
            "Click inside the painted region that is {name}: the fill stops at the sea, borders and other colours"
        );
        let spread = row([
            small(format!("Spread {:.0}", self.spread)),
            quiet("spread-less", "−").tip("Stop at smaller changes of colour"),
            quiet("spread-more", "+").tip("Spread across bigger changes of colour (texture, stamps)"),
            quiet("stop", "Cancel"),
        ])
        .align("center")
        .gap(4.);
        [small(how).colour("accent"), spread]
    }

    fn hint(&self) -> String {
        let Some(d) = &self.drawing else {
            return String::new();
        };
        let (name, so_far) = (&d.name, d.pts.len());
        match d.shape {
            Shape::Point => format!("Click where {name} goes"),
            _ if d.branch => format!(
                "Adding a branch to {name}: start on the line to join it (clicks near it snap on), Enter or double-click to finish, Backspace to undo a corner, Esc to stop ({so_far} so far)"
            ),
            shape => format!(
                "Drawing {name} as {}: {}, Enter or double-click to finish, Backspace to undo a click, Esc to stop ({so_far} so far)",
                shape.label(),
                if self.follow {
                    "click along it on the map and the line follows the painting between clicks"
                } else {
                    "click each corner"
                },
            ),
        }
    }

    /// What can be done with the open note, on the map or not.
    fn place_tools(&self, name: &str, cx: &Cx) -> Vec<Node> {
        let traits: &[String] = cx.note.map_or(&[], |n| &n.components);
        let usual = Shape::for_traits(traits);
        let mut out = Vec::new();
        match self.sheet.get(name) {
            None => {
                for shape in Shape::ALL {
                    let (key, says) = match shape {
                        Shape::Point => ("place-point", format!("Place {name} as a point")),
                        Shape::Line => ("place-line", "as a line".to_string()),
                        Shape::Area => ("place-area", "as an area".to_string()),
                    };
                    let style = if shape == usual { "primary" } else { "ghost" };
                    out.push(button(key, says).small().style(style));
                }
            }
            Some(f) => {
                let is_line = Shape::of(f) == Shape::Line;
                if let Some((k, i)) = self.picked
                    && let Some(piece) = parts(f).get(k)
                {
                    out.push(quiet("delete-corner", "Delete corner"));
                    if is_line && (i == 0 || i + 1 == piece.len()) {
                        out.push(quiet("draw-on", "Draw on from here"));
                    }
                    if parts(f).len() > 1 {
                        let what = if is_line {
                            "Remove this branch"
                        } else {
                            "Remove this piece"
                        };
                        out.push(quiet("remove-piece", what));
                    }
                }
                if let Feature::Line { label: Some(_), .. } | Feature::Area { label: Some(_), .. } = f {
                    out.push(quiet("centre-name", "Centre the name"));
                }
                if Shape::of(f) != Shape::Point {
                    let what = if is_line {
                        "Add a branch"
                    } else {
                        "Add another piece"
                    };
                    out.push(quiet("branch", what));
                }
                out.push(quiet("redraw", format!("Redraw {name}")));
                out.push(quiet("take-off", "Take off the map"));
            }
        }
        let is_place = cx.schema.is_some_and(|s| s.is_place(traits));
        if usual == Shape::Area || is_place {
            out.push(quiet("fill", format!("Fill {name} from a click")).tip(
                "Smart region fill: click inside its painted region and the outline follows the painting",
            ));
        }
        if is_place && self.atlas.of_place(name).is_none() {
            out.push(quiet("give-map", format!("Give {name} a map…")).tip(
                "Pick a picture (a city plan, a district): it becomes this place's own map, under this one",
            ));
        }
        out
    }
}

/// A card that lies over the map.
fn over(children: impl IntoIterator<Item = Node>, width: f32) -> Node {
    card([column(children).gap(4.)]).width(width)
}
