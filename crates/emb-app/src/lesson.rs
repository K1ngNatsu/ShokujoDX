//! Lessons (P19 Part 2 Milestone 6, ADR 0177): a tutorial that the user
//! does in the program, one step at a time.
//!
//! - A lesson does the step file of its tutorial (`steps.rs`). A step with
//!   `item` starts a **stage**: the stage shows that numbered item of the
//!   topic (and the items after it, up to the item of the next stage) in
//!   the language of the program, and has the steps up to the next stage.
//! - In a stage, the lesson marks what the user must click (a button of
//!   the ribbon or of a window, a thread, a point on the canvas), one step
//!   at a time. A step is done when the user did it (a click in the mark,
//!   a command that ran, a key, a value in a field) and the design is as
//!   its `expect` says (the checks that do not depend on the machine and
//!   the hand of the user, [`steps::Expect::misses`]). A stage with steps
//!   to do goes to the next stage by itself when it is done; a stage that
//!   the user only reads waits for **Next ▶**.
//! - **◀ Back**, **Skip ▶** and **Stop the Lesson**; the program keeps the place of a
//!   lesson that stops (`Settings::lessons`), and the Help window can go
//!   on from it.
//! - The lesson finds the widgets through the screen reader tree of egui,
//!   and sees the clicks and keys before the program takes them: the
//!   plugin [`Eyes`] (the screen reader tree is on while a lesson shows).
//!   The ribbon keeps the places of its buttons while a lesson shows
//!   (`ribbon::RECORD`).
//! - Steps with `test_only` are for the tests: the lesson does not mark
//!   them and does not wait for them.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, RichText, Stroke, Vec2};
use emb_geom::Point;

mod auto;
mod eyes;
pub mod keep;
mod mend;
pub mod shared;

pub use eyes::Eyes;
use eyes::{Aim, Guide, Input, Slip};
use mend::{At, Place, Trouble};

use crate::app::AppState;
use crate::draw::Tool;
use crate::help::{self, Block};
use crate::i18n::{fill, tr};
use crate::ribbon::{Cmd, button_rect, command_rect, way_rect};
use crate::steps::{self, Miss, Node, Screen, Step};

/// The id and the English title of the lesson window.
pub const WINDOW: &str = "Lesson";

/// The start of a help link that starts a lesson: `lesson:<id>` from the
/// start, `lesson:<id>@<stage>` from a stage.
pub const LINK: &str = "lesson:";

/// The windows whose widgets the lesson does not mark: their texts name
/// the buttons of the steps (the lesson window and the Help window).
pub fn quiet_windows() -> [egui::Id; 2] {
    [egui::Id::new(WINDOW), egui::Id::new("Help")]
}

/// A stage that the user did goes to the next stage after this time (s):
/// the user sees that it is done.
const NEXT_AFTER: f64 = 1.2;

/// While the pointer is in the lesson window (the user reads), the stage
/// waits up to this time (s).
const READ_S: f64 = 4.0;

/// When the lesson goes on by itself, a click on its buttons in this time (s)
/// was for the stage before: the user saw Next, and Skip or Do It for Me is
/// there now.
const TOO_SOON_S: f64 = 0.7;

/// A message about a click that was not right shows for this time (s).
const NOTE_S: f64 = 8.0;

/// The checks of the design of a step that is not done: at most this often
/// (s); the lesson asks for a frame after this time.
const CHECK_EVERY: f64 = 0.25;

/// A click this near a mark (points) that came before the step is for it.
const EARLY_PX: f32 = 30.0;

/// The lesson looks this number of steps ahead for a step that the user
/// did already.
const LOOK_AHEAD: usize = 12;

/// Marks on the canvas are at least this far from each other (points): the
/// lesson makes the view larger if they are nearer.
const MARKS_APART: f32 = 34.0;

/// The windows have their sizes this time after the start of a step (s).
const SETTLE_S: f64 = 0.4;

/// The width of the lesson window.
const WINDOW_W: f32 = 360.0;

/// The color of the marks.
pub(crate) const MARK: Color32 = Color32::from_rgb(255, 136, 0);

/// One stage of a lesson: an item of the topic and its steps.
#[derive(Debug, Clone)]
struct Stage {
    /// The English `##` heading of its section.
    heading: String,
    /// The number of the item (0: the whole section).
    item: u32,
    steps: Vec<Step>,
}

impl Stage {
    /// The user does something in this stage (else the user only reads it
    /// or the lesson only checks the design).
    fn acts(&self) -> bool {
        self.steps.iter().any(|s| !s.test_only && s.acts())
    }
}

/// A line of the text of a stage (Markdown).
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Para(String),
    Bullet(String),
    Numbered(u32, String),
}

/// The texts of a lesson in one language.
#[derive(Debug, Clone, Default)]
struct Texts {
    lang: String,
    /// The title of the tutorial.
    title: String,
    /// The heading and the lines of each stage.
    stages: Vec<(String, Vec<Line>)>,
    /// The items of the section "Next" (links to other topics).
    next: Vec<String>,
}

/// What the user did since the step that is marked started (and a short
/// time before it: a quick user pushes Enter before the lesson goes on).
#[derive(Debug, Clone, Default)]
struct Seen {
    /// Clicks on the canvas that the program took as they were.
    canvas_clicks: usize,
    /// Clicks on the marks of the canvas.
    on_marks: usize,
    /// Drags from mark to mark.
    drags: usize,
    /// All the drags on the canvas.
    any_drags: usize,
    /// The time of the last click or drag on the canvas.
    touched: f64,
    /// The keys, with their time.
    keys: Vec<(Key, f64)>,
    /// The text that the user typed or pasted.
    typed: String,
    /// Commands that ran, with their time.
    ran: Vec<(Cmd, f64)>,
    /// Start designs that opened.
    opened: Vec<String>,
}

/// A key or a click on the canvas counts for the next step for this time (s).
const EARLY_S: f64 = 1.5;

/// The same for a command.
const EARLY_COMMAND_S: f64 = 6.0;

/// What the lesson marks on the screen for a step.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// A widget: its place, and if a click in it does the step (else it is
    /// the way to the widget: its tab, its folded panel, the arrow of its
    /// drop-down button).
    Widget(Rect, bool),
    /// Points on the canvas in their order: the place, the right button
    /// (a curve point); and the number of points done.
    Points(Vec<(Pos2, bool)>, usize),
    /// A drag on the canvas, from and to.
    Drag(Pos2, Pos2),
}

/// Where a marked button is: its step, its place and its parents.
type MarkPlace = (At, Rect, std::sync::Arc<[u64]>);

/// A lesson that shows.
#[derive(Debug)]
pub struct Lesson {
    /// The topic of a lesson of the user: it only marks and checks.
    own_topic: Option<help::Topic>,
    /// The id of the tutorial.
    pub id: String,
    stages: Vec<Stage>,
    /// The stage that shows.
    pub at: usize,
    /// The step of the stage that is marked (the steps before it are done).
    step: usize,
    seen: Seen,
    /// The time of the last frame.
    now: f64,
    /// Steps whose marked button the user clicked, also before the lesson
    /// came to them.
    hits: std::collections::BTreeSet<At>,
    /// The mark of the last frame (a click in it does the step).
    mark: Option<Mark>,
    /// The marked widget is off (a step before it is not done).
    mark_off: bool,
    /// Where the marked button was in the last frames, with its step and its
    /// parents: the click itself can move the button (the number of a page
    /// before it gets wider).
    mark_was: std::collections::VecDeque<Option<MarkPlace>>,
    /// The mark is the search field of a long list.
    search: bool,
    /// A list or a menu is open.
    list_open: bool,
    /// The time when the stage was done (it goes on after [`NEXT_AFTER`]).
    done_at: Option<f64>,
    /// When the stage was done (`done_at` can wait for a user who reads).
    done_from: f64,
    /// When the lesson went on by itself the last time ([`TOO_SOON_S`]).
    went_on: f64,
    /// The checks of the marked step that do not agree, and their time.
    misses: Vec<Miss>,
    checked_at: f64,
    texts: Texts,
    /// The user finished the last stage.
    pub finished: bool,
    /// The user stopped the lesson: it goes at the end of the frame.
    stopped: bool,
    /// The user came to this stage with Back or Go On at Step: when the
    /// design does its steps already, it does not go on by itself (Next
    /// goes on), until a step waits for the user.
    held: bool,
    /// The step that [`Lesson::arrive`] saw last.
    arrived: Option<At>,
    /// The program at the start of each step that the user came to.
    places: BTreeMap<At, Place>,
    /// The steps ahead whose checks agreed when the marked step started.
    agreed: std::collections::BTreeSet<At>,
    /// What is not right for the step, and since when.
    trouble: Option<Trouble>,
    trouble_from: Option<(Trouble, f64)>,
    /// A message about the last click, and its time.
    note: Option<(String, f64)>,
    /// The step that the lesson does for the user.
    auto: Option<auto::Auto>,
    /// The points of the shape in work, in the last frame.
    drawn: usize,
    /// The widgets of the last frame.
    last_screen: Option<Screen>,
    /// The tab where the step before was done (`AppState::doc_id`).
    doc: Option<u64>,
    /// Another tab is in front, and the marked step did not start yet.
    away: bool,
    /// The program was put back: the lesson looks at it after this number of
    /// frames.
    settle: u32,
    /// The step before was checked: the design is right at the next one.
    checked: bool,
    /// The steps that started with a checked design.
    right_at: BTreeSet<At>,
    /// The steps where "Put It Right" was clicked, and how many times.
    mended: BTreeMap<At, usize>,
    /// The window that had the marked widget first in this step.
    step_window: Option<egui::LayerId>,
    /// That window is closed.
    window_closed: bool,
    /// The name of the button of a touch screen for the key of the step.
    key_button: Option<String>,
    /// The marked widget is scrolled away.
    mark_away: bool,
    /// A window is over the marked widget of the main window.
    mark_covered: bool,
    /// The window that has the marked widget.
    mark_window: Option<egui::LayerId>,
    /// The step for which the lesson window came to the front.
    raised: Option<At>,
    /// The step whose marks are in the view already, and since when.
    viewed: Option<(At, f64)>,
    /// The field that had the keyboard last.
    last_field: Option<u64>,
    /// The widget that the lesson scrolled to last, and when.
    scrolled: Option<(u64, f64)>,
    /// The place of the lesson window (it goes away from the mark).
    home: Home,
    /// The designs that showed since the lesson started, and those of them
    /// that the lesson made (`keep::see_design`).
    known: BTreeSet<u64>,
    own: BTreeSet<u64>,
    /// The stage where the lesson can go on after a stop.
    resume: usize,
    /// The lesson chooses a machine as an example.
    machine_back: bool,
    /// The canvas showed in this frame.
    canvas_here: bool,
    /// The keyboard is in this widget now.
    focus: Option<u64>,
    /// For a step with a value of the user's own: its value at the start,
    /// and if the user was in the field.
    own_value: Option<(At, String, bool)>,
}

impl Lesson {
    /// The lesson of the tutorial `id`, at the stage `at`.
    pub fn new(id: &str, at: usize) -> Result<Lesson, String> {
        if let Some(s) = shared::find(id) {
            return Lesson::of_shared(&s, at);
        }
        let text = steps::file(id).ok_or_else(|| fill("The tutorial {} has no lesson.", &[&id]))?;
        let all = steps::parse(text).map_err(|e| format!("{id}: {e}"))?;
        Lesson::of(id, all, None, at)
    }

    /// The lesson of a user (P19 Part 1 Milestone 3).
    fn of_shared(s: &shared::Shared, at: usize) -> Result<Lesson, String> {
        Lesson::of(&s.topic.id, s.steps(), Some(s.topic.clone()), at)
    }

    fn of(id: &str, all: steps::Steps, own_topic: Option<help::Topic>, at: usize) -> Result<Lesson, String> {
        let machine_back = all.machine_back;
        let mut stages: Vec<Stage> = Vec::new();
        for s in all.step {
            if let Some((heading, item)) = &s.item {
                stages.push(Stage {
                    heading: heading.clone(),
                    item: *item,
                    steps: Vec::new(),
                });
            }
            match stages.last_mut() {
                Some(stage) => stage.steps.push(s),
                None => return Err(format!("{id}: the first step has no item")),
            }
        }
        let mut lesson = Lesson {
            id: id.to_string(),
            own_topic,
            at: at.min(stages.len().saturating_sub(1)),
            stages,
            step: 0,
            seen: Seen::default(),
            now: 0.0,
            hits: Default::default(),
            mark: None,
            mark_off: false,
            mark_was: Default::default(),
            search: false,
            list_open: false,
            done_at: None,
            done_from: 0.0,
            went_on: f64::NEG_INFINITY,
            misses: Vec::new(),
            checked_at: f64::NEG_INFINITY,
            texts: Texts::default(),
            finished: false,
            stopped: false,
            held: at > 0,
            arrived: None,
            places: Default::default(),
            agreed: Default::default(),
            trouble: None,
            trouble_from: None,
            note: None,
            auto: None,
            drawn: 0,
            last_screen: None,
            doc: None,
            away: false,
            settle: 0,
            checked: false,
            right_at: BTreeSet::new(),
            mended: BTreeMap::new(),
            step_window: None,
            window_closed: false,
            key_button: None,
            mark_away: false,
            mark_covered: false,
            mark_window: None,
            raised: None,
            viewed: None,
            last_field: None,
            scrolled: None,
            home: Home::FIRST,
            known: BTreeSet::new(),
            own: BTreeSet::new(),
            resume: at,
            machine_back,
            canvas_here: true,
            focus: None,
            own_value: None,
        };
        lesson.texts = lesson.make_texts("en")?;
        Ok(lesson)
    }

    /// The stage, the step, the end, and if the lesson can do the step (for
    /// the tests of the page).
    #[cfg(target_arch = "wasm32")]
    pub fn at_now(&self) -> (usize, usize, bool, bool) {
        (self.at, self.step, self.finished, self.can_do())
    }

    /// A command ran (`AppState::run`).
    pub fn ran(&mut self, cmd: Cmd) {
        self.seen.ran.push((cmd, self.now));
    }

    /// A start design opened (`AppState::open_sample`).
    pub fn opened(&mut self, name: &str) {
        self.seen.opened.push(name.to_string());
    }

    /// A stage before `at` opens or makes the design of the lesson.
    fn opens_before(&self, at: usize) -> bool {
        self.stages[..at.min(self.stages.len())]
            .iter()
            .any(|s| s.steps.iter().any(|s| s.open.is_some() || s.acts()))
    }

    /// Goes to the stage `at` (the end: the lesson is finished).
    fn go(&mut self, at: usize) {
        self.finished = at >= self.stages.len();
        self.at = at.min(self.stages.len().saturating_sub(1));
        self.step = 0;
        self.seen = Seen::default();
        self.hits.clear();
        self.mark = None;
        self.done_at = None;
        self.misses.clear();
        self.checked_at = f64::NEG_INFINITY;
        self.held = false;
        self.arrived = None;
        self.trouble = None;
        self.trouble_from = None;
        self.note = None;
        self.auto = None;
        self.viewed = None;
    }

    /// The texts of the stages in the language `lang`: the items of the
    /// topic in that language (a translation has the blocks of the English
    /// topic, ADR 0084, so a section has the same place).
    fn make_texts(&self, lang: &str) -> Result<Texts, String> {
        let find = |code: &str| match &self.own_topic {
            Some(t) => Some(t.clone()),
            None => help::file_topics(code).into_iter().find(|t| t.id == self.id),
        };
        let en = find("en").ok_or_else(|| format!("no topic {}", self.id))?;
        let here = find(lang).unwrap_or_else(|| en.clone());
        let heads = |body: &str| -> Vec<String> {
            help::blocks(body)
                .into_iter()
                .filter_map(|b| match b {
                    Block::Heading(2, t) => Some(t),
                    _ => None,
                })
                .collect()
        };
        let en_heads = heads(&en.body);
        // The sections of the topic of the language: the heading and the
        // blocks under it.
        let mut sections: Vec<(String, Vec<Block>)> = Vec::new();
        for b in help::blocks(&here.body) {
            match b {
                Block::Heading(2, t) => sections.push((t, Vec::new())),
                Block::Heading(1, _) => {}
                b => {
                    if let Some(s) = sections.last_mut() {
                        s.1.push(b);
                    }
                }
            }
        }
        if sections.len() != en_heads.len() {
            return Err(format!("{}: the topic in {lang} has other sections", self.id));
        }
        let index = |h: &str| {
            en_heads
                .iter()
                .position(|e| e == h)
                .ok_or_else(|| format!("{}: no section \"{h}\"", self.id))
        };
        let mut out = Texts {
            lang: lang.to_string(),
            title: here.title.clone(),
            ..Default::default()
        };
        for (k, stage) in self.stages.iter().enumerate() {
            let s = index(&stage.heading)?;
            let stop = self
                .stages
                .get(k + 1)
                .filter(|n| n.heading == stage.heading)
                .map_or(u32::MAX, |n| n.item);
            let (heading, blocks) = &sections[s];
            let mut lines = Vec::new();
            for b in blocks {
                match b {
                    Block::List(Some(first), items) => {
                        for (i, t) in items.iter().enumerate() {
                            let n = first + i as u32;
                            if stage.item == 0 || (stage.item..stop).contains(&n) {
                                lines.push(Line::Numbered(n, t.clone()));
                            }
                        }
                    }
                    Block::List(None, items) if stage.item == 0 => {
                        lines.extend(items.iter().map(|t| Line::Bullet(t.clone())));
                    }
                    Block::Para(t) if stage.item == 0 => lines.push(Line::Para(t.clone())),
                    _ => {}
                }
            }
            if stage.item != 0
                && !lines
                    .iter()
                    .any(|l| matches!(l, Line::Numbered(n, _) if *n == stage.item))
            {
                return Err(format!("{}: no item {} in \"{}\"", self.id, stage.item, stage.heading));
            }
            out.stages.push((heading.clone(), lines));
        }
        if let Ok(s) = index("Next") {
            for b in &sections[s].1 {
                if let Block::List(_, items) = b {
                    out.next.extend(items.iter().cloned());
                }
            }
        }
        Ok(out)
    }

    /// The steps of the stage that the lesson marks and waits for.
    fn stage(&self) -> &Stage {
        &self.stages[self.at]
    }

    /// The step that is marked, if the stage is not done.
    fn current(&self) -> Option<&Step> {
        self.stage().steps.get(self.step)
    }

    /// The place of the canvas, while it shows.
    fn canvas(&self, st: &AppState) -> Option<Rect> {
        st.canvas_rect.filter(|_| self.canvas_here)
    }

    /// The field or the list of a step that takes a value of the user's own.
    fn own_field(s: &Step, screen: &Screen) -> Option<Node> {
        if let Some([label, _]) = s.set.as_ref().filter(|_| s.any) {
            return screen.after_label(tr(label), &VALUE_FIELDS).ok();
        }
        let [label, _] = s.choose.as_ref().filter(|_| s.any)?;
        screen.after_label(tr(label), &[egui::accesskit::Role::ComboBox]).ok()
    }

    fn value_text(n: &Node) -> String {
        n.number.map_or_else(|| n.value.clone(), |v| v.to_string())
    }

    /// Looks at the field of a step that takes a value of the user's own.
    fn look_at_value(&mut self, screen: &Screen) {
        let here = self.here();
        let Some(n) = self.current().and_then(|s| Self::own_field(s, screen)) else {
            return;
        };
        if self.own_value.as_ref().is_none_or(|(at, ..)| *at != here) {
            self.own_value = Some((here, Self::value_text(&n), false));
        }
        if let Some((.., in_it)) = &mut self.own_value {
            *in_it |= self.focus == Some(n.id);
        }
    }

    /// The user gave a value of their own, or left the field as it was.
    fn has_own_value(&self, s: &Step, screen: &Screen) -> bool {
        let Some(n) = Self::own_field(s, screen) else {
            return false;
        };
        self.own_value.as_ref().is_some_and(|(at, first, in_it)| {
            *at == self.here()
                && self.focus != Some(n.id)
                && (*in_it && s.set.is_some() || *first != Self::value_text(&n))
        })
    }

    /// The steps from the marked one on, in this stage and in the next one.
    fn ahead(&self) -> Vec<At> {
        let (at, step) = self.here();
        let here = (step..self.stages[at].steps.len()).map(|j| (at, j));
        // The next stage, and the stages to read before it.
        let last = (at + 1..self.stages.len()).find(|k| self.stages[*k].acts());
        let next = (at + 1..self.stages.len()).take_while(|k| last.is_some_and(|l| *k <= l));
        here.chain(next.flat_map(|k| (0..self.stages[k].steps.len()).map(move |j| (k, j))))
            .filter(|(k, j)| !self.stages[*k].steps[*j].test_only)
            .take(LOOK_AHEAD)
            .collect()
    }

    /// The marked step and the steps after it, whatever their stage.
    fn later(&self) -> Vec<At> {
        let (at, step) = self.here();
        (at..self.stages.len())
            .flat_map(|k| (0..self.stages[k].steps.len()).map(move |j| (k, j)))
            .filter(|(k, j)| (*k, *j) >= (at, step) && !self.stages[*k].steps[*j].test_only)
            .take(LOOK_AHEAD)
            .collect()
    }

    fn step_at(&self, (k, j): At) -> &Step {
        &self.stages[k].steps[j]
    }

    /// Takes the clicks and keys of the frame.
    fn take_input(&mut self, input: Vec<Input>, st: &AppState, screen: &Screen) {
        for i in input {
            match i {
                Input::Click(p, layer, button) => {
                    // A window or a menu over the widget takes its click.
                    let front = layer.filter(|l| l.order >= egui::Order::Middle);
                    let on = |r: Rect| {
                        let node = screen.nodes.iter().find(|n| n.rect == r);
                        front.is_none_or(|l| node.is_none_or(|n| n.parents.contains(&l.id.value())))
                    };
                    // The step whose button is there: the marked one, or one
                    // that the lesson did not come to yet.
                    // (of the next stage too).
                    let here = self.here();
                    let left = button == PointerButton::Primary;
                    let off = |r: Rect| screen.nodes.iter().any(|n| n.rect == r && !n.enabled);
                    let hit = self.ahead().into_iter().filter(|_| left).find(|a| {
                        let s = self.step_at(*a);
                        if *a == here {
                            let was = self.mark_was.iter().flatten().any(|(at, r, parents)| {
                                *at == here
                                    && r.expand(2.0).contains(p)
                                    && front.is_none_or(|l| parents.contains(&l.id.value()))
                            });
                            was || !self.mark_off
                                && matches!(self.mark, Some(Mark::Widget(r, true)) if r.expand(2.0).contains(p) && on(r))
                        } else {
                            s.button.is_some()
                                && !self.hits.contains(a)
                                && matches!(self.mark_of(s, st, screen), Some(Mark::Widget(r, true)) if r.contains(p) && on(r) && !off(r))
                        }
                    });
                    self.hits.extend(hit);
                    if self.canvas(st).is_some_and(|c| c.contains(p)) && !screen.covers(p) {
                        self.seen.canvas_clicks += 1;
                        self.seen.touched = self.now;
                    }
                }
                Input::Drag(p, layer) => {
                    let canvas = self.canvas(st).is_some_and(|c| c.contains(p));
                    if canvas && layer.is_none_or(|l| l.order == egui::Order::Background) {
                        self.seen.any_drags += 1;
                        self.seen.touched = self.now;
                    }
                }
                Input::OnMark => {
                    self.seen.on_marks += 1;
                    self.note = None;
                }
                Input::Dragged => {
                    self.seen.drags += 1;
                    self.note = None;
                }
                Input::Missed(_, slip) => self.note = Some((self.slip_text(slip), self.now)),
                Input::Key(k) => self.seen.keys.push((k, self.now)),
                Input::Text(t) => self.seen.typed.push_str(&t),
            }
        }
    }

    /// Why a click on the canvas was not right.
    fn slip_text(&self, slip: Slip) -> String {
        match slip {
            Slip::Far => match &self.mark {
                Some(Mark::Points(p, done)) if p.len() > 1 => fill(
                    "That click was not at mark {}. Click in the bright ring.",
                    &[&(done + 1)],
                ),
                _ => tr("That click was not at the mark. Click in the bright ring.").to_string(),
            },
            Slip::Button { right: true } => {
                tr("This mark is a curve point: click it with the right mouse button.").to_string()
            }
            Slip::Button { right: false } => {
                tr("This mark is a corner: click it with the left mouse button.").to_string()
            }
            Slip::DragStart => tr("Start the drag in one of the two rings.").to_string(),
            Slip::DragEnd => {
                tr("The drag did not end at the other ring, so nothing changed. Drag again, from ring to ring.")
                    .to_string()
            }
            Slip::NoDrag => {
                tr("Hold the mouse button down, move to the other ring, then let the button go.").to_string()
            }
        }
    }

    /// A click on the canvas that is not at the mark is wrong (a drawing
    /// tool would put a point there). With the Select tool, each place on
    /// the object is good.
    fn strict(st: &AppState) -> bool {
        st.sketch.is_some() || (st.tool != Tool::Select && !st.hoopings_ui.mode)
    }

    /// The points of the shape in work (of a draw tool or of the sketch).
    fn drawn_now(st: &AppState) -> usize {
        st.sketch.as_ref().map_or(st.draw.points.len(), |s| s.clicks.len())
    }

    /// The points of the marked step that a quick user clicked before the
    /// step started.
    fn early_points(&self, st: &AppState) -> usize {
        let Some(s) = self.current() else { return 0 };
        if let Some(sketch) = &st.sketch {
            return if sketch.clicks.len() <= s.clicks.len() {
                sketch.clicks.len()
            } else {
                0
            };
        }
        let near = 4.0_f64.max(f64::from(EARLY_PX) / st.view.scale());
        let done = st
            .draw
            .points
            .iter()
            .zip(&s.clicks)
            .take_while(|((p, _), c)| c.len() > 1 && p.distance(Point::new(c[0], c[1])) <= near)
            .count();
        // All the points of the shape are of this step.
        if done == st.draw.points.len() { done } else { 0 }
    }

    /// Points that the user took away (Backspace, Esc) are to click again.
    fn follow_points(&mut self, st: &AppState) {
        let n = Self::drawn_now(st);
        let many = self.current().is_some_and(|s| s.clicks.len() > 1);
        if many && n < self.drawn && self.seen.on_marks > 0 {
            let start = self.place().map_or(0, Place::points);
            let left = n.saturating_sub(start);
            let all = self.current().map_or(0, |s| s.clicks.len());
            if self.seen.on_marks < all {
                self.seen.on_marks = left.min(self.seen.on_marks);
            }
        }
        self.drawn = n;
    }

    /// The field for the text of the step `s`: the field that the step (or
    /// the step before it) names, else the one with the keyboard.
    fn type_field(&self, s: &Step, st: &AppState, screen: &Screen) -> Option<Node> {
        let named = s.field.as_ref().or_else(|| {
            let j = self.step.checked_sub(1)?;
            self.stage().steps.get(j)?.field.as_ref()
        });
        if let Some(hint) = named {
            return screen.text_field(tr(hint)).ok();
        }
        // The value of a sketch dimension has no field.
        if st.sketch.is_some() {
            return None;
        }
        let id = self.last_field?;
        screen
            .nodes
            .iter()
            .find(|n| n.id == id && steps::TEXT_FIELDS.contains(&n.role))
            .cloned()
    }

    /// The user did the step `s` (the checks of its `expect` aside).
    fn did(&self, s: &Step, st: &mut AppState, screen: &Screen) -> bool {
        if s.test_only {
            return true;
        }
        let seen = &self.seen;
        let hit = self.hits.contains(&self.here());
        let mut done = true;
        if let Some(name) = &s.open {
            done &= seen.opened.iter().any(|o| o == name);
        }
        if let Some(tab) = &s.tab {
            done &= st.settings.ribbon_tab.label() == tr(tab);
        }
        if let Some(place) = &s.command {
            let here: Vec<&str> = place.split(" > ").map(tr).collect();
            done &= match steps::any_command_at(&here) {
                // A window that asks something stops the click on the button.
                Ok(cmd) => seen.ran.iter().any(|(c, _)| *c == cmd) || (hit && !st.asks()),
                Err(_) => hit,
            };
        }
        if let Some(name) = &s.thread {
            let d = st.doc.design();
            let now = st.current_thread.and_then(|id| d.thread(id)).map(|t| t.name.as_str());
            done &= now == Some(name.as_str()) || hit;
        }
        if s.drag.is_some() {
            // A drag near the marks of a quick user, or in the user's own way:
            // what it makes counts.
            let own = seen.any_drags > 0
                && s.expect
                    .as_ref()
                    .is_some_and(|e| e.misses(st, screen, false).is_empty());
            done &= seen.drags > 0 || own;
        }
        if let Some(p) = s.click {
            done &= seen.on_marks > 0 || (seen.canvas_clicks > 0 && Self::selects(st, p));
        }
        if !s.clicks.is_empty() {
            done &= seen.on_marks >= s.clicks.len();
        }
        if let Some(k) = &s.key {
            done &= Key::from_name(k).is_some_and(|k| seen.keys.iter().any(|(s, _)| *s == k)) || self.key_result(k, st);
        }
        if s.button.is_some() || (s.field.is_some() && s.text.is_none()) {
            done &= hit;
        }
        // Done when the part is open, also if it was open before the step.
        if let Some(title) = &s.unfold {
            done &= screen.part_node(tr(title)).is_ok_and(|n| n.expanded == Some(true));
        }
        if let Some(text) = &s.text {
            // In a field, or typed where no field shows it (the value of a
            // sketch dimension).
            done &= match self.type_field(s, st, screen) {
                Some(n) => same_words(&n.value, text),
                None => {
                    words(&seen.typed).contains(&words(text))
                        || screen
                            .nodes
                            .iter()
                            .any(|n| steps::TEXT_FIELDS.contains(&n.role) && same_words(&n.value, text))
                }
            };
        }
        let own = s.any && self.has_own_value(s, screen);
        if let Some([label, value]) = &s.set {
            done &= own
                || screen.after_label(tr(label), &VALUE_FIELDS).is_ok_and(|n| {
                    // A number, or a length with its unit ("20 mm"): the field
                    // has the value in mm in each unit of the program.
                    let number = crate::workspace::parse_length(value, crate::workspace::Units::Mm);
                    match (n.number, number) {
                        (Some(a), Some(b)) => (a - b).abs() <= 1e-3 * b.abs().max(1.0),
                        _ => same_words(&n.value, value),
                    }
                });
        }
        if let Some([label, item]) = &s.choose {
            // The list shows the item, or the user clicked the item in the
            // open list (a list can show a short name of its items).
            let item = tr(item);
            done &= hit
                || own
                || screen
                    .after_label(tr(label), &[egui::accesskit::Role::ComboBox])
                    .is_ok_and(|n| {
                        // The list can show the item with more (its size) or less.
                        let v = n.value.as_str();
                        !v.is_empty()
                            && (v == item || v.starts_with(&format!("{item} ")) || item.starts_with(&format!("{v} ")))
                    });
        }
        if let Some(title) = &s.close {
            done &= screen.title(tr(title)).is_none();
        }
        done
    }

    /// The object at the point `p` (mm, in the design) is selected.
    fn selects(st: &AppState, p: [f64; 2]) -> bool {
        let at = st.doc.design().rotation_transform().apply(Point::new(p[0], p[1]));
        crate::canvas::pick(st, at).is_some_and(|id| st.selection.contains(id))
    }

    /// What the key of the step makes is there with no key: a touch screen
    /// has buttons for Enter and Esc, and a user can choose the Select tool
    /// in place of Esc.
    fn key_result(&self, key: &str, st: &AppState) -> bool {
        let Some(place) = self.place() else { return false };
        match key {
            "Enter" => place.points() > 0 && st.sketch.is_none() && place.drawn_on(st),
            "Escape" => {
                place.tool != Tool::Select
                    && st.tool == Tool::Select
                    && st.draw.points.is_empty()
                    && st.draw.stages.is_empty()
            }
            _ => false,
        }
    }

    /// The checks of the step `at` say that its work is there.
    fn agrees(&self, at: At, st: &mut AppState, screen: &Screen) -> bool {
        let s = self.step_at(at).clone();
        s.expect
            .as_ref()
            .is_some_and(|e| e.misses(st, screen, false).is_empty())
    }

    /// The user did the work of the step `at` in some way: its checks agree
    /// now, and they did not when the marked step started.
    fn has_result(&self, at: At, st: &mut AppState, screen: &Screen) -> bool {
        let s = self.step_at(at);
        s.acts()
            && !s.test_only
            // Only the start design itself has all that the lesson needs.
            && s.open.is_none()
            // A click has its place: only the click itself does the step.
            && s.click.is_none()
            && s.clicks.is_empty()
            && s.expect.as_ref().is_some_and(steps::Expect::says_much)
            // The text of an open Lettering window is in the design before
            // the user adds it.
            && (st.lettering_dialog.is_none() || s.expect.as_ref().is_some_and(|e| e.window.is_some()))
            && !self.agreed.contains(&at)
            && self.agrees(at, st, screen)
    }

    /// A step after the marked one that the user did already.
    fn done_ahead(&self, st: &mut AppState, screen: &Screen) -> Option<At> {
        let ahead = self.ahead();
        // The result of a later step is there.
        if let Some(at) = self.later().iter().skip(1).find(|a| self.has_result(**a, st, screen)) {
            return Some(*at);
        }
        // A later button, over steps that only help to find it (a search).
        let helps = |a: &At| {
            let s = self.step_at(*a);
            s.field.is_some() || s.text.is_some() || s.unfold.is_some() || s.tab.is_some()
        };
        let next = *ahead.iter().find(|a| !helps(a))?;
        (next.0 == self.at && next != self.here() && self.hits.contains(&next) && self.step_at(next).expect.is_none())
            .then_some(next)
    }

    /// A view that the marked step turns on is on already: a click would
    /// turn it off. Gives the step after the steps of that view.
    fn on_already(&self, st: &AppState) -> Option<At> {
        let s = self.current()?;
        let place = s.command.as_deref()?;
        let steps = &self.stage().steps;
        let last = (self.step..steps.len().min(self.step + 2))
            .find(|j| steps[*j].expect.as_ref().and_then(|e| e.on.as_deref()) == Some(place))?;
        let here: Vec<&str> = place.split(" > ").map(tr).collect();
        let cmd = steps::any_command_at(&here).ok()?;
        (matches!(cmd, Cmd::Toggle(_)) && st.is_on(cmd)).then_some((self.at, last))
    }

    /// The mark of the step `s` on the screen of now: the widget, or the
    /// folded panel of the ribbon that has it.
    fn mark_of(&self, s: &Step, st: &AppState, screen: &Screen) -> Option<Mark> {
        self.mark_shown(s, st, screen).or_else(|| {
            if s.test_only || !s.has_field() {
                return None;
            }
            if let Some(panel) = &s.panel {
                return button_rect(&steps::folded_name(panel), true).map(|r| Mark::Widget(r, false));
            }
            // The part of the window that has it is folded: the part of the
            // step, or the one that a step before it opened.
            let here = self.here();
            let mut before = self.stages[..=here.0]
                .iter()
                .enumerate()
                .flat_map(|(k, stage)| stage.steps.iter().enumerate().map(move |(j, s)| ((k, j), s)))
                .filter(|(at, _)| *at < here)
                .filter_map(|(_, s)| s.unfold.as_ref());
            let part = s.part.as_ref().or(before.next_back())?;
            let n = screen.part_node(tr(part)).ok()?;
            (n.expanded != Some(true)).then_some(Mark::Widget(n.rect, false))
        })
    }

    fn mark_shown(&self, s: &Step, st: &AppState, screen: &Screen) -> Option<Mark> {
        if s.test_only {
            return None;
        }
        let widget = |n: Result<Node, String>| n.ok().map(|n| Mark::Widget(n.rect, true));
        if let Some(tab) = &s.tab {
            return button_rect(tr(tab), false).map(|r| Mark::Widget(r, true));
        }
        if let Some(place) = &s.command {
            let english: Vec<&str> = place.split(" > ").collect();
            let here: Vec<&str> = english.iter().map(|p| tr(p)).collect();
            // An item of the File menu: the button, the group, the item.
            if let Some((_, group, item)) = steps::file_command_at(&here) {
                if let Some(n) = screen.in_window(item) {
                    return Some(Mark::Widget(n.rect, true));
                }
                return button_rect(&format!("File > {group}"), true)
                    .or_else(|| button_rect("File", false))
                    .map(|r| Mark::Widget(r, false));
            }
            let (cmd, tab, panel) = steps::command_at(&here).ok()?;
            let label = cmd.meta().1;
            if english.len() > 1 && st.settings.ribbon_tab != tab && !st.settings.simple_mode {
                return button_rect(tab.label(), false).map(|r| Mark::Widget(r, false));
            }
            // In the menu of a drop-down button that is open.
            if way_rect(cmd).is_some()
                && let Some(n) = screen.in_window(label)
                && n.role != egui::accesskit::Role::Window
            {
                return Some(Mark::Widget(n.rect, true));
            }
            let folded = steps::folded_name(panel);
            // (A command next to the File button has only its name.)
            let alone = || (english.len() == 1).then(|| button_rect(label, true)).flatten();
            return command_rect(cmd)
                .or_else(alone)
                .map(|r| Mark::Widget(r, true))
                .or_else(|| way_rect(cmd).map(|r| Mark::Widget(r, false)))
                .or_else(|| button_rect(&folded, true).map(|r| Mark::Widget(r, false)))
                // The ribbon is folded: its tab opens it.
                .or_else(|| button_rect(tab.label(), false).map(|r| Mark::Widget(r, false)));
        }
        if let Some(name) = &s.thread {
            return widget(screen.node(name));
        }
        let canvas = |p: [f64; 2]| -> Option<Pos2> {
            let rect = self.canvas(st)?;
            Some(crate::manipulate::ViewMap::new(rect, st.view, st.doc.design()).to_screen(Point::new(p[0], p[1])))
        };
        if let Some([a, b]) = s.drag {
            return Some(Mark::Drag(canvas(a)?, canvas(b)?));
        }
        if let Some(p) = s.click {
            return Some(Mark::Points(vec![(canvas(p)?, false)], 0));
        }
        if !s.clicks.is_empty() {
            let points: Option<Vec<(Pos2, bool)>> = s
                .clicks
                .iter()
                .map(|c| Some((canvas([*c.first()?, *c.get(1)?])?, c.get(2) == Some(&1.0))))
                .collect();
            return points.map(|p| Mark::Points(p, 0));
        }
        // A touch screen has buttons for the keys of the draw tools.
        if let Some(k) = &s.key {
            return key_button(k, st, screen).map(|n| Mark::Widget(n.rect, true));
        }
        if let Some(text) = &s.button {
            return widget(screen.button_node(tr(text)));
        }
        if let Some(title) = &s.unfold {
            return widget(screen.part_node(tr(title)));
        }
        if let Some(hint) = &s.field {
            return widget(screen.text_field(tr(hint)));
        }
        if s.text.is_some() {
            return self.type_field(s, st, screen).map(|n| Mark::Widget(n.rect, true));
        }
        if let Some([label, _]) = &s.set {
            return widget(screen.after_label(tr(label), &VALUE_FIELDS));
        }
        if let Some([label, item]) = &s.choose {
            // The item, when its list is open; else the list.
            if let Some(n) = screen.list_item(tr(item)) {
                return Some(Mark::Widget(n.rect, true));
            }
            // The item is in the part of the list that does not show: the
            // lesson scrolls to it (`scroll_to_mark`).
            if self.list_open
                && let Some(n) = screen.hidden_item(tr(item))
            {
                return Some(Mark::Widget(n.rect, true));
            }
            // A long list that does not show the item has a search field.
            if self.list_open
                && let Ok(n) = screen.text_field(tr("Search"))
                && screen.covers(n.rect.center())
            {
                return Some(Mark::Widget(n.rect, false));
            }
            return screen
                .after_label(tr(label), &[egui::accesskit::Role::ComboBox])
                .ok()
                .map(|n| Mark::Widget(n.rect, false));
        }
        if let Some(title) = &s.close {
            return widget(screen.close_button(tr(title)));
        }
        None
    }

    /// What the user must do for the step `s` (Markdown), if anything.
    fn hint(&self, s: &Step, touch: bool) -> Option<String> {
        if s.test_only {
            return None;
        }
        let place = |p: &str| p.split(" > ").map(tr).collect::<Vec<_>>().join(" > ");
        Some(if s.open.is_some() {
            tr("Click the link in the step to open the start design.").to_string()
        } else if let Some(tab) = &s.tab {
            fill("Click the tab **{}**.", &[&tr(tab)])
        } else if let Some(p) = &s.command {
            fill("Click **{}**.", &[&place(p)])
        } else if let Some(name) = &s.thread {
            fill("Click the thread **{}** in the Threads strip.", &[name])
        } else if s.drag.is_some() {
            match s.holding.iter().find_map(|k| key_name(k)) {
                Some(k) if !touch => fill("Hold **{}**, and drag on the canvas from one ring to the other.", &[&k]),
                _ => tr("Drag on the canvas from one ring to the other.").to_string(),
            }
        } else if s.click.is_some() {
            tr("Click the mark on the canvas.").to_string()
        } else if !s.clicks.is_empty() {
            let done = self.seen.on_marks.min(s.clicks.len() - 1);
            let right = s.clicks[done].get(2) == Some(&1.0);
            let (n, of) = (done + 1, s.clicks.len());
            match (right && !touch, of) {
                (false, 1) => tr("Click the mark on the canvas.").to_string(),
                (true, 1) => tr("Click the mark on the canvas with the **right** mouse button.").to_string(),
                (false, _) => fill("Click mark {} of {} on the canvas.", &[&n, &of]),
                (true, _) => fill(
                    "Click mark {} of {} on the canvas with the **right** mouse button (a curve point).",
                    &[&n, &of],
                ),
            }
        } else if let Some(k) = &s.key {
            if let Some(button) = &self.key_button {
                fill("Click **{}**.", &[button])
            } else {
                let name = if k == "Escape" { "Esc" } else { k.as_str() };
                fill("Push **{}**.", &[&name])
            }
        } else if let Some(b) = s.button.as_ref().or(s.unfold.as_ref()) {
            fill("Click **{}**.", &[&tr(b)])
        } else if let Some(t) = &s.text {
            let t = t.replace('\n', ", ");
            if self.mark.is_some() {
                fill("Type `{}` in the marked field.", &[&t])
            } else {
                fill("Type `{}`.", &[&t])
            }
        } else if let Some(f) = &s.field {
            fill("Click the field **{}**.", &[&tr(f)])
        } else if let Some([label, value]) = &s.set {
            fill(
                "Set **{}** to {}: click the field, type the value, and push **Enter**.",
                &[&tr(label), value],
            )
        } else if let Some([label, item]) = &s.choose {
            if self.search {
                fill(
                    "Type `{}` in the marked search field, then click it in the list.",
                    &[&tr(item)],
                )
            } else {
                fill("In **{}**, choose **{}**.", &[&tr(label), &tr(item)])
            }
        } else if let Some(title) = &s.close {
            fill("Close the window **{}**.", &[&tr(title)])
        } else if s.expect.is_some() {
            tr("The lesson checks the design.").to_string()
        } else {
            return None;
        })
    }

    /// The marked step is done: the next one is marked. What the user did
    /// in the last moment counts for it too.
    fn next_step(&mut self, to: usize) {
        let used = self.current().cloned();
        self.step = to;
        let mut old = std::mem::take(&mut self.seen);
        if let Some(s) = used {
            if let Some(k) = s.key.as_deref().and_then(Key::from_name)
                && let Some(i) = old.keys.iter().position(|(o, _)| *o == k)
            {
                old.keys.drain(..=i);
            }
            if let Some(place) = &s.command {
                let here: Vec<&str> = place.split(" > ").map(tr).collect();
                let cmd = steps::any_command_at(&here).ok();
                if let Some(i) = old.ran.iter().position(|(c, _)| Some(*c) == cmd) {
                    old.ran.remove(i);
                }
            }
            old.opened.retain(|o| s.open.as_ref() != Some(o));
            // The click or the drag was for this step.
            if s.click.is_some() || !s.clicks.is_empty() || s.drag.is_some() {
                old.touched = f64::NEG_INFINITY;
            }
            // Enter after a value in a field is not for the next step.
            if s.click.is_none() && s.clicks.is_empty() && s.drag.is_none() && s.key.is_none() {
                old.keys.clear();
            }
        }
        let now = self.now;
        old.keys.retain(|(_, t)| now - t <= EARLY_S);
        old.ran.retain(|(_, t)| now - t <= EARLY_COMMAND_S);
        self.seen.keys = old.keys;
        self.seen.ran = old.ran;
        self.seen.opened = old.opened;
        if now - old.touched <= EARLY_S {
            self.seen.canvas_clicks = old.canvas_clicks;
            self.seen.any_drags = old.any_drags;
            self.seen.touched = old.touched;
        }
        self.mark = None;
        self.misses.clear();
        self.note = None;
    }

    /// The marked step starts: keeps the program as it is, and which checks
    /// of the next steps agree already.
    fn come(&mut self, st: &mut AppState, screen: &Screen) {
        self.arrive(st);
        self.agreed = self
            .later()
            .into_iter()
            .filter(|a| self.agrees(*a, st, screen))
            .collect();
    }

    /// Goes through the steps of the stage that are done, and to the next
    /// stage when a stage that the user did is done for a short time.
    fn advance(&mut self, st: &mut AppState, screen: &Screen, now: f64) {
        if self.finished {
            return;
        }
        // The program was put back: the widgets of the last frame are old.
        if self.settle > 0 {
            self.settle -= 1;
            return;
        }
        while let Some(s) = self.current().cloned() {
            // The user went to another tab between two steps (a step that was
            // done early can open a new tab).
            self.away = self.arrived != Some(self.here())
                && self.seen.opened.is_empty()
                && !self.hits.contains(&self.here())
                && self
                    .doc
                    .is_some_and(|d| d != st.doc_id && mend::tab_of(st, d).is_some());
            if self.away {
                return;
            }
            if let Some((_, j)) = self.on_already(st) {
                self.next_step(j + 1);
                continue;
            }
            let came = self.arrived == Some(self.here());
            let done = self.did(&s, st, screen) || (came && self.has_result(self.here(), st, screen));
            if !done {
                self.misses.clear();
                // The user went on without the lesson: it comes along.
                if came
                    && (now - self.checked_at >= CHECK_EVERY)
                    && let Some((k, j)) = self.done_ahead(st, screen)
                {
                    if k != self.at {
                        self.go(k);
                    }
                    self.next_step(j + 1);
                    continue;
                }
                if now - self.checked_at >= CHECK_EVERY {
                    self.checked_at = now;
                }
                self.held = false;
                if !came {
                    self.come(st, screen);
                }
                return;
            }
            if let Some(e) = s.expect.as_ref().filter(|_| !s.test_only && !s.any) {
                if now - self.checked_at < CHECK_EVERY && !self.misses.is_empty() {
                    return;
                }
                self.checked_at = now;
                self.misses = e.misses(st, screen, false);
                if !self.misses.is_empty() {
                    if !came {
                        self.come(st, screen);
                    }
                    return;
                }
                self.checked = e.says_much();
            }
            self.next_step(self.step + 1);
            self.doc = Some(st.doc_id);
        }
        // The stage is done. (A stage to read waits for Next, or for a user
        // who does the next one.)
        if let Some(k) = self.began_later() {
            self.go_on(k);
        } else if self.stage().acts() && !self.held {
            if self.done_at.is_none() {
                self.done_from = now;
            }
            let at = *self.done_at.get_or_insert(now);
            // A user who goes on does not wait for the lesson: it goes on too.
            let went_on = self.hits.iter().any(|a| a.0 > self.at)
                || self.seen.ran.iter().any(|(_, t)| *t > self.done_from)
                || !self.seen.opened.is_empty()
                || self.seen.touched > self.done_from;
            if now - at >= NEXT_AFTER || went_on {
                self.go_on(self.at + 1);
            }
        }
    }

    /// To the stage `k`: what the user did in the last moment stays for it.
    fn go_on(&mut self, k: usize) {
        let seen = std::mem::take(&mut self.seen);
        let mut hits = std::mem::take(&mut self.hits);
        self.go(k);
        hits.retain(|a| a.0 >= self.at);
        self.seen = seen;
        self.hits = hits;
        self.went_on = self.now;
    }

    /// A stage to read is marked, and the user began the first stage after it
    /// that has something to do.
    fn began_later(&self) -> Option<usize> {
        if self.stage().acts() {
            return None;
        }
        let k = (self.at + 1..self.stages.len()).find(|k| self.stages[*k].acts())?;
        let s = self.stages[k].steps.iter().find(|s| !s.test_only)?;
        let command = s.command.as_ref().and_then(|place| {
            let here: Vec<&str> = place.split(" > ").map(tr).collect();
            steps::any_command_at(&here).ok()
        });
        let began = self.hits.iter().any(|a| a.0 == k)
            || command.is_some_and(|cmd| self.seen.ran.iter().any(|(c, _)| *c == cmd))
            || s.open.as_ref().is_some_and(|o| self.seen.opened.contains(o));
        began.then_some(k)
    }

    /// The guide for the clicks and drags of the marked step.
    fn guide(&self, st: &AppState) -> Option<Guide> {
        let canvas = self.canvas(st)?;
        // A tool that is off, or a design that is not in front: the lesson
        // says so, and the clicks are the user's own.
        if self.trouble.is_some() || self.auto.is_some() {
            return None;
        }
        let aim = match self.mark.as_ref()? {
            Mark::Points(p, done) => {
                let (at, right) = *p.get(*done)?;
                Aim::Point { at, right }
            }
            Mark::Drag(a, b) => Aim::Drag {
                a: *a,
                b: *b,
                line: matches!(st.tool, Tool::CrossStitch | Tool::CrossErase),
            },
            Mark::Widget(..) => return None,
        };
        Some(Guide {
            canvas,
            aim,
            strict: Self::strict(st),
            touch: st.touch_seen,
        })
    }

    /// The point of the marked step at `p` (mm, in the design), if it is
    /// there: a click on a mark does not snap to another place.
    pub fn exact(&self, p: Point, tol_mm: f64) -> Option<Point> {
        let s = self.current()?;
        let near = |q: &[f64]| {
            let q = Point::new(*q.first()?, *q.get(1)?);
            (q.distance(p) <= tol_mm).then_some(q)
        };
        s.clicks
            .iter()
            .find_map(|c| near(c))
            .or_else(|| s.click.as_ref().and_then(|c| near(c)))
            .or_else(|| s.drag.as_ref()?.iter().find_map(|c| near(c)))
    }

    /// The marked step drags a box round objects: it does not take a handle
    /// of the selection near its start.
    pub fn drags_box(&self) -> bool {
        self.current()
            .is_some_and(|s| s.drag.is_some() && s.expect.as_ref().is_some_and(|e| e.selected.is_some()))
    }

    /// Brings the marks of the canvas into the part of the canvas that no
    /// window covers, one time for each step. Marks that are very near each
    /// other get a larger view.
    /// Gives `true` if the view changed.
    fn show_marks(&mut self, ctx: &egui::Context, st: &mut AppState, windows: &[Rect]) -> bool {
        // The lesson window gets its height for the step in the next frames.
        let new = match self.viewed {
            Some((at, from)) if at == self.here() => self.now - from < SETTLE_S,
            _ => true,
        };
        // Not while a button is down: the click would be at another place.
        let held = ctx.input(|i| i.pointer.any_down());
        if !new || held || st.fit_requested || st.zoom_to.is_some() {
            return false;
        }
        // The view does not move under the hand of a user who draws already.
        if self.viewed.is_none_or(|(at, _)| at != self.here()) && !st.draw.points.is_empty() && self.seen.on_marks > 0 {
            self.viewed = Some((self.here(), f64::NEG_INFINITY));
            return false;
        }
        let points: Vec<Pos2> = match &self.mark {
            Some(Mark::Points(p, _)) => p.iter().map(|(p, _)| *p).collect(),
            Some(Mark::Drag(a, b)) => vec![*a, *b],
            _ => return false,
        };
        let Some(canvas) = self.canvas(st) else { return false };
        if self.viewed.is_none_or(|(at, _)| at != self.here()) {
            self.viewed = Some((self.here(), self.now));
        }
        let free = free_part(canvas, windows).unwrap_or_else(|| {
            // The marks go in the middle, and the windows go away from there.
            for (l, r) in other_windows(ctx) {
                if r.intersects(canvas) {
                    crate::dock::put_under(ctx, l.id);
                }
            }
            canvas
        });
        let free = free.shrink(EDGE);
        let all = Rect::from_points(&points);
        let apart = points
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .filter(|d| *d > 0.5)
            .fold(f32::MAX, f32::min);
        let most = (free.width() / all.width().max(1.0)).min(free.height() / all.height().max(1.0));
        let scale = if most < 1.0 {
            most
        } else {
            (MARKS_APART / apart).max(1.0).min(most)
        };
        let hidden = points.iter().any(|p| !free.contains(*p));
        if scale == 1.0 && !hidden {
            return false;
        }
        st.view.zoom_at(canvas, all.center(), f64::from(scale));
        // In the middle of the free part, or only as far as needed.
        let now = Rect::from_center_size(all.center(), all.size() * scale);
        let shift = |lo: f32, hi: f32, a: f32, b: f32| {
            if lo < a {
                a - lo
            } else if hi > b {
                b - hi
            } else {
                0.0
            }
        };
        st.view.pan_by(Vec2::new(
            shift(now.left(), now.right(), free.left(), free.right()),
            shift(now.top(), now.bottom(), free.top(), free.bottom()),
        ));
        true
    }

    /// Marks that are not on the part of the canvas that shows.
    fn marks_hidden(&self, st: &AppState, windows: &[Rect]) -> bool {
        let Some(canvas) = self.canvas(st) else { return false };
        let seen = |p: &Pos2| canvas.contains(*p) && !windows.iter().any(|w| w.contains(*p));
        match &self.mark {
            Some(Mark::Points(p, done)) => p.get(*done).is_some_and(|(p, _)| !seen(p)),
            Some(Mark::Drag(a, b)) => !seen(a) || !seen(b),
            _ => false,
        }
    }
}

/// The space between the marks and the edge of the canvas (points).
const EDGE: f32 = 24.0;

/// The largest part of `canvas` that no window covers.
fn free_part(canvas: Rect, windows: &[Rect]) -> Option<Rect> {
    let mut xs = vec![canvas.left(), canvas.right()];
    let mut ys = vec![canvas.top(), canvas.bottom()];
    for w in windows.iter().filter(|w| w.intersects(canvas)) {
        xs.extend([w.left(), w.right()].map(|x| canvas.x_range().clamp(x)));
        ys.extend([w.top(), w.bottom()].map(|y| canvas.y_range().clamp(y)));
    }
    let mut best = Rect::NOTHING;
    let area = |r: Rect| if r.is_positive() { r.area() } else { 0.0 };
    for &x0 in &xs {
        for &x1 in xs.iter().filter(|x| **x > x0) {
            for &y0 in &ys {
                for &y1 in ys.iter().filter(|y| **y > y0) {
                    let r = Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1));
                    if area(r) > area(best) && !windows.iter().any(|w| w.shrink(1.0).intersects(r.shrink(1.0))) {
                        best = r;
                    }
                }
            }
        }
    }
    // Almost all is under windows.
    (best.width() > 120.0 && best.height() > 100.0).then_some(best)
}

/// The fields that take a value.
const VALUE_FIELDS: [egui::accesskit::Role; 3] = [
    egui::accesskit::Role::SpinButton,
    egui::accesskit::Role::TextInput,
    egui::accesskit::Role::MultilineTextInput,
];

/// The name on the keyboard of a key to hold.
fn key_name(k: &str) -> Option<&'static str> {
    match k {
        "ctrl" if cfg!(target_os = "macos") => Some("⌘"),
        "ctrl" => Some("Ctrl"),
        "shift" => Some("Shift"),
        "alt" => Some("Alt"),
        _ => None,
    }
}

/// The same text, with small and capital letters the same.
fn same_words(a: &str, b: &str) -> bool {
    words(a).to_lowercase() == words(b).to_lowercase()
}

/// The words of a text (spaces and line breaks are one space).
fn words(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl AppState {
    /// Starts the lesson of the tutorial `id` at the stage `at` (0: the
    /// start). The Help window closes, so the canvas shows.
    ///
    /// The lesson starts from the same view as its test: the Select tool,
    /// the full ribbon, and the views that its steps turn on are off (Thread
    /// Look of the lesson before: a click on it turned it off, ADR 0256).
    pub fn start_lesson(&mut self, id: &str, at: usize) {
        crate::samples::forget_next();
        // The designs that are open are the user's.
        let known: BTreeSet<u64> = self
            .tabs
            .iter()
            .flatten()
            .map(|t| t.doc_id)
            .chain([self.doc_id])
            .collect();
        // A lesson that goes on opens its design again; with no design, it
        // starts at the start.
        let needs_design = at > 0 && Lesson::new(id, at).is_ok_and(|l| l.opens_before(at));
        let opened = needs_design && self.open_kept_lesson(id, at);
        let at = if needs_design && !opened { 0 } else { at };
        match Lesson::new(id, at) {
            Ok(mut l) => {
                l.known = known;
                if opened {
                    l.known.insert(self.doc_id);
                    l.own.insert(self.doc_id);
                    l.doc = Some(self.doc_id);
                    self.lesson_doc = Some((id.to_string(), self.doc_id));
                } else {
                    self.lesson_doc = None;
                }
                let machine_back = l.machine_back;
                self.lesson = Some(l);
                self.help.open = false;
                self.focus_canvas = true;
                if self.sketch.is_none() {
                    self.set_tool(Tool::Select);
                }
                self.hoopings_ui.mode = false;
                self.tilt.on_canvas = false;
                self.before_lesson(machine_back);
                self.keep_lesson_place();
            }
            Err(e) => self.message = e,
        }
    }

    /// Do It for Me, or Next, for the tests of the page.
    #[cfg(target_arch = "wasm32")]
    pub fn lesson_does_it(&mut self, ctx: &egui::Context, next: bool) {
        let Some(l) = &mut self.lesson else { return };
        if next {
            l.go(l.at + 1);
        } else if l.can_do() && l.auto.is_none() {
            l.start_auto(ctx.input(|i| i.time));
        }
    }

    /// Keeps the place of the lesson in the settings (a finished lesson
    /// has none).
    fn keep_lesson_place(&mut self) {
        let Some(l) = &self.lesson else { return };
        let (id, at) = (l.id.clone(), (!l.finished).then_some(l.resume));
        let mut s = self.settings.clone();
        let changed = match at {
            Some(at) => s.lessons.insert(id, at) != Some(at),
            None => s.lessons.remove(&id).is_some(),
        };
        if changed {
            self.set_settings(s);
        }
    }
}

/// Background work that a step waits for goes on.
#[cfg(test)]
pub fn is_busy(st: &AppState) -> bool {
    mend::busy(st)
}

/// The time of a click with the mouse while a lesson shows (s): a new
/// user can be slow. A finger keeps the time of the system: a long touch is
/// a right click.
const SLOW_CLICK_S: f64 = 4.0;

fn slow_clicks(ctx: &egui::Context, on: bool) {
    let usual = egui::InputOptions::default().max_click_duration;
    let want = if on { SLOW_CLICK_S } else { usual };
    if ctx.options(|o| o.input_options.max_click_duration) != want {
        ctx.options_mut(|o| o.input_options.max_click_duration = want);
    }
}

/// The lesson of the frame: the eyes, the input, the steps that are done,
/// the marks and the window. Call it at the end of the frame, when the
/// canvas and the windows have their places.
pub fn frame(ctx: &egui::Context, st: &mut AppState) {
    if ctx.plugin_opt::<Eyes>().is_none() {
        ctx.add_plugin(Eyes::default());
    }
    let Some(mut l) = st.lesson.take() else { return };
    if l.stopped {
        // The screen reader tree stays on for a screen reader.
        let keep = ctx
            .with_plugin(|e: &mut Eyes| {
                e.close();
                e.tree_before
            })
            .unwrap_or(true);
        if !keep {
            ctx.disable_accesskit();
        }
        slow_clicks(ctx, false);
        crate::dock::release_under(ctx);
        st.after_lesson();
        crate::ribbon::RECORD.with(|r| r.set(cfg!(test)));
        return;
    }
    let (nodes, input, focus) = ctx
        .with_plugin(|e: &mut Eyes| {
            if !e.on {
                e.on = true;
            }
            (std::mem::take(&mut e.nodes), std::mem::take(&mut e.input), e.focus)
        })
        .unwrap_or_default();
    ctx.enable_accesskit();
    slow_clicks(ctx, !st.touch_seen);
    let screen = Screen::now(ctx, nodes).without(ctx, &quiet_windows());
    let lang = crate::i18n::current();
    if l.texts.lang != lang {
        match l.make_texts(lang) {
            Ok(t) => l.texts = t,
            Err(e) => {
                st.message = e;
                l.texts.lang = lang.to_string();
            }
        }
    }
    let now = ctx.input(|i| i.time);
    l.now = now;
    l.focus = focus;
    l.canvas_here = std::mem::take(&mut st.canvas_shown);
    l.see_design(st);
    l.list_open = egui::Popup::is_any_open(ctx);
    let before = (l.at, l.finished);
    if let Some(id) = focus
        && screen
            .nodes
            .iter()
            .any(|n| n.id == id && steps::TEXT_FIELDS.contains(&n.role))
    {
        l.last_field = Some(id);
    }
    // The user clicked on the screen of the last frame: a click on a button
    // can close its window.
    let clicked = l.last_screen.take().unwrap_or_else(|| screen.clone());
    l.take_input(input, st, &clicked);
    l.follow_points(st);
    l.look_at_value(&screen);
    l.advance(st, &screen, now);
    // A finished lesson marks nothing (the stage of the end is the last
    // stage again).
    l.set_mark(st, &screen);
    let node = match &l.mark {
        Some(Mark::Widget(r, _)) => screen.nodes.iter().find(|n| n.rect == *r),
        _ => None,
    };
    l.mark_off = matches!(l.mark, Some(Mark::Widget(_, true))) && node.is_some_and(|n| !n.enabled);
    let on = matches!(l.mark, Some(Mark::Widget(_, true))) && !l.mark_off;
    let was = node.filter(|_| on).map(|n| (l.here(), n.rect, n.parents.clone()));
    l.mark_was.push_back(was);
    if l.mark_was.len() > 3 {
        l.mark_was.pop_front();
    }
    l.scroll_to_mark(ctx, node, now);
    l.look_at_window(ctx);
    l.look_for_trouble(st, now);
    if l.note.as_ref().is_some_and(|(_, t)| now - t > NOTE_S) {
        l.note = None;
    }
    if l.show_marks(ctx, st, &all_windows(ctx, &screen)) {
        // The marks in the new view.
        l.set_mark(st, &screen);
        ctx.request_repaint();
    }
    l.drive(ctx, st, now);
    if st.kiosk.is_none() {
        draw_marks(ctx, l.mark.as_ref().filter(|_| !l.mark_away), st.touch_seen);
        window(ctx, st, &mut l);
    }
    let windows = !screen.windows.is_empty();
    l.last_screen = Some(screen);
    let guide = if l.stopped || l.finished || st.kiosk.is_some() {
        None
    } else {
        l.guide(st)
    };
    ctx.with_plugin(|e: &mut Eyes| e.guide = guide);
    // Look again soon: a check of the design that does not agree yet (a
    // job can change the design), or the next stage. A step that waits
    // for the user looks for what the user did and for what is not right.
    if !l.finished {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(CHECK_EVERY));
    }
    let changed = before != (l.at, l.finished) || l.stopped;
    // A lesson link in the window started another lesson: it takes the
    // place of this one.
    if st.lesson.is_none() {
        if changed && l.finished {
            st.forget_lesson(&l.id);
        } else if changed && !l.stopped {
            l.keep(st, windows);
        }
        st.lesson = Some(l);
    }
    if changed {
        st.keep_lesson_place();
    }
}

/// The windows on the screen with the lesson window.
fn all_windows(ctx: &egui::Context, screen: &Screen) -> Vec<Rect> {
    let own = ctx.memory(|m| m.area_rect(egui::Id::new(WINDOW)));
    screen.windows.iter().copied().chain(own).collect()
}

impl Lesson {
    /// Finds the mark of the marked step.
    fn set_mark(&mut self, st: &AppState, screen: &Screen) {
        self.search = false;
        self.mark = if self.finished {
            None
        } else {
            self.current().and_then(|s| self.mark_of(s, st, screen))
        };
        self.search = matches!(&self.mark, Some(Mark::Widget(r, false))
            if self.current().is_some_and(|s| s.choose.is_some())
                && screen.nodes.iter().any(|n| n.rect == *r && steps::TEXT_FIELDS.contains(&n.role)));
        self.key_button = self
            .current()
            .and_then(|s| key_button(s.key.as_ref()?, st, screen))
            .map(|n| n.name);
        if let Some(Mark::Points(p, done)) = &mut self.mark {
            *done = self.seen.on_marks.min(p.len().saturating_sub(1));
        }
    }

    /// Keeps the window of the step, and sees that it is closed.
    fn look_at_window(&mut self, ctx: &egui::Context) {
        self.step_window = self.step_window.or(self.mark_window);
        self.window_closed = self
            .step_window
            .is_some_and(|w| !other_windows(ctx).iter().any(|(l, _)| *l == w));
    }

    /// A marked widget that its list or its panel does not show (it is
    /// scrolled away): scrolls to it.
    fn scroll_to_mark(&mut self, ctx: &egui::Context, node: Option<&Node>, now: f64) {
        self.mark_away = false;
        self.mark_window = None;
        self.mark_covered = match (&self.mark, node) {
            (Some(Mark::Widget(r, _)), Some(n)) => ctx.layer_id_at(r.center()).is_some_and(|l| {
                l.order == egui::Order::Middle
                    && l.id != egui::Id::new(WINDOW)
                    && !other_windows(ctx)
                        .iter()
                        .any(|(w, _)| n.parents.contains(&w.id.value()))
                    && !n.parents.contains(&l.id.value())
            }),
            _ => false,
        };
        let Some(n) = node else { return };
        // Less than this part of it shows.
        const PART: f32 = 0.6;
        self.mark_window = other_windows(ctx)
            .into_iter()
            .map(|(l, _)| l)
            .find(|l| n.parents.contains(&l.id.value()));
        let Some(shows) = visible_part(ctx, n.id) else { return };
        let hidden = !shows.is_positive()
            || shows.height() < PART * n.rect.height()
            || shows.width() < PART * n.rect.width().min(ctx.content_rect().width());
        // The mark is on the part that shows; with none, there is no mark (it
        // would be on another widget).
        self.mark_away = !shows.is_positive();
        if let (false, Some(Mark::Widget(r, _))) = (self.mark_away, &mut self.mark) {
            *r = shows;
        }
        let wait = self.scrolled.is_some_and(|(id, t)| id == n.id && now - t < 1.0);
        if hidden && !wait {
            self.scrolled = Some((n.id, now));
            ctx.with_plugin(|e: &mut Eyes| e.scroll_to(n.id));
            ctx.request_repaint();
        }
    }
}

/// The button of a touch screen for the key `key` of the draw tools.
fn key_button(key: &str, st: &AppState, screen: &Screen) -> Option<Node> {
    let names: &[&str] = match key {
        "Enter" => &["Next", "Finish"],
        "Escape" => &["Cancel", "Done"],
        _ => &[],
    };
    names
        .iter()
        .filter(|_| st.touch_seen)
        .find_map(|n| screen.in_window(tr(n)))
}

/// The part of the widget `id` that its list, its panel and the screen show.
fn visible_part(ctx: &egui::Context, id: u64) -> Option<Rect> {
    ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, w)| w)
            .find(|w| w.id.value() == id)
            .map(|w| w.interact_rect)
    })
    .map(|r| r.intersect(ctx.content_rect()))
}

/// The painter of the marks, over the program.
fn marks_painter(ctx: &egui::Context) -> egui::Painter {
    ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("lesson marks")))
}

/// The mark round a widget (a lesson, Show Me).
pub(crate) fn mark_widget(ctx: &egui::Context, r: Rect) {
    let p = marks_painter(ctx);
    p.rect_stroke(r.expand(4.0), 5.0, Stroke::new(3.0, MARK), egui::StrokeKind::Outside);
    p.rect_filled(r.expand(4.0), 5.0, MARK.gamma_multiply(0.12));
}

/// Draws the mark over the program.
fn draw_marks(ctx: &egui::Context, mark: Option<&Mark>, touch: bool) {
    let Some(mark) = mark else { return };
    let p = marks_painter(ctx);
    let stroke = Stroke::new(3.0, MARK);
    let ring = |c: Pos2, filled: bool, strong: bool| {
        let color = if strong { MARK } else { MARK.gamma_multiply(0.35) };
        if strong {
            p.circle_filled(c, 14.0, MARK.gamma_multiply(0.15));
        }
        p.circle_stroke(c, if strong { 14.0 } else { 9.0 }, Stroke::new(3.0, color));
        if filled {
            p.circle_filled(c, 3.5, color);
        }
    };
    match mark {
        Mark::Widget(r, _) => mark_widget(ctx, *r),
        Mark::Points(points, done) => {
            // The points that wait are dim, and the points that are done go.
            for (i, (c, right)) in points.iter().enumerate().skip(*done) {
                let next = i == *done;
                ring(*c, !right, next);
                let number = (points.len() > 1).then(|| (i + 1).to_string());
                let button = (next && *right && !touch).then(|| tr("right button").to_string());
                let label: Vec<String> = number.into_iter().chain(button).collect();
                if !label.is_empty() {
                    let at = *c + Vec2::new(14.0, -14.0);
                    let color = if next { MARK } else { MARK.gamma_multiply(0.5) };
                    let size = if next { 16.0 } else { 13.0 };
                    let text = p.layout_no_wrap(label.join(" · "), FontId::proportional(size), color);
                    let rect = Align2::LEFT_BOTTOM.anchor_size(at, text.size());
                    if next {
                        let back = ctx.global_style().visuals.window_fill;
                        p.rect_filled(rect.expand(2.0), 3.0, back.gamma_multiply(0.85));
                    }
                    p.galley(rect.min, text, color);
                }
            }
        }
        Mark::Drag(a, b) => {
            ring(*a, true, true);
            ring(*b, true, true);
            p.arrow(*a, (*b - *a) * 0.9, stroke);
        }
    }
}

/// The place of the lesson window: a corner of the canvas, or (`wide`) of
/// the screen below the ribbon.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Home {
    corner: Align2,
    wide: bool,
}

impl Home {
    const FIRST: Home = Home {
        corner: Align2::RIGHT_BOTTOM,
        wide: false,
    };

    fn area(self, canvas: Rect, screen: Rect) -> Rect {
        if self.wide {
            Rect::from_min_max(Pos2::new(screen.left(), canvas.top()), screen.max)
        } else {
            canvas
        }
    }

    /// The place for a window of the size `size`: where it is, or a place
    /// where it does not cover the marked widget, and covers less of the
    /// other windows.
    fn away(self, size: Vec2, canvas: Rect, screen: Rect, mark: Option<Rect>, windows: &[Rect]) -> Home {
        let cost = |h: Home| {
            let at = h
                .corner
                .align_size_within_rect(size, h.area(canvas, screen).shrink(8.0));
            let over = |r: &Rect| {
                let o = at.intersect(*r);
                if o.is_positive() { o.area() } else { 0.0 }
            };
            let covers = mark.is_some_and(|m| at.intersects(m));
            windows.iter().map(over).sum::<f32>() + if covers { 1e9 } else { 0.0 }
        };
        let now = cost(self);
        let mut best = (self, now);
        for wide in [false, true] {
            for corner in [
                Align2::RIGHT_BOTTOM,
                Align2::LEFT_BOTTOM,
                Align2::RIGHT_TOP,
                Align2::LEFT_TOP,
            ] {
                let h = Home { corner, wide };
                // A little less is not worth a move.
                if cost(h) < best.1 - 0.1 * size.x * size.y {
                    best = (h, cost(h));
                }
            }
        }
        best.0
    }
}

/// The windows on the screen but the lesson window (no lists and menus).
fn other_windows(ctx: &egui::Context) -> Vec<(egui::LayerId, Rect)> {
    let own = egui::Id::new(WINDOW);
    ctx.memory(|m| {
        let visible = m.areas().visible_layer_ids();
        m.layer_ids()
            .filter(|l| l.order == egui::Order::Middle && l.id != own && visible.contains(l))
            .filter_map(|l| m.area_rect(l.id).map(|r| (l, r)))
            .collect()
    })
}

/// What the user clicked in the lesson window.
#[derive(Default)]
struct Asked {
    link: Option<String>,
    back: bool,
    next: bool,
    full_ribbon: bool,
    mend: bool,
    auto: bool,
    tutorial: bool,
    stop: bool,
    show: bool,
}

/// The lesson window: the stage, what to do, and Back, Skip or Next, the
/// tutorial and Stop.
fn window(ctx: &egui::Context, st: &mut AppState, l: &mut Lesson) {
    // The id is the English title ([`WINDOW`]; F1 opens its topic).
    let id = egui::Id::new("Lesson");
    let mut open = true;
    let mut ask = Asked::default();
    let area = l.place_window(ctx, st, id);
    let win = crate::dock::docked_at(
        crate::kit::Window::new(tr("Lesson")).id(id),
        ctx,
        id,
        area,
        l.home.corner,
    );
    let hidden = l.marks_hidden(st, &all_windows(ctx, &Screen::now(ctx, Vec::new())));
    let shown = win
        .open(&mut open)
        .resizable(false)
        .default_width(WINDOW_W)
        .show(ctx, |ui| {
            ui.set_max_width(WINDOW_W.min(ctx.content_rect().width() - 32.0));
            ui.label(RichText::new(&l.texts.title).strong());
            // Simple mode hides commands and tabs that the steps use.
            if st.settings.simple_mode && !l.finished {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ui.visuals().warn_fg_color, tr("The lessons use the full ribbon."));
                    ask.full_ribbon = ui.button(tr("Full Ribbon")).clicked();
                });
            }
            if l.finished {
                finished_part(ui, l, &mut ask);
            } else {
                stage_part(ui, st, l, hidden, &mut ask);
            }
        });
    // The user reads: the stage does not go on while the pointer is in the
    // lesson window (a finger has no place when it is up).
    if let (Some(at), Some(r)) = (l.done_at, shown)
        && !st.touch_seen
        && l.now - l.done_from < READ_S
        && ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| r.response.rect.contains(p))
    {
        l.done_at = Some(at.max(l.now - NEXT_AFTER * 0.5));
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(CHECK_EVERY));
    }
    if !open {
        ask.stop = true;
    }
    do_asked(ctx, st, l, ask);
}

/// The end of the lesson: what comes next.
fn finished_part(ui: &mut egui::Ui, l: &Lesson, ask: &mut Asked) {
    ui.add_space(6.0);
    ui.label(RichText::new(tr("You did all the steps of the lesson.")).color(ok_color(ui)));
    if l.machine_back {
        ui.label(tr(
            "When you close the lesson, the program takes your own machine and hoop again.",
        ));
    }
    if !l.texts.next.is_empty() {
        ui.add_space(4.0);
        ui.label(tr("Next:"));
        for item in &l.texts.next {
            if let Some(to) = help::show_spans(ui, item, false) {
                ask.link = Some(to);
            }
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ask.stop = ui.button(tr("Close")).clicked();
        ask.back = ui
            .button(tr("◀ Back"))
            .on_hover_text(tr(
                "Go to the step before. The design goes back to the start of that step.",
            ))
            .clicked();
    });
}

/// The stage: its text, the step to do now, and the buttons.
fn stage_part(ui: &mut egui::Ui, st: &AppState, l: &Lesson, hidden: bool, ask: &mut Asked) {
    let n = l.stages.len();
    ui.horizontal(|ui| {
        ui.weak(fill("Step {} of {}", &[&(l.at + 1), &n]));
        if let Some((heading, _)) = l.texts.stages.get(l.at) {
            ui.weak("·");
            ui.weak(heading);
        }
    });
    ui.add(egui::ProgressBar::new((l.at as f32 + 1.0) / n.max(1) as f32).desired_height(4.0));
    ui.add_space(4.0);
    if let Some((_, lines)) = l.texts.stages.get(l.at) {
        for line in lines {
            let shown = ui.horizontal_top(|ui| {
                match line {
                    Line::Numbered(k, _) => {
                        ui.add_sized([18.0, 14.0], egui::Label::new(format!("{k}.")));
                    }
                    Line::Bullet(_) => {
                        ui.add_sized([18.0, 14.0], egui::Label::new("•"));
                    }
                    Line::Para(_) => {}
                }
                let (Line::Numbered(_, t) | Line::Bullet(t) | Line::Para(t)) = line;
                help::show_spans(ui, t, false)
            });
            if let Some(to) = shown.inner {
                ask.link = Some(to);
            }
        }
    }
    ui.add_space(4.0);
    let done = l.current().is_none();
    if done {
        if l.stage()
            .steps
            .iter()
            .any(|s| s.expect.is_some() || (!s.test_only && s.acts()))
        {
            ui.label(RichText::new(format!("✔ {}", tr("Done."))).color(ok_color(ui)));
        }
    } else if let Some(hint) = l.current().and_then(|s| l.hint(s, st.touch_seen)) {
        egui::Frame::new()
            .fill(MARK.gamma_multiply(0.15))
            .corner_radius(4.0)
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("▶").color(MARK));
                    help::show_spans(ui, &hint, false);
                });
                ui.horizontal_wrapped(|ui| {
                    // The part of the stage: "2 of 5".
                    let own: Vec<usize> = (0..l.stage().steps.len())
                        .filter(|j| !l.stage().steps[*j].test_only && l.stage().steps[*j].acts())
                        .collect();
                    if own.len() > 1
                        && let Some(k) = own.iter().position(|j| *j == l.step)
                    {
                        ui.weak(fill("Part {} of {}", &[&(k + 1), &own.len()]));
                    }
                    if l.can_do() && l.trouble.is_none() {
                        ask.auto = ui
                            .add_enabled(l.auto.is_none(), egui::Button::new(tr("Do It for Me")))
                            .on_hover_text(tr("The lesson does this one step: watch where it clicks."))
                            .clicked();
                    }
                    if hidden && l.trouble.is_none() {
                        ask.show = ui
                            .button(tr("Show the Marks"))
                            .on_hover_text(tr("Move the view to the marks on the canvas."))
                            .clicked();
                    }
                });
            });
    }
    let warn = ui.visuals().warn_fg_color;
    if l.trouble.is_none() {
        if let Some((note, _)) = &l.note {
            ui.label(RichText::new(note).color(warn));
        } else if let Some(text) = l.current().and_then(|s| l.wrong_text(s)) {
            ui.label(RichText::new(text).color(warn));
        }
    }
    if let Some(t) = l.trouble {
        ui.label(RichText::new(t.text()).color(warn));
        for m in &l.misses {
            ui.label(RichText::new(m.text()).weak());
        }
        ask.mend = t.mends()
            && ui
                .button(RichText::new(tr("Put It Right")).strong())
                .on_hover_text(tr(
                    "Take the design, the selection and the tool back to the start of the step, and do it again.",
                ))
                .clicked();
    }
    // The pictures of the stage: what it looks like (a phone has no room).
    let room = !st.panels_below;
    for name in l
        .stage()
        .steps
        .iter()
        .filter_map(|s| s.picture.as_deref())
        .filter(|_| room)
    {
        let picture = help::picture_texture(ui.ctx(), name);
        if !matches!(picture, help::HelpPicture::Not) {
            // Not too high for a small screen.
            let high = 0.22 * ui.ctx().content_rect().height();
            let width = ui.available_width();
            picture.show(ui, name, |size| (width / size.x).min(0.5).min(high / size.y));
        }
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ask.back = ui
            .add_enabled(l.at > 0, egui::Button::new(tr("◀ Back")))
            .on_hover_text(tr(
                "Go to the step before. The design goes back to the start of that step.",
            ))
            .clicked();
        let next = if done { tr("Next ▶") } else { tr("Skip ▶") };
        ask.next = ui
            .button(next)
            .on_hover_text(tr("Go to the next step. The design stays as it is."))
            .clicked();
        ask.tutorial = ui
            .button(tr("Tutorial"))
            .on_hover_text(tr("Open the tutorial of this lesson in the Help window."))
            .clicked();
        ask.stop = ui
            .button(tr("Stop the Lesson"))
            .on_hover_text(tr(
                "Stop the lesson. The program keeps its place: the tutorial in the Help window can go on from it.",
            ))
            .clicked();
    });
}

impl Lesson {
    /// Puts the lesson window where it does not cover the marked widget, and
    /// its text in front of the other windows. Gives the area of its corner.
    fn place_window(&mut self, ctx: &egui::Context, st: &AppState, id: egui::Id) -> Option<Rect> {
        let canvas = st.canvas_rect?;
        let screen = ctx.content_rect();
        let Some(own) = ctx.memory(|m| m.area_rect(id)) else {
            return Some(self.home.area(canvas, screen));
        };
        let layer = egui::LayerId::new(egui::Order::Middle, id);
        let mark = match &self.mark {
            Some(Mark::Widget(r, _)) => Some(r.expand(6.0)),
            _ => None,
        };
        let others = other_windows(ctx);
        let rects: Vec<Rect> = others.iter().map(|(_, r)| *r).collect();
        // On a phone the canvas is small: the window goes to the panels under
        // it while the user works on the canvas.
        let mut rects = rects;
        if st.panels_below && mark.is_none() {
            rects.extend([canvas; 3]);
        }
        self.home = self.home.away(own.size(), canvas, screen, mark, &rects);
        let held = ctx.input(|i| i.pointer.any_down());
        if mark.is_some_and(|m| own.intersects(m) && !held) {
            // The user put the window there: it goes back to a corner.
            crate::dock::release(ctx, id);
        }
        // Another window is over the mark (on a small screen, the lesson
        // window can have no other place): the window with the mark goes in
        // front.
        if let (Some(m), Some(window), false) = (mark, self.mark_window, held)
            && ctx
                .layer_id_at(m.center())
                .is_some_and(|l| l != window && l.order == egui::Order::Middle)
        {
            ctx.move_to_top(window);
        } else if self.raised != Some(self.here()) && !held {
            self.raised = Some(self.here());
            ctx.move_to_top(layer);
        }
        Some(self.home.area(canvas, screen))
    }

    /// What is wrong in the field of the step (the text that the user typed
    /// is after the text that was there).
    fn wrong_text(&self, s: &Step) -> Option<String> {
        let want = s.text.as_ref()?;
        let typed = words(&self.seen.typed);
        (typed.contains(&words(want)) && self.mark.is_some()).then(|| {
            tr("The field has other text too. Click in the field, push Ctrl+A to select all of it, and type again.")
                .to_string()
        })
    }
}

/// Does what the user clicked in the lesson window.
fn do_asked(ctx: &egui::Context, st: &mut AppState, l: &mut Lesson, mut ask: Asked) {
    if l.now - l.went_on < TOO_SOON_S {
        // The stage changed under the pointer: the click was for Next, and
        // the lesson did that already.
        (ask.next, ask.back, ask.auto, ask.mend) = (false, false, false, false);
    }
    if ask.stop {
        l.stopped = true;
        return;
    }
    if ask.tutorial {
        let heading = l.texts.stages.get(l.at).map(|(h, _)| h.clone());
        st.open_help(&l.id, heading.as_deref());
    }
    if ask.show {
        l.viewed = None;
    }
    if ask.auto {
        l.start_auto(l.now);
        ctx.request_repaint();
    }
    if ask.mend {
        l.mend(st);
        ctx.request_repaint();
    }
    if ask.back {
        let to = if l.finished { l.at } else { l.at.saturating_sub(1) };
        l.go_back_to(st, (to, 0));
        l.held = true;
    } else if ask.next {
        l.go(l.at + 1);
    }
    if ask.full_ribbon {
        st.run(Cmd::Toggle(crate::ribbon::Flag::SimpleMode), ctx);
    }
    if let Some(to) = ask.link {
        if let Some(name) = to.strip_prefix(crate::samples::LINK) {
            if st.open_sample(name) {
                l.opened(name);
            }
        } else if let Some(rest) = to.strip_prefix(LINK) {
            // A lesson link in the lesson: that lesson in place of this one.
            let (tutorial, at) = rest.split_once('@').unwrap_or((rest, "0"));
            st.start_lesson(tutorial, at.parse().unwrap_or(0));
        } else if let Some(text) = to.strip_prefix(crate::show_me::LINK) {
            st.show_link(text);
        } else {
            st.open_help(&to, None);
        }
    }
}

#[cfg(test)]
impl Mark {
    /// The point `p` is in the mark: in the widget, or at a point of the
    /// canvas (the start of a drag).
    pub fn has(&self, p: Pos2) -> bool {
        match self {
            Mark::Widget(r, _) => r.expand(4.0).contains(p),
            Mark::Points(points, _) => points.iter().any(|(c, _)| c.distance(p) < 3.0),
            Mark::Drag(a, _) => a.distance(p) < 3.0,
        }
    }
}

/// What the tests see of a lesson.
#[cfg(test)]
impl Lesson {
    /// The stage and the step that is marked (the number of stages when
    /// the lesson is finished).
    pub fn position(&self) -> (usize, usize) {
        if self.finished {
            (self.stages.len(), 0)
        } else {
            (self.at, self.step)
        }
    }

    /// The user clicks Next.
    pub fn next(&mut self) {
        self.go(self.at + 1);
    }

    /// The user closes the lesson.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// The user goes back to the stage `at`.
    pub fn back_to(&mut self, st: &mut AppState, at: usize) {
        self.go_back_to(st, (at, 0));
        self.held = true;
    }

    /// The user clicks Do It for Me (if it is there).
    pub fn do_it(&mut self) {
        if self.auto.is_none() && self.can_do() && self.arrived == Some(self.here()) && self.note.is_none() {
            self.start_auto(self.now);
        }
    }

    /// The command of the marked step opens a window of the system.
    pub fn system_window(&self) -> Option<Cmd> {
        let s = self.current().filter(|s| s.check_only)?;
        let here: Vec<&str> = s.command.as_deref()?.split(" > ").map(tr).collect();
        steps::any_command_at(&here).ok()
    }

    /// The user clicks Put It Right, if it is there.
    pub fn put_right(&mut self, st: &mut AppState) -> bool {
        let there = self.trouble.is_some_and(Trouble::mends);
        if there {
            self.mend(st);
        }
        there
    }

    /// What stops the lesson: a message, or something that is not right.
    pub fn failed(&self) -> Option<String> {
        let trouble = self.trouble.map(|t| t.text().to_string());
        self.note.as_ref().map(|(n, _)| n.clone()).or(trouble)
    }

    /// The lesson for a message of a test.
    pub fn state(&self) -> String {
        let hint = self.current().and_then(|s| self.hint(s, false));
        format!("{hint:?}, the mark {:?}, {:?}", self.mark, self.misses)
    }

    /// The number of stages.
    pub fn len(&self) -> usize {
        self.stages.len()
    }

    /// The stage is done, and the user only reads it or came back to it: it
    /// waits for Next.
    pub fn waits_for_next(&self) -> bool {
        !self.finished && self.current().is_none() && (!self.stage().acts() || self.held)
    }

    /// The stage is done and goes on by itself.
    pub fn goes_on(&self) -> bool {
        !self.finished && self.current().is_none() && self.stage().acts() && !self.held
    }

    /// The mark of the last frame.
    pub fn mark(&self) -> Option<Mark> {
        self.mark.clone()
    }

    /// The checks of the marked step that do not agree (English).
    pub fn misses(&self) -> Vec<String> {
        self.misses.iter().map(Miss::english).collect()
    }
}

fn ok_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(110, 200, 120)
    } else {
        Color32::from_rgb(30, 120, 50)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start design of a lesson can wait for its font (a page): the step
    /// is not done before the design is open.
    #[test]
    fn a_lesson_waits_for_the_font_of_its_start_design() {
        let mut h = crate::test_util::Harness::new();
        let ctx = crate::test_util::ready_context();
        h.st.start_lesson("tutorial-puff-cap", 0);
        let mine = h.st.doc_id;
        let click = |st: &mut AppState| {
            let mut l = st.lesson.take().unwrap();
            let ask = Asked {
                link: Some(format!("{}cap-front", crate::samples::LINK)),
                ..Default::default()
            };
            do_asked(&ctx, st, &mut l, ask);
            let done = !l.seen.opened.is_empty();
            st.lesson = Some(l);
            done
        };
        crate::samples::set_away(vec!["Block Sans"]);
        assert!(!click(&mut h.st), "the design is not open");
        assert_eq!(h.st.doc_id, mine);
        crate::samples::set_away(Vec::new());
        h.st.poll_samples();
        assert_ne!(h.st.doc_id, mine);
        assert_eq!(h.st.lesson.as_ref().unwrap().seen.opened, ["cap-front"]);
    }

    #[test]
    fn the_window_id_is_its_english_title() {
        assert_eq!(WINDOW, "Lesson");
        assert!(help::WINDOW_HELP.contains(&(WINDOW, help::TUTORIALS_ID)));
    }

    /// The text of a stage names what its steps click, in each language.
    #[test]
    fn the_text_of_a_stage_names_its_steps() {
        let plain = |s: &str| {
            s.replace("**", "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let mut misses = Vec::new();
        for lang in ["en", "de", "es", "ja"] {
            crate::i18n::set_language(lang);
            for (id, _) in steps::HELP_STEPS {
                let mut l = Lesson::new(id, 0).unwrap_or_else(|e| panic!("{e}"));
                l.texts = l.make_texts(lang).unwrap_or_else(|e| panic!("{lang}: {e}"));
                for (k, (stage, text)) in l.stages.iter().zip(&l.texts.stages).enumerate() {
                    let text = plain(&format!("{text:?}"));
                    for s in stage.steps.iter().filter(|s| !s.test_only) {
                        let command = s.command.as_deref().and_then(|c| c.rsplit(" > ").next());
                        // ("Add the other three in the same way.")
                        let same = *id == "tutorial-multi-needle" && s.button.as_deref() == Some("Add");
                        for name in [command, s.button.as_deref().filter(|_| !same)].into_iter().flatten() {
                            let here = plain(tr(name).trim_end_matches('…'));
                            if !text.contains(&here) {
                                misses.push(format!("{lang} {id} stage {}: {name} ({here}) in {text}", k + 1));
                            }
                        }
                    }
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    /// Each step file is a lesson: its stages are items of its topic, in
    /// each language.
    #[test]
    fn each_step_file_is_a_lesson() {
        for (id, _) in steps::HELP_STEPS {
            let mut l = Lesson::new(id, 0).unwrap_or_else(|e| panic!("{e}"));
            assert!(l.len() > 1, "{id}");
            for lang in ["de", "es", "ja"] {
                l.texts = l.make_texts(lang).unwrap_or_else(|e| panic!("{lang}: {e}"));
                assert_eq!(l.texts.stages.len(), l.len());
            }
        }
    }

    /// A stage shows its item and the items after it, up to the item of
    /// the next stage in its section; a stage of item 0 shows the section.
    #[test]
    fn a_stage_shows_its_items() {
        let l = Lesson::new("tutorial-first-design", 0).unwrap();
        let t = &l.texts;
        let numbers = |k: usize| -> Vec<u32> {
            t.stages[k]
                .1
                .iter()
                .filter_map(|l| match l {
                    Line::Numbered(n, _) => Some(*n),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(t.stages[0].0, "Open the start design");
        assert_eq!(numbers(0), [1, 2], "the second item only says what shows");
        assert_eq!(numbers(1), [1]);
        let check = t.stages.iter().position(|(h, _)| h == "Check it").unwrap();
        assert!(t.stages[check].1.iter().any(|l| matches!(l, Line::Bullet(_))));
        assert!(!t.next.is_empty(), "the Next links");
    }
}
