//! Lessons of users and shops (P19 Part 1 Milestone 3, ADR 0385): a lesson
//! is a file (`.emblesson`, TOML) that goes in and out as the other assets
//! of the user (`assets.rs`). It has the text of a topic and the steps of a
//! step file (`steps.rs`).
//!
//! A lesson can come from anybody, so it can do little:
//!
//! - It only shows and marks: a lesson of this kind has no **Do It for Me**
//!   ([`super::Lesson::can_do`]). The user does each step.
//! - Its commands are commands of the design ([`allowed`]): none that writes
//!   a file, sends, runs a script or changes the keys or the options.
//! - It opens only start designs and samples of the program, and names no
//!   file.
//! - Its text, its steps and its numbers have limits, so it takes no time.
//!
//! A file that is not so is refused with the reason, when it comes in and
//! when it is read.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use serde::Deserialize;

use crate::help::{Block, Card, Group, Span, Topic};
use crate::i18n::{fill, tr};
use crate::ribbon::{Cmd, RibbonTab};
use crate::steps::{Step, Steps};

/// The extension of a lesson file.
pub const EXTENSION: &str = "emblesson";
/// The folder of the lessons, next to the settings file and in a package.
pub const FOLDER: &str = "lessons";
/// The id of a lesson of the user starts with this (no id of the program
/// does).
const PREFIX: &str = "my-lesson-";

const MAX_BYTES: usize = 200_000;
const MAX_LESSONS: usize = 200;
const MAX_STEPS: usize = 300;
/// The text of a lesson: the longest topic of the program has less.
const MAX_BODY: usize = 60_000;
/// The parts (bold, links, code) of its text: the window draws all of them.
const MAX_SPANS: usize = 3000;
const MAX_POINTS: usize = 1000;
const MAX_TEXT: usize = 400;
const MAX_MM: f64 = 1000.0;

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    title: String,
    #[serde(default)]
    minutes: Option<u32>,
    /// The topic, in the Markdown of the help, with numbered items under
    /// `##` headings.
    text: String,
    #[serde(default)]
    machine_back: bool,
    step: Vec<Step>,
}

/// A lesson of the user.
#[derive(Clone)]
pub struct Shared {
    pub topic: Topic,
    machine_back: bool,
    step: Vec<Step>,
}

impl Shared {
    pub fn steps(&self) -> Steps {
        Steps {
            machine_back: self.machine_back,
            step: self.step.clone(),
        }
    }
}

thread_local! {
    /// The lessons of the user. (The program shows its windows on one
    /// thread; each test has its own list.)
    static ALL: RefCell<Option<Rc<Vec<Shared>>>> = const { RefCell::new(None) };
}

/// The folder of the lessons. The tests do not read the folder of the user.
pub fn dir() -> Option<std::path::PathBuf> {
    if cfg!(test) {
        return None;
    }
    crate::workspace::settings_path()?.parent().map(|d| d.join(FOLDER))
}

/// The lessons of the user: the folder is read one time ([`forget`]).
pub fn all() -> Rc<Vec<Shared>> {
    if let Some(l) = ALL.with(|a| a.borrow().clone()) {
        return l;
    }
    let l = Rc::new(dir().map(|d| read_folder(&d)).unwrap_or_default());
    ALL.with(|a| *a.borrow_mut() = Some(l.clone()));
    l
}

/// Reads the folder `dir` again (new files are in it).
pub fn read_again(dir: &Path) {
    let l = Rc::new(read_folder(dir));
    ALL.with(|a| *a.borrow_mut() = Some(l));
}

/// `id` is a lesson of the user.
pub fn is_own(id: &str) -> bool {
    id.starts_with(PREFIX)
}

pub fn find(id: &str) -> Option<Shared> {
    if !id.starts_with(PREFIX) {
        return None;
    }
    all().iter().find(|s| s.topic.id == id).cloned()
}

fn read_folder(dir: &Path) -> Vec<Shared> {
    let Ok(files) = emb_geom::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = files
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
        .collect();
    paths.sort();
    paths.truncate(MAX_LESSONS);
    let small = |p: &Path| emb_geom::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES as u64);
    let mut out: Vec<Shared> = Vec::new();
    for p in paths.iter().filter(|p| small(p)) {
        let Some(s) = emb_geom::fs::read(p).ok().and_then(|b| read(&b).ok()) else {
            continue;
        };
        // Two files with one title: one of them shows.
        if out.iter().all(|o| o.topic.id != s.topic.id) {
            out.push(s);
        }
    }
    out
}

/// The title in the bytes of a lesson file.
pub fn title(bytes: &[u8]) -> Option<String> {
    let f: File = toml::from_str(std::str::from_utf8(bytes).ok()?).ok()?;
    Some(f.title.trim().to_string())
}

/// The file with another title.
pub fn with_title(bytes: &[u8], title: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut done = false;
    let lines = text.lines().map(|l| {
        let key = l.split_once('=').is_some_and(|(k, _)| k.trim() == "title");
        if key && !done {
            done = true;
            format!("title = {}", toml::Value::String(title.into()))
        } else {
            l.to_string()
        }
    });
    let out = lines.collect::<Vec<_>>().join("\n") + "\n";
    (self::title(out.as_bytes()).as_deref() == Some(title)).then(|| out.into_bytes())
}

/// The commands that a lesson of a user can ask for: the work on the
/// design. The File menu and the tabs **Output** and **Help** are not in
/// it, nor what writes files of the user, starts another program or a
/// script, or locks the program.
fn allowed(cmd: Cmd, tab: RibbonTab) -> bool {
    let of_the_design = !matches!(tab, RibbonTab::Output | RibbonTab::Help);
    let never = matches!(
        cmd,
        Cmd::Scripts
            | Cmd::Kiosk
            | Cmd::Options
            | Cmd::ChangeShortcuts
            | Cmd::Assets
            | Cmd::Library
            | Cmd::EditPictureOutside
            | Cmd::ThreadCharts
            | Cmd::MyMachines
            | Cmd::MyHoops
            | Cmd::Alphabets
            | Cmd::SaveClipart
            | Cmd::SaveAsTemplate
            | Cmd::SaveDecoration
            | Cmd::SavePicture
            | Cmd::ExportSvg
            | Cmd::ExportOutlines
            | Cmd::ExportInkstitch
            | Cmd::CutterFile
            | Cmd::PatternSheet
            | Cmd::CrossChart
            | Cmd::StoneTemplate
            | Cmd::OutputHoopings
            | Cmd::HoopTemplate
            | Cmd::FontTestSheet
            | Cmd::Turntable
            // The settings and the files of the user.
            | Cmd::ImportChart
            | Cmd::Toggle(crate::ribbon::Flag::DarkMode)
            | Cmd::ResetPanels
            | Cmd::Sketch(crate::ribbon::SketchCmd::Keys)
    );
    of_the_design
        && !never
        && !crate::ribbon::file_commands()
            .iter()
            .any(|(c, _)| *c == cmd && !quick(*c))
}

/// Undo and Redo are at the File button, and change only the design.
fn quick(cmd: Cmd) -> bool {
    matches!(cmd, Cmd::Undo | Cmd::Redo)
}

/// Reads and checks a lesson file.
pub fn read(bytes: &[u8]) -> Result<Shared, String> {
    if bytes.len() > MAX_BYTES {
        return Err(tr("The lesson is too large.").into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| tr("The file is no text.").to_string())?;
    let f: File = toml::from_str(text).map_err(|e| e.to_string())?;
    let title = f.title.trim();
    if title.is_empty() || title.chars().count() > 80 || title.chars().any(char::is_control) {
        return Err(tr("The lesson needs a title of 1 to 80 characters.").into());
    }
    if f.step.is_empty() || f.step.len() > MAX_STEPS {
        return Err(fill("A lesson has 1 to {} steps.", &[&MAX_STEPS]));
    }
    for (i, s) in f.step.iter().enumerate() {
        check_step(s).map_err(|e| fill("Step {}: {}", &[&(i + 1), &e]))?;
    }
    let topic = Topic {
        id: format!("{PREFIX}{}", slug(title)),
        title: title.to_string(),
        group: Group::Tutorials,
        keywords: Vec::new(),
        body: format!("# {title}\n\n{}", f.text.replace("\r\n", "\n").trim()),
        card: Card {
            minutes: f.minutes.filter(|m| *m <= 999),
            ..Default::default()
        },
    };
    check_text(&topic.body)?;
    let shared = Shared {
        topic,
        machine_back: f.machine_back,
        step: f.step,
    };
    // The stages and the texts agree (as the lessons of the program).
    super::Lesson::of_shared(&shared, 0)?;
    Ok(shared)
}

/// The title as an id: letters and digits, the rest as "-".
fn slug(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

fn check_step(s: &Step) -> Result<(), String> {
    if s.font_file.is_some() || s.picture.is_some() || s.check_only {
        return Err(tr("font_file, picture and check_only are only for the tests of the program.").into());
    }
    let expect = s.expect.clone().unwrap_or_default();
    let texts = [
        &s.open, &s.tab, &s.command, &s.thread, &s.key, &s.button, &s.unfold, &s.field,
    ]
    .into_iter()
    .chain([
        &s.close,
        &s.text,
        &s.panel,
        &s.part,
        &expect.shows,
        &expect.window,
        &expect.on,
    ])
    .flatten()
    .chain(s.set.iter().flatten())
    .chain(s.choose.iter().flatten())
    .chain(s.item.iter().map(|(h, _)| h));
    for t in texts {
        if t.chars().count() > MAX_TEXT {
            return Err(tr("A text is too long.").into());
        }
    }
    let points = s.clicks.iter().flatten().copied();
    let points = points
        .chain(s.click.iter().flatten().copied())
        .chain(s.drag.iter().flatten().flatten().copied())
        .chain(s.around.iter().flatten().flatten().copied());
    if points.clone().any(|v| !(v.is_finite() && v.abs() <= MAX_MM)) {
        return Err(fill("A point is more than {} mm from the center.", &[&MAX_MM]));
    }
    if s.clicks.len() > MAX_POINTS || s.clicks.iter().any(|p| !(2..=3).contains(&p.len())) {
        return Err(tr("The points of clicks are [x, y] or [x, y, 1].").into());
    }
    if let Some(name) = &s.open
        && crate::samples::design(name).is_none()
    {
        return Err(fill("The program has no start design \"{}\".", &[name]));
    }
    if let Some(place) = &s.command {
        let here: Vec<&str> = place.split(" > ").map(tr).collect();
        let (cmd, tab, _) = crate::steps::command_at(&here)?;
        if !allowed(cmd, tab) && !quick(cmd) {
            return Err(fill("A lesson of a user cannot use the command \"{}\".", &[place]));
        }
    }
    if let Some(k) = &s.key
        && !["Enter", "Escape", "Delete", "Tab"].contains(&k.as_str())
    {
        return Err(fill("A lesson cannot use the key \"{}\".", &[k]));
    }
    Ok(())
}

/// The links of the text go to topics, and its pictures are samples of the
/// program.
fn check_text(body: &str) -> Result<(), String> {
    if body.chars().count() > MAX_BODY {
        return Err(tr("The lesson is too large.").into());
    }
    let mut texts = Vec::new();
    for b in crate::help::blocks(body) {
        match b {
            Block::Picture(_, name) => {
                let sample = name.strip_prefix(crate::samples::LINK);
                if sample.is_none_or(|n| crate::samples::design(n).is_none()) {
                    return Err(fill("The program has no sample \"{}\".", &[&name]));
                }
            }
            Block::Heading(_, t) | Block::Para(t) => texts.push(t),
            Block::List(_, items) => texts.extend(items),
            Block::Table(rows) => texts.extend(rows.into_iter().flatten()),
            Block::Code(_) => {}
        }
    }
    let spans: Vec<Span> = texts.iter().flat_map(|t| crate::help::spans(t)).collect();
    if spans.len() > MAX_SPANS {
        return Err(tr("The lesson is too large.").into());
    }
    for s in spans {
        if let Span::Picture(_, id) | Span::Link(_, id) = s
            && let Some(name) = id.strip_prefix(crate::samples::LINK)
            && crate::samples::design(name).is_none()
        {
            return Err(fill("The program has no sample \"{}\".", &[&name]));
        }
    }
    Ok(())
}

/// Puts `list` in the place of the lessons of the folder.
#[cfg(test)]
pub fn set_for_test(list: Vec<Shared>) {
    ALL.with(|a| *a.borrow_mut() = Some(Rc::new(list)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of the topic "Write your own lesson".
    pub fn example() -> String {
        let topics = crate::help::file_topics("en");
        let t = topics.iter().find(|t| t.id == "own-lessons").unwrap();
        crate::help::blocks(&t.body)
            .into_iter()
            .find_map(|b| match b {
                Block::Code(c) => Some(c),
                _ => None,
            })
            .unwrap()
    }

    fn error(text: &str) -> String {
        read(text.as_bytes()).err().unwrap_or_default()
    }

    /// The example of the help is a lesson: it is in the list of the
    /// tutorials, it starts, and it has no Do It for Me.
    #[test]
    fn the_example_of_the_help_is_a_lesson() {
        let s = read(example().as_bytes()).unwrap();
        let id = s.topic.id.clone();
        set_for_test(vec![s]);
        let all = crate::help::all_topics(&crate::test_util::ready_context());
        let list = all.iter().find(|t| t.id == crate::help::TUTORIALS_ID).unwrap();
        assert!(list.body.contains(&format!("({id})")) && list.body.contains(&format!("lesson:{id}")));
        let mut h = crate::test_util::Harness::empty();
        h.st.start_lesson(&id, 0);
        assert!(h.st.lesson.is_some(), "{}", h.st.message);
        for _ in 0..6 {
            h.frame(Vec::new());
        }
        let l = h.st.lesson.as_ref().unwrap();
        assert!(!l.can_do());
        assert!(l.len() >= 2);
        set_for_test(Vec::new());
    }

    /// What a lesson of a user cannot do.
    #[test]
    fn a_lesson_cannot_do_harm() {
        let good = example();
        assert_eq!(error(&good), "");
        for (add, why) in [
            ("command = \"File > Save\"", "no command"),
            ("command = \"Output > Output Files > Output Design\"", ""),
            ("command = \"Output > Automate > Scripts\"", ""),
            ("font_file = \"C:/x.ttf\"", "font_file"),
            ("open = \"C:/secret.embproj\"", "no start design"),
            ("click = [1e9, 0.0]", "1000 mm"),
            ("click = [nan, 0.0]", "1000 mm"),
            ("key = \"F4\"", "F4"),
            ("shell = \"rm\"", "shell"),
            ("command = \"View > Workspace > Dark Mode\"", ""),
            ("command = \"Color > Thread Chart > Import Chart\"", "cannot use"),
        ] {
            let e = error(&format!("{good}\n[[step]]\n{add}\n"));
            assert!(!e.is_empty() && e.contains(why), "{add}: {e:?}");
        }
        let many = format!("{good}{}", "\n[[step]]\nkey = \"Enter\"\n".repeat(MAX_STEPS));
        assert!(error(&many).contains("300"));
        let long = format!("{good}\n[[step]]\ntype = \"{}\"\n", "x".repeat(MAX_TEXT + 1));
        assert!(error(&long).contains("too long"));
        assert!(!error(&"x".repeat(MAX_BYTES + 1)).is_empty());
        // A text that would hold the window at each frame.
        for part in ["![", "[[", "**a**", "word "] {
            let body = part.repeat(100_000 / part.len());
            let e = error(&good.replacen("## Draw the dot", &format!("{body}\n\n## Draw the dot"), 1));
            assert_eq!(e, "The lesson is too large.", "{part}");
        }
        assert!(!error("title = \"\"\ntext = \"\"\nstep = []").is_empty());
    }

    /// Each command of the ribbon that opens a dialog of the system or
    /// leaves the design is refused.
    #[test]
    fn the_commands_of_a_lesson_work_on_the_design() {
        for (cmd, tab, panel) in crate::ribbon::all_commands() {
            if allowed(cmd, tab) {
                let name = format!("{cmd:?}");
                for word in [
                    "Export",
                    "Send",
                    "Output",
                    "Script",
                    "Save",
                    "Batch",
                    "Email",
                    "Elsewhere",
                    "Update",
                ] {
                    assert!(!name.contains(word), "{name} on {tab:?} {panel}");
                }
            }
        }
    }

    /// Another title keeps the rest of the file.
    #[test]
    fn a_lesson_gets_another_title() {
        let new = with_title(example().as_bytes(), "My \"new\" one").unwrap();
        let s = read(&new).unwrap();
        assert_eq!(s.topic.title, "My \"new\" one");
        assert_eq!(title(&new).unwrap(), "My \"new\" one");
    }

    /// Random changes of the bytes: an error or a lesson, never a panic.
    #[test]
    fn a_damaged_file_does_no_harm() {
        let good = example().into_bytes();
        let mut seed = 7_u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..1500 {
            let mut b = good.clone();
            for _ in 0..1 + next(6) {
                let i = next(b.len());
                match next(3) {
                    0 => b[i] = next(256) as u8,
                    1 => {
                        b.remove(i);
                    }
                    _ => b.insert(i, b"0[]\"-\n=9"[next(8)]),
                }
            }
            let _ = read(&b);
        }
    }
}
