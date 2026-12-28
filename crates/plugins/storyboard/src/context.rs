//! What is needed to write a scene, or a chapter: the plan, the voice, the story so far and the lore.
//! It is gathered from the notes and never made up.

use lorewright_core::note::opening;
use lorewright_core::vault::Target;
use lorewright_core::{Note, Vault, browse};

use crate::lore::{Lore, Without};
use crate::read::{SCENE, STORY, Story, THREAD, VOICE, prose, said, under, words};

/// About how much of the scene before goes in, in words: enough to hear how it left off.
const BEFORE: usize = 300;

/// The fields of a scene that make its plan, in order.
const PLAN: [&str; 7] = [
    "summary",
    "question",
    "turn",
    "point_of_view",
    "people",
    "place",
    "date",
];

/// The fields that name a scene's lore. The point of view is often one of the people too.
const LORE: [&str; 4] = ["point_of_view", "people", "place", "lore"];

pub enum Of {
    Scene(usize),
    /// A chapter of the story, from 0.
    Chapter(usize),
}

pub struct Part {
    /// What a scene's `leave_out` calls it. The plan can't be left out.
    pub name: &'static str,
    /// What the panel says it is.
    pub about: String,
    pub on: bool,
    pub text: String,
}

pub struct Context {
    pub title: String,
    /// Where it is: the story and the chapter.
    pub at: String,
    pub parts: Vec<Part>,
    pub lore: Vec<Lore>,
    /// Notes that the lore's own fields link to, or that a thread is about: each with where it is linked from.
    pub suggested: Vec<(usize, usize)>,
    /// What the scenes leave to be settled, and names with no note.
    pub open: Vec<String>,
    pub unwritten: Vec<String>,
}

/// The end of a text, in whole paragraphs, of about this many words. Always one at least.
fn ending(text: &str, about: usize) -> String {
    let paragraphs: Vec<&str> = text.split("\n\n").filter(|p| !p.trim().is_empty()).collect();
    let (mut n, mut from) = (0, paragraphs.len());
    while from > 0 && (n == 0 || n + words(paragraphs[from - 1]) <= about) {
        from -= 1;
        n += words(paragraphs[from]);
    }
    paragraphs[from..].join("\n\n")
}

/// `summary`, or else how the note's text begins.
fn summary(note: &Note) -> String {
    match said(note, "summary").join(" ") {
        s if s.is_empty() => lorewright_core::note::plain_links(&opening(&note.body, None)),
        s => s,
    }
}

fn line(name: &str, about: &str) -> String {
    match about.is_empty() {
        true => format!("- {name}\n"),
        false => format!("- {name}: {about}\n"),
    }
}

fn plan(vault: &Vault, story: Option<&Story>, scene: usize) -> String {
    let note = &vault.notes[scene];
    let mut out = String::new();
    for f in PLAN {
        let v = said(note, f).join(", ");
        if !v.is_empty() {
            out.push_str(&line(&browse::label(f), &v));
        }
    }
    let name = |i: usize| match story {
        Some(s) => s.name(vault, i),
        None => vault.notes[i].stem.clone(),
    };
    let causes = vault.linked(scene, "caused_by");
    let from: Vec<String> = causes.iter().map(|i| name(*i)).collect();
    let after = story.map(|s| s.scenes()).unwrap_or_default();
    let to: Vec<String> = (after.into_iter())
        .filter(|s| vault.linked(*s, "caused_by").contains(&scene))
        .map(name)
        .collect();
    for (what, which) in [("Caused by", from), ("Leads to", to)] {
        if !which.is_empty() {
            out.push_str(&line(what, &which.join(", ")));
        }
    }
    for v in said(note, "hold_back") {
        out.push_str(&line("Hold back", &v));
    }
    out
}

fn threads(vault: &Vault, scenes: &[usize]) -> String {
    let mut seen = Vec::new();
    for s in scenes {
        for t in vault.linked(*s, "threads") {
            if !seen.contains(&t) {
                seen.push(t);
            }
        }
    }
    seen.iter()
        .map(|t| line(&vault.notes[*t].stem, &summary(&vault.notes[*t])))
        .collect()
}

impl Context {
    pub fn read(vault: &Vault, story: Option<&Story>, of: Of) -> Context {
        let scenes = match (&of, story) {
            (Of::Scene(s), _) => vec![*s],
            (Of::Chapter(c), Some(story)) => story.chapters[*c].scenes.clone(),
            (Of::Chapter(_), None) => Vec::new(),
        };
        let withouts: Vec<Without> = scenes.iter().map(|s| Without::read(vault, *s)).collect();
        // A chapter has whatever any of its scenes has.
        let on = |part: &str| withouts.is_empty() || withouts.iter().any(|w| !w.part(part));
        let name = |i: usize| match story {
            Some(s) => s.name(vault, i),
            None => vault.notes[i].stem.clone(),
        };
        let mut parts = Vec::new();
        let mut add = |name: &'static str, about: String, text: String| {
            if !text.trim().is_empty() {
                let on = name == "Plan" || on(name);
                parts.push(Part {
                    name,
                    about,
                    on,
                    text,
                });
            }
        };

        let mut planned = String::new();
        for s in &scenes {
            if let Of::Chapter(_) = of {
                planned.push_str(&format!("### {}\n\n", name(*s)));
            }
            planned.push_str(&plan(vault, story, *s));
            planned.push('\n');
        }
        let followed = threads(vault, &scenes);
        if !followed.is_empty() {
            planned.push_str(&format!("### Threads\n\n{followed}"));
        }
        add("Plan", "The scene's fields and its threads".into(), planned);

        let voice = story.map(|s| under(&vault.notes[s.index].body, VOICE));
        add("Voice", "From the story's note".into(), voice.unwrap_or_default());

        let order: Vec<usize> = story
            .map(|s| s.placed().map(|p| p.2).collect())
            .unwrap_or_default();
        let place = |s: Option<&usize>| s.and_then(|s| order.iter().position(|x| x == s));
        let (first, last) = (place(scenes.first()), place(scenes.last()));
        if let Some(first) = first {
            let told = |s: &usize| line(&name(*s), &summary_of(vault, *s));
            let earlier: String = order[..first].iter().map(told).collect();
            add(
                "Earlier scenes",
                match first {
                    1 => "Summary of the scene before".to_string(),
                    n => format!("Summaries of {n} scenes before"),
                },
                earlier,
            );
            if let Some(before) = first.checked_sub(1).map(|i| order[i]) {
                let text = ending(&prose(&vault.notes[before]), BEFORE);
                add("Previous scene", format!("The end of {}", name(before)), text);
            }
        }
        let mut written = String::new();
        for s in &scenes {
            let text = prose(&vault.notes[*s]);
            if text.is_empty() {
                continue;
            }
            if let Of::Chapter(_) = of {
                written.push_str(&format!("### {}\n\n", name(*s)));
            }
            written.push_str(&text);
            written.push_str("\n\n");
        }
        add("This scene", "As written so far".into(), written);
        if let Some(next) = last.and_then(|l| order.get(l + 1)) {
            add(
                "Next scene",
                format!("Summary of {}", name(*next)),
                line(&name(*next), &summary_of(vault, *next)),
            );
        }

        let mut lore: Vec<Lore> = Vec::new();
        let mut unwritten: Vec<String> = Vec::new();
        for (s, without) in scenes.iter().zip(&withouts) {
            for f in LORE {
                for i in vault.linked(*s, f) {
                    let one = Lore::read(vault, i, without);
                    match lore.iter_mut().find(|l| l.index == i) {
                        // The same scene naming it twice changes nothing; another scene's may.
                        Some(l) => l.join(&one),
                        None => lore.push(one),
                    }
                }
                for v in vault.notes[*s].values(f) {
                    for t in lorewright_core::note::links(&v) {
                        if vault.resolve_from(*s, &t).is_none() && !unwritten.contains(&t) {
                            unwritten.push(t);
                        }
                    }
                }
            }
        }
        let suggested = suggest(vault, &scenes, &lore);
        let open = scenes
            .iter()
            .flat_map(|s| said(&vault.notes[*s], "to_settle"))
            .collect();

        let title_of = |s: &Story| vault.notes[s.index].stem.clone();
        let (title, at) = match (&of, story) {
            (Of::Scene(s), Some(story)) => {
                let chapter = story
                    .place(*s)
                    .map(|(c, _)| format!(", {c}. {}", story.chapters[c - 1].title));
                (name(*s), title_of(story) + &chapter.unwrap_or_default())
            }
            (Of::Scene(s), None) => (name(*s), String::new()),
            (Of::Chapter(c), Some(story)) => {
                let title = format!("{}. {}", c + 1, story.chapters[*c].title);
                (title, title_of(story))
            }
            (Of::Chapter(_), None) => Default::default(),
        };
        Context {
            title,
            at,
            parts,
            lore,
            suggested,
            open,
            unwritten,
        }
    }

    /// Words of the lore the scene has, and that there are.
    pub fn lore_words(&self) -> (usize, usize) {
        let sizes = self.lore.iter().map(Lore::size);
        sizes.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    }

    /// All of it as one Markdown text.
    pub fn text(&self, vault: &Vault) -> String {
        let mut out = format!("# Context: {}\n", self.title);
        if !self.at.is_empty() {
            out.push_str(&format!("\n{}\n", self.at));
        }
        for p in self.parts.iter().filter(|p| p.on) {
            let head = match p.name {
                "Previous scene" => format!("Previous scene: {}", lower_first(&p.about)),
                name => name.to_string(),
            };
            out.push_str(&format!("\n## {head}\n\n{}\n", p.text.trim()));
        }
        let some: Vec<&Lore> = self.lore.iter().filter(|l| l.on).collect();
        if !some.is_empty() {
            out.push_str("\n## Lore\n");
            for l in some {
                out.push('\n');
                out.push_str(&l.text(&vault.notes[l.index].stem, 3));
            }
        }
        out.push_str("\n## Not settled\n\n");
        for o in &self.open {
            out.push_str(&format!("- {o}\n"));
        }
        for u in &self.unwritten {
            out.push_str(&format!("- {u} has no note yet\n"));
        }
        out.push_str(
            "- Whatever the lore above doesn't say. Don't make it up: add it to the scene's `to_settle`\n",
        );
        out
    }
}

/// `The end of` as it reads after a colon.
fn lower_first(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// What an earlier or later scene is told as. One with no summary is only named: its opening lines would
/// pass for what happens in it.
fn summary_of(vault: &Vault, scene: usize) -> String {
    said(&vault.notes[scene], "summary").join(" ")
}

/// Notes the threads are about, and those the lore's fields link to, that the scene hasn't got.
fn suggest(vault: &Vault, scenes: &[usize], lore: &[Lore]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut offer = |i: usize, from: usize| {
        let n = &vault.notes[i];
        let own = [STORY, THREAD, SCENE].iter().any(|t| n.is_a(t));
        if !own && !lore.iter().any(|l| l.index == i) && !out.iter().any(|(x, _)| *x == i) {
            out.push((i, from));
        }
    };
    for s in scenes {
        for t in vault.linked(*s, "threads") {
            for i in vault.linked(t, "about") {
                offer(i, t);
            }
        }
    }
    for l in lore.iter().filter(|l| l.on) {
        for (field, raw) in &vault.notes[l.index].meta {
            if field == "components" {
                continue;
            }
            for t in lorewright_core::note::links(raw) {
                if let Some(Target::Note(i)) = vault.resolve_from(l.index, &t) {
                    offer(i, l.index);
                }
            }
        }
    }
    out
}
