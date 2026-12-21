//! A packaged plugin's panel. It has an instance to itself for as long as it is open, because what a
//! panel remembers lives there.
//!
//! [`Panel`] has no way to say "I broke": natively a panel that breaks panics, and whoever draws it
//! shows that with a Restart button. So this does the same, with the plugin's own message.

use std::cell::{Cell, RefCell};
use std::ops::Range;

use lorewright_panel::{Cx, Event, Node, Panel, Request, Saved, Shape, Status};
use wasmtime::component::ResourceAny;

use crate::adapter::{Package, QUICK};
use crate::instance::{Call, Ctx, Instance, Place};
use crate::wire::*;
use crate::wit::exports::lorewright::plugin::panels::GuestPanel;

pub struct Remote {
    of: &'static Package,
    instance: RefCell<Instance>,
    panel: ResourceAny,
    status: Option<Status>,
    unsaved: bool,
    /// What it last gave to keep, and whether anything has happened since.
    saved: RefCell<Saved>,
    stale: Cell<bool>,
}

fn call<'a>(cx: &'a Cx) -> Call<'a> {
    Call {
        note: cx
            .note
            .and_then(|i| cx.vault.notes.get(i))
            .map(|n| n.rel.as_str()),
        ..Call::new(cx.vault, cx.schema, QUICK)
    }
}

impl Remote {
    pub fn open(of: &'static Package, role: &str, cx: &Cx, saved: Saved) -> Remote {
        let call = call(cx);
        let start = || {
            let mut instance = of.start(&Place::of(&call))?;
            let kept = to_saved(saved.clone());
            let panel = instance
                .run(&call, |p, s| {
                    p.lorewright_plugin_panels()
                        .panel()
                        .call_constructor(s, role, &kept)
                })
                .map_err(|e| of.failed(e))?;
            Ok((instance, panel))
        };
        let (instance, panel) = start().unwrap_or_else(|why: String| panic!("{why}"));
        Remote {
            of,
            instance: RefCell::new(instance),
            panel,
            status: None,
            unsaved: false,
            saved: RefCell::new(saved),
            stale: Cell::new(true),
        }
    }

    fn ask<T>(
        &self,
        call: &Call,
        f: impl FnOnce(&GuestPanel<'_>, &mut Ctx, ResourceAny) -> wasmtime::Result<T>,
    ) -> T {
        let out = self.instance.borrow_mut().run(call, |p, s| {
            f(&p.lorewright_plugin_panels().panel(), s, self.panel)
        });
        out.unwrap_or_else(|e| panic!("{}", self.of.failed(e)))
    }

    fn node(&self, list: Vec<crate::wit::exports::lorewright::plugin::panels::Node>) -> Node {
        from_nodes(list).unwrap_or_else(|why| panic!("the plugin '{}' gave {why}", self.of.manifest.id))
    }
}

impl Panel for Remote {
    fn view(&mut self, cx: &Cx) -> Node {
        let shown = self.ask(&call(cx), |p, s, me| p.call_view(s, me));
        self.status = shown.status.map(from_status);
        self.unsaved = shown.unsaved;
        self.node(shown.tree)
    }

    fn layer(&mut self, canvas: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        self.ask(&call(cx), |p, s, me| p.call_layer(s, me, canvas, layer))
            .into_iter()
            .map(from_shape)
            .collect()
    }

    fn rows(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let (from, to) = (range.start as u32, range.end as u32);
        self.ask(&call(cx), |p, s, me| p.call_rows(s, me, list, from, to))
            .into_iter()
            .map(|row| self.node(row))
            .collect()
    }

    fn blob(&mut self, name: &str, cx: &Cx) -> Vec<u8> {
        self.ask(&call(cx), |p, s, me| p.call_blob(s, me, name))
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        self.stale.set(true);
        let event = to_event(event);
        let (requests, redraw) = self.ask(&call(cx), |p, s, me| p.call_event(s, me, &event));
        for r in requests.into_iter().map(from_request) {
            if allowed(&r) {
                cx.request(r);
            }
        }
        if !redraw {
            cx.same();
        }
    }

    fn save(&self) -> Saved {
        if self.stale.replace(false) {
            let nothing = lorewright_core::Vault::empty();
            let kept = self.ask(&Call::new(&nothing, None, QUICK), |p, s, me| p.call_save(s, me));
            *self.saved.borrow_mut() = from_saved(kept);
        }
        self.saved.borrow().clone()
    }

    fn status(&self) -> Option<Status> {
        self.status.clone()
    }

    fn unsaved(&self) -> bool {
        self.unsaved
    }
}

/// Whether a plugin in a sandbox may ask for this. Opening something hands it to another program on
/// the computer, so only web pages, and files of the vault, may be opened.
fn allowed(r: &Request) -> bool {
    match r {
        Request::OpenUrl(url) => ["https://", "http://", "mailto:"]
            .iter()
            .any(|p| url.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p))),
        Request::OpenFile(f) => {
            let path = std::path::Path::new(f);
            !f.contains(['\\', ':'])
                && path
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
        }
        _ => true,
    }
}
