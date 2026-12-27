//! Loose threads around the open note, in the Generate panel: each can start a run with the real people.

use lorewright_core::ops::Ops;
use lorewright_panel::{Cx, Node, button, column, group, row, text};

use crate::panel::{GeneratePanel, small};

/// How many are shown at once.
const SHOWN: usize = 40;
/// More than this many start folded.
const FEW: usize = 6;

impl GeneratePanel {
    /// Look round the open note again.
    pub(crate) fn find_loose(&mut self, cx: &Cx) {
        let ops = Ops::new(cx.vault, cx.schema, "generate (threads)");
        self.loose = match cx.note {
            Some(n) => self.gens.loose(&ops, &n.stem),
            None => Ok(Vec::new()),
        };
    }

    /// Start the run of the thread at a place in the list.
    pub(crate) fn start_loose(&mut self, at: &str, cx: &mut Cx) {
        let all = self.loose.as_ref().ok();
        let found = all.zip(at.parse::<usize>().ok()).and_then(|(all, i)| all.get(i));
        if let Some(mut req) = found.and_then(|l| l.start.clone()) {
            req.seed = self.seed();
            self.discard();
            self.go(req, cx);
        }
    }

    pub(crate) fn loose_ends(&self) -> Option<Node> {
        let all = match &self.loose {
            Ok(all) if all.is_empty() => return None,
            Ok(all) => all,
            Err(why) => return Some(text(why.as_str()).colour("danger")),
        };
        let mut lines: Vec<Node> = Vec::new();
        for (i, l) in all.iter().take(SHOWN).enumerate() {
            let mut line = vec![small(l.name.as_str()).width(130.), text(l.says.as_str()).grow()];
            if let Some(r) = &l.start {
                let run = r.run.trim_start_matches("gen:");
                line.push(button(format!("loose:{i}"), format!("Generate {run}")).small());
            }
            lines.push(row(line));
        }
        if all.len() > SHOWN {
            lines.push(small(format!("{} more", all.len() - SHOWN)));
        }
        let title = format!("Loose threads ({})", all.len());
        Some(group("loose-threads", title, [column(lines).gap(3.5)]).prop("folded", all.len() > FEW))
    }
}
