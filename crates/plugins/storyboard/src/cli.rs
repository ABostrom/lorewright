//! `stories` lists the stories, and `story` works on one.

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::{Value as Json, json};

use crate::context::{Context, Of};
use crate::read::{SCENE, STORY, Story, full_text, prose, said, stories, to_settle, words};
use crate::write;

type Res = Result<String, String>;

const GROUP: &str = "Stories";

pub const RECIPES: &str = "\
lorewright story outline \"The Ninth Bell\"       # its chapters and scenes, with how much is written
lorewright story context \"Low Tide\"             # all there is to read before writing one scene
lorewright story text \"The Ninth Bell\"          # the story so far as one text";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new(
            "stories",
            "the stories, with their scenes and words",
            &run_stories,
        )
        .group(GROUP)
        .args(Args::new(&StoriesArgs::command)),
        Command::new(
            "story",
            "<outline|context|text|settle|new|add-chapter|add-scene|add-thread|move-scene>: read a story, or add to it",
            &run_story,
        )
        .effect(Effect::Reads)
        .group(GROUP)
        .args(Args::new(&StoryArgs::command).effects(&[
            ("new", Effect::Writes),
            ("add-chapter", Effect::Writes),
            ("add-scene", Effect::Writes),
            ("move-scene", Effect::Writes),
            ("add-thread", Effect::Writes),
        ])),
    ]
}

/// The vault's stories, each with how many chapters, scenes and words it has.
#[derive(Parser)]
#[command(
    name = "stories",
    after_help = "Examples:\n  lorewright stories\n  lorewright stories --json"
)]
struct StoriesArgs {}

/// Work on one story: a note with chapters, each with its scenes in order. A scene is a note with its
/// plan in its fields and its prose in its text.
#[derive(Parser)]
#[command(
    name = "story",
    after_help = "Examples:\n  lorewright story new \"The Ninth Bell\"\n  lorewright story add-scene \"The Ninth Bell\" \"Low Tide\" --chapter \"The Harbour\"\n  lorewright story context \"Low Tide\"\n  lorewright story text \"The Ninth Bell\""
)]
struct StoryArgs {
    #[command(subcommand)]
    what: What,
}

#[derive(Subcommand)]
enum What {
    /// The chapters and scenes in order, with each scene's summary and words.
    Outline {
        /// The story.
        story: String,
    },
    /// What to read before writing a scene or a chapter: the plan, the voice, the story so far and the
    /// lore. Notes, headings and parts in the scene's `leave_out` stay out of it.
    Context {
        /// The scene, or the story with `--chapter`.
        note: String,
        /// A chapter of the story, by its name or its number.
        #[arg(long, value_name = "chapter")]
        chapter: Option<String>,
    },
    /// The whole story in reading order, as Markdown.
    Text {
        /// The story.
        story: String,
    },
    /// What the story's scenes list in `to_settle`.
    Settle {
        /// The story.
        story: String,
    },
    /// Start a story, in a folder of its own.
    New {
        /// The story's name.
        name: String,
    },
    /// Add a chapter after the others.
    AddChapter {
        /// The story.
        story: String,
        /// The chapter's name.
        name: String,
    },
    /// Move a scene to the end of a chapter, before another scene, or out of the chapters.
    MoveScene {
        /// The scene.
        scene: String,
        /// To the end of this chapter, by its name or its number.
        #[arg(long, value_name = "chapter", required_unless_present_any = ["before", "no_chapter"])]
        chapter: Option<String>,
        /// Before this scene.
        #[arg(long, value_name = "scene", conflicts_with = "chapter")]
        before: Option<String>,
        /// Out of every chapter. It stays in the story.
        #[arg(long, conflicts_with_all = ["chapter", "before"])]
        no_chapter: bool,
    },
    /// Add a scene, at the end of a chapter if one is given.
    AddScene {
        /// The story.
        story: String,
        /// The scene's name.
        name: String,
        /// The chapter, by its name or its number. A name that is new adds a chapter.
        #[arg(long, value_name = "chapter")]
        chapter: Option<String>,
    },
    /// Add a thread: something the story follows from scene to scene.
    AddThread {
        /// The story.
        story: String,
        /// The thread's name.
        name: String,
    },
}

fn find(cx: &CommandCx, name: &str) -> Result<Story, String> {
    let i = cx.find(name)?;
    let note = &cx.vault.notes[i];
    match note.is_a(STORY) {
        true => Ok(Story::read(cx.vault, i)),
        false => Err(format!("{} is a note, but not a story", note.stem)),
    }
}

fn length(vault: &Vault, scene: usize) -> usize {
    words(&prose(&vault.notes[scene]))
}

fn total(vault: &Vault, story: &Story) -> usize {
    story.placed().map(|p| length(vault, p.2)).sum()
}

fn run_stories(cx: &CommandCx, args: &[String]) -> Res {
    let StoriesArgs {} = cx.parse(args)?;
    let v = cx.vault;
    let all: Vec<Story> = stories(v).into_iter().map(|i| Story::read(v, i)).collect();
    if cx.json {
        let each = all.iter().map(|s| {
            let n = &v.notes[s.index];
            json!({ "note": n.rel, "name": n.stem, "chapters": s.chapters.len(),
                "scenes": s.scenes().len(), "words": total(v, s) })
        });
        return Ok(json!({ "stories": each.collect::<Vec<_>>() }).to_string());
    }
    if all.is_empty() {
        return Ok("No stories. Start one with: lorewright story new \"<name>\"".into());
    }
    let line = |s: &Story| {
        format!(
            "{}  ({} chapters, {} scenes, {} words)",
            v.notes[s.index].stem,
            s.chapters.len(),
            s.scenes().len(),
            total(v, s)
        )
    };
    Ok(all.iter().map(line).collect::<Vec<_>>().join("\n"))
}

fn run_story(cx: &CommandCx, args: &[String]) -> Res {
    match cx.parse::<StoryArgs>(args)?.what {
        What::Outline { story } => outline(cx, &find(cx, &story)?),
        What::Context { note, chapter } => context(cx, &note, chapter),
        What::Text { story } => text(cx, &find(cx, &story)?),
        What::Settle { story } => settle(cx, &find(cx, &story)?),
        What::New { name } => make(cx, &name, |ops| write::new_story(ops, &name)),
        What::AddScene { story, name, chapter } => {
            let story = find(cx, &story)?;
            let to = match &chapter {
                None => write::Listed::Nowhere,
                Some(c) => match story.chapter(c) {
                    Ok(at) => write::Listed::Chapter(at),
                    // A number is a chapter there is, never the name of a new one.
                    Err(why) if c.trim().parse::<usize>().is_ok() || c.trim().is_empty() => return Err(why),
                    Err(_) => write::Listed::New(c),
                },
            };
            make(cx, &name, |ops| write::new_scene(ops, &story, &name, to))
        }
        What::AddChapter { story, name } => {
            let story = find(cx, &story)?;
            let label = format!("new: {}", name.trim());
            cx.report_change(&label, |ops| write::new_chapter(ops, &story, &name))
        }
        What::MoveScene {
            scene,
            chapter,
            before,
            no_chapter: _,
        } => {
            let i = cx.find(&scene)?;
            let name = &cx.vault.notes[i].stem;
            let story = Story::of(cx.vault, i).filter(|s| s.scenes().contains(&i));
            let story = story.ok_or_else(|| format!("{name} is no scene of a story"))?;
            let to = match (chapter, before) {
                (Some(c), _) => write::To::End(story.chapter(&c)?),
                (_, Some(b)) => write::To::Before(cx.find(&b)?),
                _ => write::To::Nowhere,
            };
            cx.report_change(&format!("move {name}"), |ops| {
                write::move_scene(ops, &story, i, to)
            })
        }
        What::AddThread { story, name } => {
            let story = find(cx, &story)?;
            make(cx, &name, |ops| write::new_thread(ops, &story, &name))
        }
    }
}

fn make(cx: &CommandCx, name: &str, f: impl FnOnce(&mut Ops) -> Res) -> Res {
    cx.report_change(&format!("new: {}", name.trim()), |ops| f(ops).map(|_| ()))
}

fn scene_json(vault: &Vault, scene: usize) -> Json {
    let n = &vault.notes[scene];
    json!({ "note": n.rel, "name": n.stem, "summary": said(n, "summary").join(" "), "words": length(vault, scene) })
}

fn outline(cx: &CommandCx, story: &Story) -> Res {
    let v = cx.vault;
    let home = &v.notes[story.index];
    let names = |all: &[usize]| all.iter().map(|i| v.notes[*i].stem.clone()).collect::<Vec<_>>();
    if cx.json {
        let of = |all: &[usize]| all.iter().map(|s| scene_json(v, *s)).collect::<Vec<_>>();
        let chapters = story.chapters.iter();
        let chapters = chapters.map(|c| json!({ "title": c.title, "scenes": of(&c.scenes) }));
        return Ok(
            json!({ "note": home.rel, "name": home.stem, "words": total(v, story),
            "chapters": chapters.collect::<Vec<_>>(), "no_chapter": of(&story.loose),
            "threads": names(&story.threads) })
            .to_string(),
        );
    }
    let line = |s: &usize| {
        let written = match length(v, *s) {
            0 => "not written".to_string(),
            n => format!("{n} words"),
        };
        let about = said(&v.notes[*s], "summary").join(" ");
        let about = if about.is_empty() {
            about
        } else {
            format!(": {about}")
        };
        format!("  {}  ({written}){about}", story.name(v, *s))
    };
    let mut out = vec![format!("{}  ({} words)", home.stem, total(v, story))];
    for (i, c) in story.chapters.iter().enumerate() {
        out.push(format!("{}. {}", i + 1, c.title));
        out.extend(c.scenes.iter().map(line));
    }
    if !story.loose.is_empty() {
        out.push("No chapter".into());
        out.extend(story.loose.iter().map(line));
    }
    if !story.threads.is_empty() {
        out.push(format!("Threads: {}", names(&story.threads).join(", ")));
    }
    Ok(out.join("\n"))
}

fn context(cx: &CommandCx, name: &str, chapter: Option<String>) -> Res {
    let v = cx.vault;
    let i = cx.find(name)?;
    let note = &v.notes[i];
    let found = match chapter {
        Some(chapter) => {
            let story = find(cx, name)?;
            let at = story.chapter(&chapter)?;
            Context::read(v, Some(&story), Of::Chapter(at))
        }
        None if note.is_a(SCENE) => Context::read(v, Story::of(v, i).as_ref(), Of::Scene(i)),
        None if note.is_a(STORY) => return Err("a story needs --chapter; or name one of its scenes".into()),
        None => return Err(format!("{} is a note, but not a scene", note.stem)),
    };
    let text = found.text(v);
    if !cx.json {
        return Ok(text.trim_end().into());
    }
    let parts = found
        .parts
        .iter()
        .map(|p| json!({ "name": p.name, "on": p.on, "words": words(&p.text) }));
    let lore = found.lore.iter().map(|l| {
        let (has, all) = l.size();
        let without = l.sections.iter().filter(|s| !s.on).map(|s| s.title.as_str());
        json!({ "note": v.notes[l.index].rel, "name": v.notes[l.index].stem, "on": l.on, "words": has,
            "of": all, "without": without.collect::<Vec<_>>() })
    });
    let suggested = (found.suggested.iter())
        .map(|(n, from)| json!({ "note": v.notes[*n].rel, "from": v.notes[*from].stem }));
    Ok(
        json!({ "title": found.title, "words": words(&text), "parts": parts.collect::<Vec<_>>(),
        "lore": lore.collect::<Vec<_>>(), "suggested": suggested.collect::<Vec<_>>(),
        "to_settle": found.open, "no_note": found.unwritten, "text": text })
        .to_string(),
    )
}

fn text(cx: &CommandCx, story: &Story) -> Res {
    let (text, empty) = full_text(cx.vault, story);
    let empty: Vec<String> = empty.iter().map(|s| story.name(cx.vault, *s)).collect();
    if cx.json {
        return Ok(
            json!({ "text": text, "words": total(cx.vault, story), "not_written": empty }).to_string(),
        );
    }
    if !empty.is_empty() && !cx.quiet {
        cx.warn(format!("Not written yet: {}", empty.join(", ")));
    }
    Ok(text.trim_end().into())
}

fn settle(cx: &CommandCx, story: &Story) -> Res {
    let all = to_settle(cx.vault, story);
    if cx.json {
        let each = all
            .iter()
            .map(|(s, what)| json!({ "scene": cx.vault.notes[*s].rel, "text": what }));
        return Ok(json!({ "to_settle": each.collect::<Vec<_>>() }).to_string());
    }
    if all.is_empty() {
        return Ok("Nothing to settle.".into());
    }
    let line = |(s, what): &(usize, String)| format!("{}: {what}", story.name(cx.vault, *s));
    Ok(all.iter().map(line).collect::<Vec<_>>().join("\n"))
}
