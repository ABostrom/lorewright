//! A packaged plugin's panel. It has an instance to itself for as long as it is open, because what a
//! panel remembers lives there.
//!
//! [`Panel`] has no way to say "I broke": natively a panel that breaks panics, and whoever draws it
//! shows that with a Restart button. So this does the same, with the plugin's own message.

use std::cell::{Cell, RefCell};
use std::ops::Range;

use lorewright_panel::{
    Cx, Event, MOST_BYTES, MOST_SHAPES, Node, Panel, Request, Saved, Shape, Status, may_open, may_visit,
};
use lorewright_plugin::Plugin;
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
        note: cx.note.map(|n| n.rel.as_str()),
        around: Some(cx.around()),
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

    /// A request, if a plugin in a sandbox may make it.
    fn vet(&self, r: Request, cx: &Cx) -> Result<Request, String> {
        match r {
            Request::Change { key, change } => Ok(Request::Change {
                key,
                change: self.of.vetted(cx.vault, change)?,
            }),
            Request::OpenUrl(url) if !may_visit(&url) => Err(format!("{url} isn't a web address")),
            Request::OpenFile(f) if !may_open(&f) => Err(format!("{f} isn't a document in the vault")),
            r => Ok(r),
        }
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
        let mut shapes = self.ask(&call(cx), |p, s, me| p.call_layer(s, me, canvas, layer));
        if shapes.len() > MOST_SHAPES {
            let line = format!(
                "{} shapes in the layer '{layer}'; {MOST_SHAPES} are drawn",
                shapes.len()
            );
            crate::note_log(self.of.info().id, line);
            shapes.truncate(MOST_SHAPES);
        }
        shapes.into_iter().map(from_shape).collect()
    }

    fn rows(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let (from, to) = (range.start as u32, range.end as u32);
        let mut rows = self.ask(&call(cx), |p, s, me| p.call_rows(s, me, list, from, to));
        rows.truncate(range.len());
        rows.into_iter().map(|row| self.node(row)).collect()
    }

    fn keys(&mut self, list: &str, range: Range<usize>, cx: &Cx) -> Vec<String> {
        let (from, to) = (range.start as u32, range.end as u32);
        let mut keys = self.ask(&call(cx), |p, s, me| p.call_keys(s, me, list, from, to));
        keys.truncate(range.len());
        keys
    }

    fn blob(&mut self, name: &str, cx: &Cx) -> Vec<u8> {
        let bytes = self.ask(&call(cx), |p, s, me| p.call_blob(s, me, name));
        if bytes.len() > MOST_BYTES {
            let line = format!(
                "the picture '{name}' is {} MB, too large to draw",
                bytes.len() >> 20
            );
            crate::note_log(self.of.info().id, line);
            return Vec::new();
        }
        bytes
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        self.stale.set(true);
        let event = to_event(event);
        let (requests, redraw) = self.ask(&call(cx), |p, s, me| p.call_event(s, me, &event));
        for r in requests.into_iter().map(from_request) {
            match self.vet(r, cx) {
                Ok(r) => cx.request(r),
                Err(why) => cx.say_error(why),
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
