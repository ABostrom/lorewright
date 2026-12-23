//! Conversations: a talk between several people, written part by part in an ordinary note, with the
//! choices that lead from one part to the next.
//!
//! [`read`] takes the note's text apart, [`hear`] works out who is there, who hears each line and what
//! everybody has learned by the end (asking Knowledge, when it is on, what is true and what they already
//! believe), and [`write`] changes the text. [`panel`] is the board, which [`board`] sets out and draws,
//! with [`side`] beside it, [`block`] is a conversation inside another note, and [`cli`] is the commands. The app never writes a word of dialogue: people do, or their
//! agents.

mod block;
mod board;
mod cli;
mod hear;
mod panel;
mod read;
mod side;
mod write;

use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::visibility::{Hidden, Trust};
use lorewright_knowledge_api::{CLAIMS, HOLDS};
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::contract::{Contract, Seat, Use};
use lorewright_plugin::{CheckRule, Command, Hides, Info, Kind, Plugin, note_view};

use hear::{Claims, Fault};

pub struct Conversations;

pub static CONVERSATIONS: Conversations = Conversations;

const ID: &str = "conversations";

impl Plugin for Conversations {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Conversations",
            "Branching conversations between several people: who hears each line, and what each of them learns from it",
            Kind::View,
        )
        .experimental()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![include_str!("../types/conversation.toml")]
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(
                note_view::NAME,
                note_view::VERSION,
                "Draws a conversation block as a picture",
            )
            .answer(&note_view::DRAW, |seat, block| {
                block::draw(&block.text, seat, block.note.clone(), seat.reader == Trust::Full)
            }),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn recipes(&self) -> &'static str {
        cli::RECIPES
    }

    fn uses(&self) -> Vec<Use> {
        vec![
            CLAIMS.used("Whether what is said is a lie"),
            HOLDS.used("What each listener already believes"),
        ]
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&NOWHERE, &UNREACHED, &ABSENT, &LOST, &NoClaim]
    }

    fn hides(&self) -> Option<Hides> {
        Some(&hidden)
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("folder", "Folder for new conversations", SettingKind::Text, "")
                .help("empty: where most conversations are already, or else Conversations"),
            Setting::new(
                "private",
                "Keep new conversations off the public website",
                SettingKind::Flag,
                "true",
            )
            .help("a new conversation gets publish: false"),
        ]
    }
}

/// For the players: what a line gives away, who listens in secret, and lines somebody overhears.
fn hidden(body: &str) -> Vec<Hidden> {
    let mut out = Vec::new();
    // The rest of a hidden line's words, up to the next empty one.
    let mut inside = false;
    for l in lorewright_core::note::prose_lines(body) {
        let text = l.text.trim();
        let gives_away = matches!(read::field(text), Some(("tells" | "listens", _)));
        inside = !text.is_empty()
            && match read::speech(text) {
                Some(say) => !say.overheard.is_empty(),
                None => inside,
            };
        if gives_away || inside {
            out.push(Hidden::new(l.number - 1..l.number, Trust::Shared));
        }
    }
    out
}

/// A rule that reports one kind of [`Fault`].
struct Faults {
    kind: &'static str,
    of: fn(&Fault) -> Option<&str>,
}

static NOWHERE: Faults = Faults {
    kind: "way to no part",
    of: |f| match f {
        Fault::Nowhere(why) => Some(why),
        _ => None,
    },
};

static UNREACHED: Faults = Faults {
    kind: "part nothing leads to",
    of: |f| match f {
        Fault::Unreached(why) => Some(why),
        _ => None,
    },
};

static ABSENT: Faults = Faults {
    kind: "speaks without being there",
    of: |f| match f {
        Fault::Absent(why) => Some(why),
        _ => None,
    },
};

static LOST: Faults = Faults {
    kind: "tells with no speaker",
    of: |f| match f {
        Fault::Lost(why) => Some(why),
        _ => None,
    },
};

/// Every conversation's faults, worked out once for all the rules.
struct Found(Vec<(String, usize, Fault)>);

impl Rule for Faults {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let found = cx.shared(|v| {
            let of = |i: usize| {
                let rel = &v.notes[i].rel;
                hear::faults(v, i)
                    .into_iter()
                    .map(|(line, f)| (rel.clone(), line, f))
            };
            Found(hear::all(v).flat_map(of).collect())
        });
        for (rel, line, fault) in &found.0 {
            if let Some(why) = (self.of)(fault) {
                out.push(Finding::new(rel, format!("line {line}: {why}")));
            }
        }
    }
}

/// A line that tells a claim nobody has written.
struct NoClaim;

impl Rule for NoClaim {
    fn kind(&self) -> &'static str {
        "tells an unknown claim"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let mut talks = hear::all(cx.vault).peekable();
        if talks.peek().is_none() {
            return;
        }
        let claims = Claims::of(&Seat::new(cx.vault, Some(cx.schema)));
        // Without Knowledge there are no claims to look for.
        if claims.is_empty() {
            return;
        }
        for i in talks {
            for (line, link) in hear::missing_claims(cx.vault, i, &claims) {
                let why = format!("line {line}: tells [[{link}]], and there is no such claim");
                out.push(Finding::new(&cx.vault.notes[i].rel, why));
            }
        }
    }
}
