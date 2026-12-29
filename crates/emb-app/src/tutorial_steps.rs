//! The tutorials as steps that the program does (P19 Part 2, ADR 0162).
//! Test code only: nothing of this file is in the program that users get.
//!
//! - `docs/help/steps/<id>.toml` has the steps of the tutorial `<id>`
//!   (`steps.rs`): the clicks and keys of a user, the checks of the design,
//!   and the pictures of the topic. [`Runner`] does them in the whole
//!   program (the ribbon, the windows, the canvas) with no screen, with the
//!   studio of `pictures.rs`. A step names a command by its place in
//!   English (`Digitize > Basic Shapes > Ellipse`) and a button by its English
//!   text; the runner finds them in the language of the run.
//! - `each_lesson_follows_its_steps` starts the lesson of each tutorial
//!   (`lesson.rs`, ADR 0177) and does the steps: the lesson marks the
//!   widget or the point that each step clicks, sees each step done, and
//!   comes to its end.
//! - `each_tutorial_runs_in_each_language` does each step file in each
//!   language. A step that does not find its command, its button or its
//!   window, or a check that does not agree, makes the test fail.
//! - `the_places_in_the_tutorials_are_in_the_program` is the quick check
//!   of all tutorials: each bold place with " > " is a tab, a panel, a
//!   command or an item of the File menu, in the language of the topic.
//! - `write_tutorial_pictures` (ignored) writes the pictures of the
//!   tutorials to `docs/help/pictures`: a picture of the canvas has no text
//!   and is one file; a picture of a window is one file for each language.
//!
//! ```text
//! cargo test --release -p emb-app -- --ignored write_tutorial_pictures
//! ```

use std::path::{Path, PathBuf};

use eframe::egui::accesskit::Role;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2};
use emb_geom::Point;

use crate::app::EmbApp;
use crate::i18n::tr;
use crate::manipulate::ViewMap;
use crate::pictures::{Picture, Studio, base};
use crate::ribbon::{RibbonTab, SelInfo, button_rect};
use crate::steps::{Expect, Node, Screen, Step, TEXT_FIELDS, command_at, file_command_at, nodes_of};

/// The languages of the help.
const LANGUAGES: [&str; 4] = ["en", "de", "es", "ja"];

/// A screen so wide that no panel of the ribbon folds (a folded panel
/// stays open as a menu, and shows in the pictures of windows).
const SCREEN: Vec2 = Vec2::new(3840.0, 1600.0);

/// The step files (built into the program): the id of the tutorial and
/// the text of its steps.
pub(crate) fn step_files() -> Vec<(String, String)> {
    crate::steps::HELP_STEPS
        .iter()
        .map(|(id, text)| (id.to_string(), text.to_string()))
        .collect()
}

/// The steps that make the pictures of a topic that is no tutorial
/// (`docs/help/scenes`, ADR 0381): the id of the topic and the text. They
/// are not in the program.
#[cfg(test)]
fn scene_files() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/help/scenes");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    files
        .into_iter()
        .map(|f| {
            let id = f.file_stem().unwrap().to_string_lossy().into_owned();
            (id, std::fs::read_to_string(&f).unwrap())
        })
        .collect()
}

/// Checks a place of a topic (in the language of now): a command (see
/// [`command_at`]), `Tab > Panel`, or `File > Item` (`file` is the File
/// menu). The "…" at the end of an item is not needed.
fn check_place(place: &[&str], file: &[String]) -> Result<(), String> {
    if place.first() == Some(&tr("File")) {
        let item = |s: &str| s.trim_end_matches('…').to_string();
        return match place {
            [_, name] if file.iter().any(|f| item(f) == item(name)) => Ok(()),
            _ => Err(format!("no File menu item \"{}\" in {file:?}", place.join(" > "))),
        };
    }
    if let [tab, panel] = place
        && let Some(t) = RibbonTab::ALL.iter().find(|t| t.label() == *tab)
        && PANEL_CONTEXT.with(|ctx| crate::ribbon::help_panels(*t, ctx).iter().any(|p| p.title == *panel))
    {
        return Ok(());
    }
    if let [tab, menu] = place
        && RIBBON_MENUS.iter().any(|(t, m)| t.label() == *tab && tr(m) == *menu)
    {
        return Ok(());
    }
    command_at(place).map(|_| ())
}

/// The menus of the ribbon that are not a command: a topic can name them.
const RIBBON_MENUS: [(RibbonTab, &str); 3] = [
    (RibbonTab::View, "Panels"),
    (RibbonTab::View, "Views"),
    (RibbonTab::View, "Lighting"),
];

thread_local! {
    /// A context after one frame, for the panels of the ribbon: on macOS
    /// they read the fonts for the keys of their shortcuts (⌘, ⌥), and a
    /// new context has no fonts (the practice build of v0.6.0 stopped
    /// there).
    static PANEL_CONTEXT: egui::Context = crate::test_util::ready_context();
}

/// The widgets of the screen reader tree of a frame.
fn tree(out: &egui::FullOutput) -> Vec<Node> {
    out.platform_output
        .accesskit_update
        .as_ref()
        .map(nodes_of)
        .unwrap_or_default()
}

/// A picture that a step made: its name, if it has text (a picture for
/// each language), and the picture (`None` when the run does not paint).
struct Made {
    name: String,
    text: bool,
    picture: Option<Picture>,
}

/// How the hand of the user is: the lessons must work for a new user who
/// does not click exactly (ADR 0256).
#[derive(Debug, Clone, Copy, Default)]
struct Hand {
    /// A click on the canvas is this far from its point (points on the
    /// screen), each click in another direction.
    off: f32,
    /// The button stays down this number of frames, and the pointer moves
    /// a little.
    slow: usize,
    /// The views that an earlier lesson turned on are on.
    views_on: bool,
}

/// The whole program in one language, and the steps that it did.
struct Runner {
    studio: Studio,
    app: EmbApp,
    nodes: Vec<Node>,
    /// Paint the pictures (else only find their areas).
    paint: bool,
    made: Vec<Made>,
    /// The places of the clicks and the starts of the drags of the step.
    clicked: Vec<Pos2>,
    hand: Hand,
    /// The size of the window.
    size: Vec2,
}

impl Runner {
    fn new(lang: &str, paint: bool) -> Runner {
        Runner::sized(lang, paint, SCREEN)
    }

    fn sized(lang: &str, paint: bool, size: Vec2) -> Runner {
        crate::i18n::set_language(lang);
        let mut st = base(lang);
        st.save_settings = false;
        let studio = Studio::new();
        studio.ctx.enable_accesskit();
        let mut r = Runner {
            studio,
            app: EmbApp::for_test(st),
            nodes: Vec::new(),
            paint,
            made: Vec::new(),
            clicked: Vec::new(),
            hand: Hand::default(),
            size,
        };
        r.settle();
        r
    }

    fn frame(&mut self, events: Vec<Event>) {
        let out = self.studio.input(&mut self.app, self.size, events);
        self.nodes = tree(&out);
    }

    /// Frames until the windows have their sizes and the background work
    /// of the program is done (or a short time went by).
    fn settle(&mut self) {
        for i in 0..40 {
            let out = self.studio.input(&mut self.app, self.size, Vec::new());
            self.nodes = tree(&out);
            let wait = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map_or(std::time::Duration::MAX, |v| v.repaint_delay);
            if i >= 3 {
                // (A lesson looks again all the time, so its frames do not end.)
                let lesson = i >= 8 && self.app.state().lesson.is_some();
                if lesson || wait > std::time::Duration::from_millis(300) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        // The background work of the Picture to Design wizard (at most two
        // minutes, as its tests), the search for the fonts of the computer
        // (the font lists change when it ends) and Convert to Satin.
        let start = std::time::Instant::now();
        while (self
            .app
            .state()
            .wizard
            .as_ref()
            .is_some_and(|w| w.working() || w.editing())
            || self.app.state().fonts.scanning()
            || self.app.state().convert_job.is_some())
            && start.elapsed() < std::time::Duration::from_secs(120)
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let out = self.studio.input(&mut self.app, self.size, Vec::new());
            self.nodes = tree(&out);
        }
    }

    fn press(&mut self, at: Pos2, mods: Modifiers, pressed: bool) -> Event {
        let _ = self;
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: mods,
        }
    }

    fn click_at(&mut self, at: Pos2, mods: Modifiers) {
        self.click_with(at, mods, PointerButton::Primary);
    }

    fn click_with(&mut self, at: Pos2, mods: Modifiers, button: PointerButton) {
        self.clicked.push(at);
        let ev = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: mods,
        };
        let (down, up) = (ev(true), ev(false));
        self.frame(vec![Event::ModifiersChanged(mods), Event::PointerMoved(at)]);
        self.frame(vec![down]);
        self.frame(vec![up]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.settle();
    }

    /// A click of the hand of the user on a point of the canvas: near the
    /// point, slow, and the pointer moves while the button is down.
    fn click_canvas(&mut self, at: Pos2, mods: Modifiers, button: PointerButton) {
        let hand = self.hand;
        if hand.off == 0.0 && hand.slow == 0 {
            return self.click_with(at, mods, button);
        }
        let from = at + self.shake();
        let ev = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: mods,
        };
        self.frame(vec![Event::ModifiersChanged(mods), Event::PointerMoved(from)]);
        self.frame(vec![ev(from, true)]);
        for i in 0..hand.slow {
            let to = from + Vec2::angled(i as f32) * 4.0;
            self.frame(vec![Event::PointerMoved(to)]);
        }
        let to = if hand.slow > 0 {
            from + Vec2::new(4.0, 0.0)
        } else {
            from
        };
        self.frame(vec![ev(to, false)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.settle();
        self.clicked.push(at);
    }

    /// The error of the hand for the next click.
    fn shake(&self) -> Vec2 {
        Vec2::angled(self.clicked.len() as f32 * 2.4) * self.hand.off
    }

    fn drag(&mut self, from: Pos2, to: Pos2, mods: Modifiers) {
        self.clicked.push(from);
        let (from, to) = (from + self.shake(), to - self.shake());
        let (down, up) = (self.press(from, mods, true), self.press(to, mods, false));
        self.frame(vec![Event::ModifiersChanged(mods), Event::PointerMoved(from)]);
        self.frame(vec![down]);
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            self.frame(vec![Event::PointerMoved(from + (to - from) * t)]);
        }
        self.frame(vec![up]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.settle();
    }

    fn key(&mut self, key: Key) {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
        self.settle();
    }

    /// The place on the screen of a point of the design (mm).
    fn point_at(&mut self, p: [f64; 2]) -> Result<Pos2, String> {
        let st = self.app.state();
        let rect = st.canvas_rect.ok_or("the canvas does not show")?;
        Ok(ViewMap::new(rect, st.view, st.doc.design()).to_screen(Point::new(p[0], p[1])))
    }

    /// Sets the field after `label` to `value`: a click on it, all its
    /// text selected, the value typed, Enter.
    fn set_field(&mut self, label: &str, value: &str) -> Result<(), String> {
        let f = self
            .screen()
            .after_label(label, &[Role::SpinButton, Role::TextInput, Role::MultilineTextInput])?;
        if !f.enabled {
            return Err(format!("the field \"{label}\" is off"));
        }
        self.click_select_all(&f);
        self.frame(vec![Event::Text(value.to_string())]);
        self.key(Key::Enter);
        Ok(())
    }

    /// A click on the text field `f`, then Ctrl+A: what is typed next
    /// replaces its text.
    fn click_select_all(&mut self, f: &Node) {
        self.click_at(f.rect.center(), Modifiers::NONE);
        let all = |pressed| Event::Key {
            key: Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        self.frame(vec![Event::ModifiersChanged(Modifiers::COMMAND), all(true)]);
        self.frame(vec![all(false), Event::ModifiersChanged(Modifiers::NONE)]);
    }

    /// Chooses `item` in the list after `label`. A long list that does
    /// not show the item gets the item typed in its search field, or, with
    /// none, scrolls down with the wheel of the mouse (as a user does).
    fn choose(&mut self, label: &str, item: &str) -> Result<(), String> {
        let list = self.screen().after_label(label, &[Role::ComboBox])?;
        // Not the lesson window: it changes its size when a step is done.
        let before = self.screen().windows;
        let fields: Vec<Rect> = self
            .nodes
            .iter()
            .filter(|n| TEXT_FIELDS.contains(&n.role))
            .map(|n| n.rect)
            .collect();
        self.click_at(list.rect.center(), Modifiers::NONE);
        // The open list: the area that was not there before the click (it
        // opens under the list button, or over it near the bottom). An item
        // shows when it is all in it (not under the window behind it).
        let open = self.screen().windows.into_iter().find(|w| !before.contains(w));
        let shown = |r: &Runner| {
            r.screen()
                .list_item(item)
                .filter(|n| open.is_none_or(|o| o.expand(1.0).contains_rect(n.rect)))
        };
        if shown(self).is_none() {
            // The search field of the list: a field that came with it (not
            // a field of the window under it).
            let search = self
                .screen()
                .text_field(tr("Search"))
                .ok()
                .filter(|f| !fields.contains(&f.rect));
            if let Some(search) = search {
                self.click_select_all(&search);
                self.frame(vec![Event::Text(item.to_string())]);
                self.settle();
            } else {
                let at = open.map_or(list.rect.center_bottom() + Vec2::new(0.0, 40.0), |r| r.center());
                for _ in 0..80 {
                    if shown(self).is_some() {
                        break;
                    }
                    self.frame(vec![
                        Event::PointerMoved(at),
                        Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: Vec2::new(0.0, -30.0),
                            phase: egui::TouchPhase::Move,
                            modifiers: Modifiers::NONE,
                        },
                    ]);
                    // Frames until the list stops (it scrolls smoothly).
                    for _ in 0..4 {
                        self.frame(Vec::new());
                    }
                }
            }
        }
        let n = shown(self).ok_or_else(|| {
            format!(
                "no item \"{item}\" in the list \"{label}\" (the windows have {:?})",
                self.screen().window_names()
            )
        })?;
        self.click_at(n.rect.center(), Modifiers::NONE);
        Ok(())
    }

    fn click_tab(&mut self, label: &str) -> Result<(), String> {
        let rect = button_rect(label, false).ok_or_else(|| format!("no tab \"{label}\""))?;
        self.click_at(rect.center(), Modifiers::NONE);
        Ok(())
    }

    /// Does one step.
    fn step(&mut self, s: &Step) -> Result<(), String> {
        let mods = holding(&s.holding)?;
        self.clicked.clear();
        if let Some(file) = &s.font_file {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
            self.app.state().fonts.add_computer_font(&path)?;
        }
        if let Some(name) = &s.open {
            if crate::samples::design(name).is_none() {
                return Err(format!("no start design \"{name}\""));
            }
            self.app.state().open_sample(name);
            self.settle();
        }
        if let Some(tab) = &s.tab {
            self.click_tab(tr(tab))?;
        }
        if let Some(place) = &s.command {
            let english: Vec<&str> = place.split(" > ").collect();
            let here: Vec<&str> = english.iter().map(|p| tr(p)).collect();
            if let Some((_, group, item)) = file_command_at(&here) {
                let file = button_rect("File", false).ok_or("no File button")?;
                self.click_at(file.center(), Modifiers::NONE);
                let at = button_rect(&format!("File > {group}"), true).ok_or(format!("no group \"{group}\""))?;
                self.frame(vec![Event::PointerMoved(at.center())]);
                self.settle();
                let node = self.screen().in_window(item);
                let node = node.ok_or_else(|| format!("no \"{item}\" in the File menu"))?;
                self.click_at(node.rect.center(), Modifiers::NONE);
                return Ok(());
            }
            let (cmd, tab, panel) = command_at(&here)?;
            if english.len() > 1 {
                self.click_tab(tab.label())?;
            }
            let label = cmd.meta().1;
            let st = self.app.state();
            if !st.can(cmd, &SelInfo::of(st)) {
                return Err(format!("the command \"{place}\" can not run now"));
            }
            if !s.check_only {
                // A panel that does not fit is one button; a click on it
                // shows the panel.
                let more = format!("{}{label}", crate::ribbon::MORE_KEY);
                if button_rect(label, true).is_none() && button_rect(&more, true).is_none() {
                    let folded = format!("{} {}", tr(panel), egui_phosphor::regular::CARET_DOWN);
                    let rect = button_rect(&folded, true).ok_or_else(|| format!("no button \"{label}\""))?;
                    self.click_at(rect.center(), Modifiers::NONE);
                }
                match button_rect(label, true) {
                    Some(rect) => self.click_at(rect.center(), Modifiers::NONE),
                    // A command under the arrow of a drop-down button: the
                    // arrow, then the command in its menu.
                    None => {
                        let arrow = button_rect(&more, true).ok_or_else(|| format!("no button \"{label}\""))?;
                        self.click_at(arrow.center(), Modifiers::NONE);
                        let item = self
                            .screen()
                            .in_window(label)
                            .ok_or_else(|| format!("no \"{label}\" under the arrow"))?;
                        self.click_at(item.rect.center(), Modifiers::NONE);
                    }
                }
            }
        }
        if let Some(name) = &s.thread {
            let n = self.screen().node(name)?;
            self.click_at(n.rect.center(), Modifiers::NONE);
        }
        if let Some([a, b]) = s.drag {
            let (from, to) = (self.point_at(a)?, self.point_at(b)?);
            self.drag(from, to, mods);
        }
        if let Some(p) = s.click {
            let at = self.point_at(p)?;
            self.click_canvas(at, mods, PointerButton::Primary);
        }
        for c in &s.clicks {
            let (button, p) = match c.as_slice() {
                [x, y] => (PointerButton::Primary, [*x, *y]),
                [x, y, r] if *r == 1.0 => (PointerButton::Secondary, [*x, *y]),
                _ => return Err(format!("a click is [x, y] or [x, y, 1], not {c:?}")),
            };
            let at = self.point_at(p)?;
            self.click_canvas(at, mods, button);
        }
        if let Some(k) = &s.key {
            let key = Key::from_name(k).ok_or_else(|| format!("no key \"{k}\""))?;
            self.key(key);
        }
        if let Some(text) = &s.button {
            let n = self.screen().button_node(tr(text))?;
            if !n.enabled {
                return Err(format!("the button \"{text}\" is off"));
            }
            self.click_at(n.rect.center(), Modifiers::NONE);
        }
        if let Some(title) = &s.unfold {
            let n = self.screen().part_node(tr(title))?;
            if n.expanded != Some(true) {
                self.click_at(n.rect.center(), Modifiers::NONE);
            }
            if self.screen().part_node(tr(title))?.expanded != Some(true) {
                return Err(format!("the part \"{title}\" does not open"));
            }
        }
        if let Some(hint) = &s.field {
            let f = self.screen().text_field(tr(hint))?;
            self.click_select_all(&f);
        }
        if let Some(text) = &s.text {
            self.frame(vec![Event::Text(text.clone())]);
            self.settle();
        }
        if let Some([label, value]) = &s.set {
            self.set_field(tr(label), value)?;
        }
        if let Some([label, item]) = &s.choose {
            self.choose(tr(label), tr(item))?;
        }
        if let Some(title) = &s.close {
            let n = self.screen().close_button(tr(title))?;
            self.click_at(n.rect.center(), Modifiers::NONE);
            if self.screen().title(tr(title)).is_some() {
                return Err(format!("the window \"{title}\" does not close"));
            }
        }
        if let Some(e) = &s.expect {
            self.check(e)?;
        }
        if let Some(name) = &s.picture {
            self.picture(name, s)?;
        }
        Ok(())
    }

    fn check(&mut self, e: &Expect) -> Result<(), String> {
        let screen = self.screen();
        let st = self.app.state();
        let mut bad: Vec<String> = e.misses(st, &screen, true).iter().map(|m| m.english()).collect();
        if bad.is_empty() {
            return Ok(());
        }
        if !st.message.is_empty() {
            bad.push(format!("the status line says \"{}\"", st.message));
        }
        Err(bad.join("; "))
    }

    fn picture(&mut self, name: &str, s: &Step) -> Result<(), String> {
        // No pointer: no tooltip and no hover in the picture.
        self.frame(vec![Event::PointerGone]);
        self.settle();
        let area = s.area.as_deref().unwrap_or("canvas");
        let (rect, text) = match area {
            "canvas" => {
                let [a, b] = match s.around {
                    Some(around) => around,
                    None => {
                        let d = self.app.state().doc.design();
                        let product = d.product.as_ref().filter(|v| v.visible).map(|v| v.bbox());
                        let e = match (d.extents(), product) {
                            (Some(e), Some(p)) => e.union(p),
                            (e, p) => e.or(p).ok_or("the design is empty")?,
                        };
                        let e = e.expand(5.0);
                        [[e.min.x, e.min.y], [e.max.x, e.max.y]]
                    }
                };
                let (a, b) = (self.point_at(a)?, self.point_at(b)?);
                let canvas = self.app.state().canvas_rect.ok_or("the canvas does not show")?;
                (Rect::from_two_pos(a, b).intersect(canvas), false)
            }
            "windows" => {
                let windows = self.windows();
                let all = windows.into_iter().reduce(Rect::union).ok_or("no window shows")?;
                (all.expand(8.0), true)
            }
            "panel" => {
                let title = s.panel.as_deref().ok_or("a picture of a panel needs \"panel\"")?;
                let key = format!("{}{}", crate::ribbon::PANEL_KEY, tr(title));
                let r = button_rect(&key, true).ok_or_else(|| format!("no panel \"{title}\""))?;
                (r.expand(6.0), true)
            }
            "widgets" => {
                let mut all: Option<Rect> = None;
                for w in &s.widgets {
                    let r = self.screen().node(tr(w))?.rect;
                    all = Some(all.map_or(r, |a| a.union(r)));
                }
                (all.ok_or("a picture of widgets needs \"widgets\"")?.expand(8.0), true)
            }
            "screen" => (Rect::from_min_size(Pos2::ZERO, self.size), true),
            _ => return Err(format!("no area \"{area}\"")),
        };
        let rect = rect.intersect(Rect::from_min_size(Pos2::ZERO, self.size));
        if rect.width() < 40.0 || rect.height() < 40.0 {
            return Err(format!("the picture \"{name}\" is too small: {rect:?}"));
        }
        let picture = self.paint.then(|| {
            let shot = self.studio.shot(&mut self.app, self.size);
            fit_width(shot.picture.crop(rect))
        });
        self.made.push(Made {
            name: name.to_string(),
            text,
            picture,
        });
        Ok(())
    }

    /// The windows and menus that show (in points).
    fn windows(&self) -> Vec<Rect> {
        crate::steps::windows(&self.studio.ctx)
    }

    /// The widgets of the last frame and the windows that show (not the
    /// lesson window and the Help window, as the lesson sees them).
    fn screen(&self) -> Screen {
        Screen::now(&self.studio.ctx, self.nodes.clone()).without(&self.studio.ctx, &crate::lesson::quiet_windows())
    }

    /// The items of the File menu (their texts, in the language of now):
    /// the names of its groups, and the items of each group (the pointer
    /// stops on each group in turn).
    fn file_menu(&mut self) -> Result<Vec<String>, String> {
        let file = button_rect("File", false).ok_or("no File button")?;
        self.click_at(file.center(), Modifiers::NONE);
        let mut items = Vec::new();
        for g in &crate::ribbon::FILE_GROUPS {
            let name = format!("File > {}", (g.name)());
            let at = button_rect(&name, true).ok_or(format!("no group \"{name}\""))?;
            self.frame(vec![Event::PointerMoved(at.center())]);
            self.frame(Vec::new());
            let menu = self
                .windows()
                .into_iter()
                .reduce(Rect::union)
                .ok_or("the File menu does not open")?;
            // The name of an item is its text; the buttons at the bottom
            // have their icon and two spaces first.
            let found: Vec<String> = self
                .nodes
                .iter()
                .filter(|n| menu.contains_rect(n.rect))
                .map(|n| {
                    n.name
                        .split_once("  ")
                        .map_or(n.name.as_str(), |(_, t)| t)
                        .trim()
                        .to_string()
                })
                .collect();
            for t in found {
                if !items.contains(&t) {
                    items.push(t);
                }
            }
        }
        self.key(Key::Escape);
        Ok(items)
    }
}

/// The widest picture in the help, in pixels: the Help window shows it
/// at this size or smaller.
const MAX_PICTURE_W: u32 = 720;

/// `p`, made smaller to [`MAX_PICTURE_W`] if it is wider.
fn fit_width(p: Picture) -> Picture {
    let w = p.width as u32;
    if w <= MAX_PICTURE_W {
        return p;
    }
    let bytes: Vec<u8> = p.pixels.iter().flatten().copied().collect();
    let Some(img) = image::RgbaImage::from_raw(w, p.height as u32, bytes) else {
        return p;
    };
    let h = (f64::from(p.height as u32) * f64::from(MAX_PICTURE_W) / f64::from(w)).round() as u32;
    let small = image::imageops::resize(&img, MAX_PICTURE_W, h.max(1), image::imageops::FilterType::Triangle);
    Picture {
        width: small.width() as usize,
        height: small.height() as usize,
        pixels: small.pixels().map(|px| px.0).collect(),
    }
}

/// The modifiers of the names in `holding`.
fn holding(names: &[String]) -> Result<Modifiers, String> {
    let mut m = Modifiers::NONE;
    for n in names {
        m |= match n.as_str() {
            "ctrl" => Modifiers::COMMAND,
            "shift" => Modifiers::SHIFT,
            "alt" => Modifiers::ALT,
            _ => return Err(format!("no key \"{n}\" to hold")),
        };
    }
    Ok(m)
}

/// Does the steps of the tutorial `id` in `lang`: the pictures that they
/// made, or the first step that went wrong.
fn run(id: &str, text: &str, lang: &str, paint: bool) -> Result<Vec<Made>, String> {
    let steps = crate::steps::parse(text).map_err(|e| format!("{id}: {e}"))?;
    // The steps as the file writes them, for the messages.
    let written: Vec<String> = toml::from_str::<toml::Table>(text)
        .ok()
        .and_then(|t| t.get("step")?.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|v| v.to_string().replace('\n', " "))
        .collect();
    // A scene has the size of a small screen, a tutorial has room for all
    // panels.
    let mut r = match crate::steps::has(id) {
        true => Runner::new(lang, paint),
        false => Runner::sized(lang, paint, LAPTOP),
    };
    for (i, s) in steps.step.iter().enumerate() {
        let shown = written.get(i).map_or("", String::as_str);
        r.step(s)
            .map_err(|e| format!("{id} in {lang}, step {} ({shown}): {e}", i + 1))?;
    }
    crate::i18n::set_language("en");
    Ok(r.made)
}

/// The step needs an event of the user (a click, a key, a command that
/// runs), so a lesson cannot see it done before the user does it.
fn needs_event(s: &Step) -> bool {
    s.open.is_some()
        || s.command.is_some()
        || s.drag.is_some()
        || s.click.is_some()
        || !s.clicks.is_empty()
        || s.key.is_some()
        || s.button.is_some()
        || s.field.is_some()
}

impl Runner {
    /// The lesson: its stage and step, if it waits for Next, if it goes
    /// on by itself.
    fn lesson(&mut self) -> Result<((usize, usize), bool, bool), String> {
        let l = self.app.state().lesson.as_ref().ok_or("the lesson stopped")?;
        Ok((l.position(), l.waits_for_next(), l.goes_on()))
    }

    /// Clicks Next in the lesson window (and waits for a stage that goes on
    /// by itself) until the lesson is at the stage `k`, or after it.
    fn lesson_to(&mut self, k: usize) -> Result<(), String> {
        let mut idle = 0;
        for _ in 0..400 {
            let ((at, step), waits, goes_on) = self.lesson()?;
            let finished = self.app.state().lesson.as_ref().is_some_and(|l| l.finished);
            if at >= k || finished {
                return Ok(());
            }
            if waits {
                idle = 0;
                let next = self.screen_all().button_node(tr("Next ▶"))?;
                self.click_at(next.rect.center(), Modifiers::NONE);
            } else if goes_on || idle < 10 {
                // A stage that goes on by itself, or a new stage that the
                // lesson looks at in the next frame.
                idle += usize::from(!goes_on);
                self.frame(Vec::new());
            } else {
                let misses = self.app.state().lesson.as_ref().map(|l| l.misses()).unwrap_or_default();
                return Err(format!("the lesson waits at stage {} step {step} {misses:?}", at + 1));
            }
        }
        Err("the lesson does not go on".into())
    }

    /// The message of a lesson that stopped, with the picture of the window
    /// in the folder `EMB_LESSON_SHOTS`.
    fn stopped(&mut self, id: &str, e: String) -> String {
        if let Ok(dir) = std::env::var("EMB_LESSON_SHOTS") {
            let shot = self.studio.shot(&mut self.app, self.size);
            shot.picture.save(&Path::new(&dir).join(format!("{id}.png"))).ok();
        }
        let s = self.screen();
        let message = &self.app.state().message;
        format!(
            "{e}; the message {message:?}; the windows {:?} have {:?}",
            s.windows,
            s.window_names()
        )
    }

    /// A mistake of a user, one of [`SLIPS`]: Esc, all is deleted, another
    /// tab, or another tool.
    fn slip(&mut self, kind: usize) {
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        match kind {
            0 => {
                for _ in 0..2 {
                    self.frame(vec![key(Key::Escape, Modifiers::NONE)]);
                }
            }
            1 => {
                self.frame(vec![key(Key::A, Modifiers::COMMAND)]);
                self.frame(vec![key(Key::Delete, Modifiers::NONE)]);
            }
            2 => self.app.state().open_tab(),
            _ => self.app.state().set_tool(crate::draw::Tool::Ellipse),
        }
        self.frame(Vec::new());
    }

    /// The widgets of the last frame with the lesson window.
    fn screen_all(&self) -> Screen {
        Screen::now(&self.studio.ctx, self.nodes.clone())
    }
}

/// Does the steps of the tutorial `id` in `lang` with its lesson open: the
/// lesson must mark the widget or the point that each step of the user
/// clicks, see the step done after it, and come to its end.
fn run_lesson(id: &str, text: &str, lang: &str, hand: Hand) -> Result<(), String> {
    let steps = crate::steps::parse(text).map_err(|e| format!("{id}: {e}"))?;
    // The place of each step in the lesson: its stage and its index there.
    let mut places = Vec::new();
    let mut stage: Option<usize> = None;
    let mut j = 0;
    for s in &steps.step {
        if s.item.is_some() {
            stage = Some(stage.map_or(0, |k| k + 1));
            j = 0;
        }
        places.push((stage.ok_or(format!("{id}: the first step has no item"))?, j));
        j += 1;
    }
    let mut r = Runner::new(lang, false);
    r.hand = hand;
    // Thread Look of the lesson before is on.
    r.app.state().show_thread_look = hand.views_on;
    r.app.state().start_lesson(id, 0);
    // The user turns it on before its step.
    r.app.state().show_thread_look = hand.views_on;
    if r.app.state().lesson.is_none() {
        return Err(format!("{id}: no lesson: {}", r.app.state().message));
    }
    r.settle();
    for (i, s) in steps.step.iter().enumerate() {
        let err = |e: String| format!("{id} in {lang}, step {} (stage {}): {e}", i + 1, places[i].0 + 1);
        let (k, j) = places[i];
        let user = !s.test_only && s.acts();
        // A step of the test for its pictures would turn the view off.
        let look =
            s.command.as_deref() == Some("View > Show > Thread Look") || s.button.as_deref() == Some("Thread Look");
        if hand.views_on && s.test_only && look {
            continue;
        }
        // The mark of the lesson before the step (the step is marked).
        let mut mark = None;
        let mut marked = false;
        if user {
            r.lesson_to(k).map_err(err)?;
            let (at, _, _) = r.lesson().map_err(err)?;
            // The lesson goes past a view that is on: a click would turn it
            // off.
            if hand.views_on && at > (k, j) {
                continue;
            }
            if needs_event(s) && at > (k, j) {
                return Err(err(format!(
                    "the lesson went past the step before it was done ({at:?})"
                )));
            }
            if at == (k, j) {
                marked = true;
                mark = r.app.state().lesson.as_ref().and_then(|l| l.mark());
            }
        }
        r.step(s).map_err(|e| format!("{id} in {lang}, step {}: {e}", i + 1))?;
        // A command that opens a window of the system: the test does not
        // click it, a user does (the lesson sees it run).
        if user && s.check_only {
            let place = s.command.as_deref().unwrap_or_default();
            let here: Vec<&str> = place.split(" > ").map(tr).collect();
            let cmd = crate::steps::any_command_at(&here).map_err(err)?;
            if let Some(l) = &mut r.app.state().lesson {
                l.ran(cmd);
            }
            r.frame(Vec::new());
        }
        if user {
            // A click of the step is in the mark.
            if marked && !r.clicked.is_empty() && !s.check_only {
                match &mark {
                    Some(m) if r.clicked.iter().any(|p| m.has(*p)) => {}
                    Some(m) => return Err(err(format!("the lesson marks {m:?}, the step clicks {:?}", r.clicked))),
                    None => {
                        return Err(err(format!(
                            "the lesson marks nothing, the step clicks {:?}",
                            r.clicked
                        )));
                    }
                }
            }
            // The lesson sees the step done (a check can take a few frames).
            let mut passed = false;
            for _ in 0..120 {
                let (at, _, _) = r.lesson().map_err(err)?;
                if at > (k, j) {
                    passed = true;
                    break;
                }
                r.frame(Vec::new());
            }
            if !passed {
                let (at, _, _) = r.lesson().map_err(err)?;
                let misses = r.app.state().lesson.as_ref().map(|l| l.misses()).unwrap_or_default();
                return Err(err(format!(
                    "the lesson does not see the step done; it is at {at:?} {misses:?}"
                )));
            }
        }
    }
    r.lesson_to(usize::MAX)
        .map_err(|e| format!("{id} in {lang}, at the end: {e}"))?;
    crate::i18n::set_language("en");
    Ok(())
}

/// A user who knows the way does the steps of the tutorial `id` and does not
/// look at its lesson: the lesson comes along, and is at its end soon after.
fn run_ahead(id: &str, text: &str) -> Result<(), String> {
    let steps = crate::steps::parse(text).map_err(|e| format!("{id}: {e}"))?;
    let mut r = Runner::new("en", false);
    r.app.state().start_lesson(id, 0);
    r.settle();
    for (i, s) in steps.step.iter().enumerate() {
        r.step(s).map_err(|e| format!("{id}, step {}: {e}", i + 1))?;
        // The hand goes to the next place (the view can move to its marks).
        for _ in 0..75 {
            r.frame(Vec::new());
        }
        if s.check_only && !s.test_only {
            let place = s.command.as_deref().unwrap_or_default();
            let here: Vec<&str> = place.split(" > ").map(tr).collect();
            let cmd = crate::steps::any_command_at(&here)?;
            r.app.state().lesson.as_mut().ok_or("no lesson")?.ran(cmd);
        }
    }
    r.lesson_to(usize::MAX).map_err(|e| {
        format!(
            "{id}, at the end: {e} ({})",
            r.app.state().lesson.as_ref().map(|l| l.state()).unwrap_or_default()
        )
    })
}

/// The kinds of mistakes of [`Runner::slip`].
const SLIPS: usize = 4;

/// The size of the window on a phone held upright (the web version).
const PHONE: Vec2 = Vec2::new(412.0, 820.0);

/// The size of the window on a small laptop.
const LAPTOP: Vec2 = Vec2::new(1280.0, 720.0);

/// Machines of users, with a hoop: not the ones of the steps.
#[cfg(test)]
const MACHINES: [(&str, &str); 3] = [
    ("generic", "extra_large_360x200"),
    ("brother_se700", "small_100x100"),
    ("tajima", "round_120"),
];

/// The lesson of the tutorial `id` does all its steps itself ("Do It for
/// Me", ADR 0256) in a window of the size `size`, from the start to the end.
///
/// With `slips`, the user makes a mistake at the start of each step (the
/// number says with which one it begins), and clicks "Put It Right" when the
/// lesson says that something is not right.
/// `machine`: the machine and the hoop of the user. `stops`: the user stops
/// the lesson in each stage and goes on (each second time with the design
/// closed).
#[derive(Clone, Copy)]
struct Way<'a> {
    lang: &'a str,
    size: Vec2,
    touch: bool,
    slips: Option<usize>,
    machine: Option<(&'a str, &'a str)>,
    stops: bool,
    /// Lengths show in inches.
    inches: bool,
    /// The user brings the Stitch List in front of Object Properties (on a
    /// phone, all the panels are in one group), and clicks "Put It Right".
    other_panel: bool,
    /// Keep the pictures of the lesson (its movie).
    movie: bool,
    /// The user clicks a mark while the program still works.
    hasty: bool,
}

impl Default for Way<'_> {
    fn default() -> Self {
        Way {
            lang: "en",
            size: LAPTOP,
            touch: false,
            slips: None,
            machine: None,
            stops: false,
            inches: false,
            other_panel: false,
            movie: false,
            hasty: false,
        }
    }
}

/// The pictures of the lesson of the tutorial `id` that does itself: the
/// marks of each step, and the end (the website of the help shows them).
pub(crate) fn shots(id: &str, text: &str, lang: &str) -> Result<Vec<emb_render::raster::Picture>, String> {
    let way = Way {
        lang,
        movie: true,
        ..Default::default()
    };
    run_itself(id, text, way)
}

fn run_itself(id: &str, text: &str, way: Way) -> Result<Vec<emb_render::raster::Picture>, String> {
    let Way {
        lang,
        size,
        touch,
        slips,
        machine,
        stops,
        inches,
        other_panel,
        movie,
        hasty,
    } = way;
    let mut hurried = std::collections::BTreeSet::new();
    let mut shots = Vec::new();
    let steps = crate::steps::parse(text).map_err(|e| format!("{id}: {e}"))?;
    // The steps of the test that make what the user makes in a longer way
    // (a font that takes a minute), by their place in the lesson.
    let mut helpers = Vec::new();
    let (mut k, mut j) = (0, 0);
    for (i, s) in steps.step.iter().enumerate() {
        if s.item.is_some() {
            k += usize::from(i > 0);
            j = 0;
        }
        if s.test_only && (s.open.is_some() || s.font_file.is_some() || id == "tutorial-own-font") {
            helpers.push(((k, j), s.clone()));
        }
        j += 1;
    }
    let all_helpers = helpers;
    let mut helpers = all_helpers.clone().into_iter().peekable();
    let mut r = Runner::sized(lang, false, size);
    r.app.state().touch_seen = touch;
    if touch {
        // A phone starts in simple mode, and the lesson shows the full ribbon
        // and the other panels.
        let mut s = r.app.state().settings.clone();
        s.simple_mode = true;
        r.app.state().set_settings(s);
        r.settle();
    }
    if inches {
        let mut s = r.app.state().settings.clone();
        s.units = crate::workspace::Units::Inch;
        r.app.state().set_settings(s);
    }
    if let Some((m, h)) = machine {
        let st = r.app.state();
        st.pick_machine(m.into());
        st.pick_hoop(emb_model::HoopSelection::Preset { id: h.into() });
    }
    while let Some((_, s)) = helpers.next_if(|(p, _)| *p == (0, 0)) {
        r.step(&s)?;
    }
    r.app.state().start_lesson(id, 0);
    let mut last = ((0, 0), 0);
    // The furthest step, and when the lesson came to it. The time limit is
    // for a lesson that does not go on: on a busy computer a long lesson
    // with a mistake at each step needs more than the limit in all.
    let mut furthest = ((0, 0), std::time::Instant::now());
    // The steps with a mistake already, and the clicks on Put It Right.
    let mut slipped = std::collections::BTreeSet::new();
    let mut mends = 0;
    let mut stopped = std::collections::BTreeSet::new();
    loop {
        r.frame(Vec::new());
        let st = r.app.state();
        let Some(l) = &mut st.lesson else {
            return Err(format!("{id}: the lesson stopped"));
        };
        let at = l.position();
        let of = |e: &str, l: &crate::lesson::Lesson| {
            format!("{id} in {lang}, stage {} step {}: {e} ({})", at.0 + 1, at.1, l.state())
        };
        if let Some(e) = l.failed() {
            let e = format!("{} (put right {mends} times, slips {slipped:?})", of(&e, l));
            if (slips.is_some() || other_panel) && mends < 3 * slipped.len() {
                let mut l = st.lesson.take().expect("a lesson");
                let done = l.put_right(st);
                st.lesson = Some(l);
                if done {
                    mends += 1;
                    continue;
                }
            }
            return Err(r.stopped(id, e));
        }
        if l.finished {
            if movie {
                shots.push(r.studio.shot(&mut r.app, size).picture.flat());
            }
            crate::i18n::set_language("en");
            return Ok(shots);
        }
        last = if last.0 == at { (at, last.1 + 1) } else { (at, 0) };
        if movie && last.1 == 0 {
            // (A few frames: the mark finds its widget.)
            for _ in 0..4 {
                r.frame(Vec::new());
            }
            shots.push(r.studio.shot(&mut r.app, size).picture.flat());
            continue;
        }
        if other_panel && !l.waits_for_next() && slipped.insert(at) {
            st.focus_stitch_list = true;
            continue;
        }
        if at > furthest.0 {
            furthest = (at, std::time::Instant::now());
        }
        let long = furthest.1.elapsed() > std::time::Duration::from_secs(240);
        if mends > 60 || (last.1 > 1500 || slips.is_some()) && long {
            let e = format!("{} (put right {mends} times)", of("the lesson does not go on", l));
            return Err(r.stopped(id, e));
        }
        if stops && at.1 > 0 && last.1 == 0 && stopped.insert(at.0) {
            l.stop();
            for _ in 0..3 {
                r.frame(Vec::new());
            }
            let st = r.app.state();
            assert!(st.lesson.is_none(), "the lesson stopped");
            // The click on the × closed the menu that was open.
            egui::Popup::close_all(&r.studio.ctx);
            let st = r.app.state();
            if stopped.len() % 2 == 0 {
                st.close_tab();
            }
            let on = st.settings.lessons.get(id).copied().unwrap_or(0);
            assert!(on <= at.0);
            assert!(
                on == 0 || st.lesson_goes_on(id, on),
                "{id}: the design of stage {on} is kept"
            );
            st.start_lesson(id, on);
            assert_eq!(st.lesson.as_ref().map(|l| l.position()), Some((on, 0)));
            helpers = all_helpers
                .iter()
                .filter(|(p, _)| *p >= (on, 0) && (on > 0 || *p > (0, 0)))
                .cloned()
                .collect::<Vec<_>>()
                .into_iter()
                .peekable();
            continue;
        }
        if helpers.peek().is_some_and(|(p, _)| *p < at) {
            let (_, s) = helpers.next().expect("a step");
            r.step(&s)
                .map_err(|e| format!("{id} in {lang}, a step of the test: {e}"))?;
            continue;
        }
        if let Some(k) = slips
            && last.1 == 20
            && !l.waits_for_next()
            && slipped.insert(at)
        {
            r.slip((k + slipped.len()) % SLIPS);
            // The lesson sees what is wrong.
            for _ in 0..130 {
                r.frame(Vec::new());
                if r.app.state().lesson.as_ref().is_none_or(|l| l.failed().is_some()) {
                    break;
                }
            }
            continue;
        }
        if slips.is_some() && last.1 <= 20 && !slipped.contains(&at) {
            continue;
        }
        if hasty
            && last.1 > 5
            && crate::lesson::is_busy(r.app.state())
            && let Some(crate::lesson::Mark::Widget(rect, true)) = r.app.state().lesson.as_ref().and_then(|l| l.mark())
            && hurried.insert(at)
        {
            let mut ev = |pressed| r.press(rect.center(), Modifiers::NONE, pressed);
            let (down, up) = (ev(true), ev(false));
            for events in [vec![Event::PointerMoved(rect.center())], vec![down], vec![up]] {
                r.frame(events);
            }
            continue;
        }
        let l = r.app.state().lesson.as_mut().expect("a lesson");
        if l.waits_for_next() {
            l.next();
        } else if let Some(cmd) = l.system_window() {
            // The user closes the window of the system.
            l.ran(cmd);
        } else {
            l.do_it();
        }
        if crate::lesson::is_busy(r.app.state()) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

/// The bold places with " > " in a Markdown text (a place can go over two
/// lines).
fn bold_places(body: &str) -> Vec<String> {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.split("**")
        .skip(1)
        .step_by(2)
        .filter(|b| b.contains(" > "))
        .map(str::to_string)
        .collect()
}

fn pictures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/help/pictures")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help::{self, Block, Group};

    /// The picture names in the English topic `id`.
    fn topic_pictures(id: &str) -> Vec<String> {
        let topic = help::file_topics("en")
            .into_iter()
            .find(|t| t.id == id)
            .unwrap_or_else(|| panic!("no topic {id}"));
        help::blocks(&topic.body)
            .into_iter()
            .filter_map(|b| match b {
                Block::Picture(_, name) => Some(name),
                _ => None,
            })
            .collect()
    }

    /// Each tutorial of the first path has steps (P19 Part 2, Milestone 1),
    /// each step file has a topic, and each step file has its tests in
    /// `tutorials!`.
    #[test]
    fn each_tutorial_has_its_steps_and_tests() {
        let files = step_files();
        let topics = help::file_topics("en");
        for t in topics.iter().filter(|t| t.card.path.as_deref() == Some("first-steps")) {
            assert!(files.iter().any(|(id, _)| *id == t.id), "{} has no step file", t.id);
        }
        for (id, _) in &files {
            assert!(topics.iter().any(|t| t.id == *id), "no topic for the steps {id}");
        }
        let ids: Vec<&str> = files.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, TESTED, "each step file has its line in `tutorials!`");
    }

    /// The steps of the tutorial `id` in each language, and the pictures
    /// that its topic shows.
    fn runs_in_each_language(id: &str) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let mut errors = Vec::new();
        let shown = topic_pictures(id);
        for lang in LANGUAGES {
            match run(id, &text, lang, false) {
                Ok(made) => {
                    let names: Vec<&String> = made.iter().map(|m| &m.name).collect();
                    let want: Vec<&String> = shown.iter().collect();
                    if names != want {
                        errors.push(format!(
                            "{id} in {lang}: the steps make {names:?}, the topic shows {want:?}"
                        ));
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        crate::i18n::set_language("en");
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    /// The lesson of the tutorial `id` follows its steps (P19 Part 2
    /// Milestone 6, ADR 0177): it marks what each step of the user clicks,
    /// sees each step done, and comes to its end. In English for all
    /// tutorials, and in Japanese for the first one (the names of the marks
    /// are found in the language of the program).
    fn lesson_follows(id: &str) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let langs: &[&str] = if id == "tutorial-first-design" {
            &["en", "ja"]
        } else {
            &["en"]
        };
        let errors: Vec<String> = langs
            .iter()
            .filter_map(|lang| run_lesson(id, &text, lang, Hand::default()).err())
            .collect();
        crate::i18n::set_language("en");
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    fn comes_along(id: &str) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        run_ahead(id, &text).unwrap_or_else(|e| panic!("{e}"));
    }

    fn with_slips(id: &str) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        // One kind of mistake first for each lesson; `EMB_LESSON_SLIPS=all`
        // tries each lesson with all of them.
        let kinds = if std::env::var("EMB_LESSON_SLIPS").is_ok_and(|v| v == "all") {
            (0..SLIPS).collect()
        } else {
            vec![id.len() % SLIPS]
        };
        for k in kinds {
            let way = Way {
                slips: Some(k),
                ..Default::default()
            };
            run_itself(id, &text, way).unwrap_or_else(|e| panic!("{e}"));
        }
    }

    fn does_itself(id: &str, way: Way) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let e = run_itself(id, &text, way);
        crate::i18n::set_language("en");
        e.unwrap_or_else(|e| panic!("{e}"));
    }

    /// On a slow computer Finish of Picture to Design waits for the preview:
    /// the lesson waits too, and does not say that the design is not right
    /// (the CI computers on 2026-12-29; it passed on a quick one).
    #[test]
    fn a_slow_preview_is_not_a_mistake() {
        for size in [LAPTOP, PHONE] {
            // `hasty`: the user clicks Finish while the preview is made.
            for hasty in [false, true] {
                crate::wizard::slow::set(150);
                let way = Way {
                    size,
                    touch: size == PHONE,
                    hasty,
                    ..Default::default()
                };
                does_itself("tutorial-patch", way);
                crate::wizard::slow::set(0);
            }
        }
    }

    /// "Type the text, for example `X`": the lesson also goes on with a text
    /// of the user.
    #[test]
    fn a_step_with_an_example_takes_another_value() {
        for (id, text) in step_files() {
            let topics = crate::help::file_topics("en");
            let Some(topic) = topics.iter().find(|t| t.id == id) else {
                continue;
            };
            let words = topic.body.split_whitespace().collect::<Vec<_>>().join(" ");
            let steps: crate::steps::Steps = toml::from_str(&text).unwrap();
            for s in steps.step.iter().filter(|s| !s.any) {
                if let Some([label, value]) = &s.set {
                    let example = words.contains(&format!("for example `{value}`"));
                    assert!(!example, "{id}: {label} = {value} is an example: any = true");
                }
            }
        }
    }

    /// The lesson of the tutorial `id` with the hand of a new user.
    fn lesson_with(id: &str, hand: Hand) {
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let e = run_lesson(id, &text, "en", hand);
        crate::i18n::set_language("en");
        e.unwrap_or_else(|e| panic!("{e}"));
    }

    /// The tests of each tutorial, one for each of them, so that they run
    /// at the same time (all in one test took more than five minutes).
    /// `cargo test -p emb-app quilt` runs the tests of one tutorial.
    macro_rules! tutorials {
        ($($name:ident = $id:literal,)*) => {
            /// The step files that have tests.
            const TESTED: &[&str] = &[$($id),*];
            mod each_tutorial_runs_in_each_language {
                $(#[test] fn $name() { super::runs_in_each_language($id); })*
            }
            mod each_lesson_follows_its_steps {
                $(#[test] fn $name() { super::lesson_follows($id); })*
            }
            /// "Do It for Me" does each lesson from the start to the end, in
            /// a small window (ADR 0256).
            mod each_lesson_does_itself {
                $(#[test] fn $name() { super::does_itself($id, Default::default()); })*
            }
            /// A user who stops the lesson in each stage and goes on
            /// (the audit of 2026-12-23).
            mod each_lesson_goes_on_after_a_stop {
                use super::super::Way;
                $(#[test] fn $name() { super::does_itself($id, Way { stops: true, ..Default::default() }); })*
            }
            /// The same on a phone held upright, with the finger.
            mod each_lesson_does_itself_on_a_phone {
                use super::super::{PHONE, Way};
                $(#[test] fn $name() { super::does_itself($id, Way { size: PHONE, touch: true, ..Default::default() }); })*
            }
            /// The same with another panel in front at the start of each step.
            mod each_lesson_shows_its_panel_on_a_phone {
                use super::super::{PHONE, Way};
                $(#[test] fn $name() {
                    let way = Way { size: PHONE, touch: true, other_panel: true, ..Default::default() };
                    super::does_itself($id, way);
                })*
            }
            /// A user who is faster than the lesson.
            mod each_lesson_comes_along {
                $(#[test] fn $name() { super::comes_along($id); })*
            }
            /// A user who makes a mistake at each step, and clicks Put It Right.
            mod each_lesson_puts_it_right {
                $(#[test] fn $name() { super::with_slips($id); })*
            }
            /// Clicks near the marks (ADR 0256).
            mod clumsy_clicks {
                use super::super::Hand;
                $(#[test] fn $name() { super::lesson_with($id, Hand { off: 11.0, ..Default::default() }); })*
            }
            /// Slow clicks that move a little (ADR 0256).
            mod clumsy_slow {
                use super::super::Hand;
                $(#[test] fn $name() { super::lesson_with($id, Hand { off: 5.0, slow: 70, ..Default::default() }); })*
            }
            /// A view that an earlier lesson turned on (ADR 0256).
            mod clumsy_views {
                use super::super::Hand;
                $(#[test] fn $name() { super::lesson_with($id, Hand { views_on: true, ..Default::default() }); })*
            }
        };
    }

    tutorials! {
        applique_fabric = "tutorial-applique-fabric",
        applique = "tutorial-applique",
        badge = "tutorial-badge",
        blend = "tutorial-blend",
        borders = "tutorial-borders",
        buttonholes = "tutorial-buttonholes",
        columns = "tutorial-columns",
        cross_stitch = "tutorial-cross-stitch",
        customer_file = "tutorial-customer-file",
        cutwork = "tutorial-cutwork",
        first_design = "tutorial-first-design",
        fonts = "tutorial-fonts",
        hooping = "tutorial-hooping",
        japanese = "tutorial-japanese",
        lace = "tutorial-lace",
        lettering = "tutorial-lettering",
        logo_by_hand = "tutorial-logo-by-hand",
        multi_needle = "tutorial-multi-needle",
        output = "tutorial-output",
        own_font = "tutorial-own-font",
        patch = "tutorial-patch",
        photo = "tutorial-photo",
        puff_cap = "tutorial-puff-cap",
        quilt = "tutorial-quilt",
        quote = "tutorial-quote",
        rhinestones = "tutorial-rhinestones",
        script = "tutorial-script",
        sew_order = "tutorial-sew-order",
        sew_out_problem = "tutorial-sew-out-problem",
        sew_well = "tutorial-sew-well",
        sketch = "tutorial-sketch",
        stitch_control = "tutorial-stitch-control",
        team_names = "tutorial-team-names",
        to_machine = "tutorial-to-machine",
        towel = "tutorial-towel",
        vector_logo = "tutorial-vector-logo",
        wreath = "tutorial-wreath",
    }

    /// The lessons on other machines than the one of the tests: the hoop and
    /// the number of hoopings are other ones (the audit of 2026-12-23: two
    /// lessons did not go on).
    #[test]
    fn the_lessons_work_on_each_machine() {
        for id in ["tutorial-hooping", "tutorial-multi-needle", "tutorial-puff-cap"] {
            for machine in MACHINES {
                does_itself(
                    id,
                    Way {
                        machine: Some(machine),
                        ..Default::default()
                    },
                );
            }
        }
    }

    /// The lessons of P19 on small screens with the finger, in inches, with
    /// other machines, in each language.
    #[test]
    #[ignore = "takes long; run it by hand after a change of these lessons"]
    fn new_lessons_on_other_screens_and_machines() {
        let ids = [
            "tutorial-badge",
            "tutorial-blend",
            "tutorial-stitch-control",
            "tutorial-wreath",
            "tutorial-applique-fabric",
            "tutorial-sew-out-problem",
        ];
        let mut ways = Vec::new();
        for lang in LANGUAGES {
            for (w, h, touch) in [(390.0, 800.0, true), (360.0, 740.0, true), (1366.0, 768.0, false)] {
                ways.push(Way {
                    lang,
                    size: Vec2::new(w, h),
                    touch,
                    inches: h == 768.0,
                    ..Default::default()
                });
            }
        }
        for m in MACHINES {
            ways.push(Way {
                machine: Some(m),
                size: Vec2::new(1366.0, 768.0),
                ..Default::default()
            });
        }
        let all: Vec<_> = ids.iter().flat_map(|id| ways.iter().map(move |w| (*id, *w))).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let bad = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..7 {
                s.spawn(|| {
                    while let Some((id, way)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).unwrap();
                        let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_itself(id, &text, *way)));
                        if !matches!(e, Ok(Ok(_))) {
                            let place = format!("{id} {} {:?} {:?}", way.lang, way.size, way.machine);
                            bad.lock().unwrap().push(format!("{place}: {:?}", e.map(|e| e.err())));
                        }
                    }
                });
            }
        });
        let bad = bad.into_inner().unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// A lesson that chooses a machine as an example gives the machine of
    /// the user back, and the views that were on.
    #[test]
    fn a_lesson_gives_the_settings_back() {
        let mut r = Runner::new("en", false);
        let st = r.app.state();
        st.pick_machine(MACHINES[1].0.into());
        st.show_thread_look = true;
        let mut s = st.settings.clone();
        s.simple_mode = true;
        s.view.thread_look = true;
        st.set_settings(s);
        let before = st.settings.clone();
        st.start_lesson("tutorial-puff-cap", 0);
        assert!(!st.show_thread_look && !st.settings.simple_mode);
        r.frame(Vec::new());
        r.app.state().pick_machine("tajima".into());
        // The settings file of a program that was closed now has them too.
        let mut closed = r.app.state().settings.clone();
        assert_ne!(closed.machine, before.machine);
        r.app.state().lesson.as_mut().unwrap().stop();
        for _ in 0..3 {
            r.frame(Vec::new());
        }
        let st = r.app.state();
        assert!(st.show_thread_look);
        for s in [&st.settings.clone(), {
            st.settings = closed.clone();
            st.after_lesson();
            closed = st.settings.clone();
            &closed
        }] {
            assert_eq!(s.machine, before.machine);
            assert_eq!(s.hoop, before.hoop);
            assert_eq!(s.recent_machines, before.recent_machines);
            assert!(s.simple_mode && s.view.thread_look && s.before_lesson.is_none());
        }
    }

    /// Back to the first step of a lesson leaves the design of the user as
    /// it is (the audit of 2026-12-23: an old copy came in it).
    #[test]
    fn a_lesson_does_not_change_the_design_of_the_user() {
        let mut r = Runner::new("en", false);
        let st = r.app.state();
        let mine = crate::samples::design("club-crest").expect("a design");
        st.start_design(mine);
        let user = st.doc_id;
        st.start_lesson("tutorial-lace", 0);
        r.settle();
        let place = |r: &mut Runner| r.app.state().lesson.as_ref().unwrap().position();
        for _ in 0..200 {
            if place(&mut r) != (0, 0) {
                break;
            }
            r.app.state().lesson.as_mut().unwrap().do_it();
            r.frame(Vec::new());
        }
        assert_ne!(place(&mut r), (0, 0));
        // The user changes their own design in the lesson, then clicks Back.
        let st = r.app.state();
        assert_eq!(st.doc_id, user);
        st.doc.edit("Mine", |d| d.name = "My work".into());
        let state = st.doc.state_id();
        let mut l = st.lesson.take().unwrap();
        l.back_to(st, 0);
        st.lesson = Some(l);
        r.settle();
        let st = r.app.state();
        assert_eq!((st.doc_id, st.doc.state_id()), (user, state));
        // The lesson is in its own design: Back does not go in the user's.
        let mut r = Runner::new("en", false);
        let user = r.app.state().doc_id;
        r.app.state().start_lesson("tutorial-buttonholes", 0);
        r.app.state().open_sample("placket");
        for _ in 0..200 {
            r.frame(Vec::new());
            if r.app.state().lesson.as_ref().unwrap().position().0 > 0 {
                break;
            }
        }
        let st = r.app.state();
        let lesson = st.doc_id;
        assert_ne!(lesson, user);
        // The user opens another design and stops the lesson there: the
        // lesson goes on in its own design.
        st.start_design(emb_model::Design::default());
        st.file_path = Some("mine.embproj".into());
        let other = st.doc_id;
        r.settle();
        r.app.state().lesson.as_mut().unwrap().stop();
        r.settle();
        let st = r.app.state();
        assert_eq!(st.doc_id, other);
        let at = st.settings.lessons["tutorial-buttonholes"];
        st.start_lesson("tutorial-buttonholes", at);
        assert_eq!(st.doc_id, lesson);
        crate::i18n::set_language("en");
    }

    /// The Library is in front of the canvas: the lesson says so and brings
    /// the canvas back, and no mark is on the library.
    /// The lesson goes on by itself while the user moves to Next: the click
    /// does not skip the new stage (Skip is there now).
    #[test]
    fn a_click_for_the_stage_before_does_not_skip() {
        let mut r = Runner::new("en", false);
        r.app.state().start_lesson("tutorial-buttonholes", 0);
        r.app.state().open_sample("placket");
        let at = |r: &mut Runner| r.app.state().lesson.as_ref().unwrap().position().0;
        for _ in 0..200 {
            r.frame(Vec::new());
            if at(&mut r) > 0 {
                break;
            }
        }
        let first = at(&mut r);
        assert!(first > 0);
        r.frame(Vec::new());
        let skip = |r: &Runner| {
            let n = r.nodes.iter().find(|n| n.name == "Skip ▶");
            n.expect("the button Skip").rect.center()
        };
        let p = skip(&r);
        r.click_at(p, Modifiers::NONE);
        assert_eq!(at(&mut r), first, "too soon: the click was for Next");
        for _ in 0..90 {
            r.frame(Vec::new());
        }
        let p = skip(&r);
        r.click_at(p, Modifiers::NONE);
        assert_eq!(at(&mut r), first + 1);
    }

    #[test]
    fn a_hidden_canvas_comes_back() {
        let mut r = Runner::new("en", false);
        r.app.state().start_lesson("tutorial-buttonholes", 0);
        r.app.state().open_sample("placket");
        for _ in 0..200 {
            r.frame(Vec::new());
            if r.app.state().lesson.as_ref().unwrap().position().0 > 0 {
                break;
            }
        }
        r.app.state().focus_library = true;
        for _ in 0..90 {
            r.frame(Vec::new());
        }
        let l = r.app.state().lesson.as_ref().unwrap();
        assert!(l.mark().is_none(), "{:?}", l.mark());
        assert_eq!(l.failed().as_deref(), Some("The canvas is behind another tab."));
        let st = r.app.state();
        let mut l = st.lesson.take().unwrap();
        assert!(l.put_right(st));
        st.lesson = Some(l);
        for _ in 0..90 {
            r.frame(Vec::new());
        }
        let l = r.app.state().lesson.as_ref().unwrap();
        assert!(l.mark().is_some() && l.failed().is_none(), "{:?}", l.failed());
    }

    /// The prices of the tutorial are examples: the user's own price is good.
    #[test]
    fn a_price_of_the_user_is_good() {
        let id = "tutorial-quote";
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let steps = crate::steps::parse(&text).expect("the steps").step;
        let mut r = Runner::new("en", false);
        r.app.state().start_lesson(id, 0);
        r.settle();
        let mut own = 0;
        for s in &steps {
            let mut s = s.clone();
            if let (true, Some([_, v])) = (s.any, &mut s.set) {
                *v = "7".into();
                own += 1;
            }
            let before = r.app.state().lesson.as_ref().unwrap().position();
            r.step(&s).unwrap_or_else(|e| panic!("{e}"));
            for _ in 0..75 {
                r.frame(Vec::new());
            }
            if s.any {
                assert_ne!(r.app.state().lesson.as_ref().unwrap().position(), before, "{:?}", s.set);
            }
            if own == 6 && !s.any {
                break;
            }
        }
        assert_eq!(own, 6);
    }

    /// A command that is not at its place makes a step fail; so a changed
    /// name of a command makes the test of its tutorial fail.
    #[test]
    fn a_step_with_a_wrong_place_fails() {
        let good = "[[step]]\nopen = \"first-steps\"\n[[step]]\ncommand = \"Digitize > Basic Shapes > Ellipse\"\nexpect = { on = \"Digitize > Basic Shapes > Ellipse\" }\n";
        run("good", good, "en", false).unwrap();
        for wrong in [
            "Digitize > Basic Shapes > Oval",
            "Digitize > Fills > Ellipse",
            "Draw > Shapes > Ellipse",
        ] {
            let text = format!("[[step]]\ncommand = \"{wrong}\"\n");
            let e = run("wrong", &text, "en", false).err().expect("the steps fail");
            assert!(e.contains("no command at"), "{wrong}: {e}");
        }
        let e = run("wrong", "[[step]]\nbutton = \"No such button\"\n", "en", false)
            .err()
            .expect("the steps fail");
        assert!(e.contains("no widget"), "{e}");
        let e = run(
            "wrong",
            "[[step]]\nopen = \"first-steps\"\nexpect = { objects = 3 }\n",
            "en",
            false,
        )
        .err()
        .expect("the steps fail");
        assert!(e.contains("0 objects, not 3"), "{e}");
        assert!(run("wrong", "[[step]]\nclik = [0.0, 0.0]\n", "en", false).is_err());
        crate::i18n::set_language("en");
    }

    /// A part of Object Properties that is open before its step stays
    /// open: the step does not click it, and the lesson sees the step done
    /// with no click (the audit of 2026-12-17: a click on its title folded
    /// it, and the next step had no field).
    #[test]
    fn a_part_that_is_open_stays_open() {
        let id = "tutorial-customer-file";
        let (_, text) = step_files().into_iter().find(|(i, _)| i == id).expect("the steps");
        let steps = crate::steps::parse(&text).expect("the steps");
        let at = steps
            .step
            .iter()
            .position(|s| s.unfold.is_some())
            .expect("a step unfold");
        let stage = steps.step[..=at].iter().filter(|s| s.item.is_some()).count() - 1;
        let mut r = Runner::new("en", false);
        for s in &steps.step[..at] {
            r.step(s).expect("the steps before");
        }
        // The user opened the part before.
        let title = steps.step[at].unfold.clone();
        r.step(&Step {
            button: title.clone(),
            ..Default::default()
        })
        .expect("open the part");
        r.app.state().lesson_doc = Some((id.into(), r.app.state().doc_id));
        r.app.state().start_lesson(id, stage);
        r.settle();
        let (place, _, _) = r.lesson().expect("the lesson");
        assert_eq!(place, (stage, 1), "the lesson sees the part open");
        r.step(&steps.step[at]).expect("the step unfold");
        assert!(r.clicked.is_empty(), "a click on {title:?}");
        r.step(&steps.step[at + 1]).expect("the field of the next step");
        crate::i18n::set_language("en");
    }

    /// The quick check: each bold place with " > " in a topic (in each
    /// language) is a tab and a panel, a command or an item of the File
    /// menu of the program. (What's New has the places of its versions.)
    #[test]
    fn the_places_in_the_topics_are_in_the_program() {
        let mut errors = Vec::new();
        for lang in LANGUAGES {
            let mut r = Runner::new(lang, false);
            let mut file = r.file_menu().unwrap_or_else(|e| panic!("{lang}: {e}"));
            // Only the web version has this item (ADR 0390).
            file.push(tr("Data in This Browser…").into());
            assert!(file.iter().any(|f| f == tr("Save")), "{lang}: {file:?}");
            assert!(file.iter().any(|f| f == tr("Export Machine File…")), "{lang}: {file:?}");
            for t in help::file_topics(lang).iter().filter(|t| t.id != "whats-new") {
                for place in bold_places(&t.body) {
                    let parts: Vec<&str> = place.split(" > ").collect();
                    // "Object Properties > Knockout": a part of a window.
                    let ribbon = parts[0] == tr("File") || RibbonTab::ALL.iter().any(|t| t.label() == parts[0]);
                    if !ribbon {
                        continue;
                    }
                    // After the command, a part of its window can come.
                    let found = (2..parts.len()).any(|n| check_place(&parts[..n], &file).is_ok());
                    if let Err(e) = check_place(&parts, &file).or_else(|e| found.then_some(()).ok_or(e)) {
                        errors.push(format!("{lang} {}: {e}", t.id));
                    }
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    /// The places in a text of the program ("Hoop > Machine and Hoop"), as
    /// the language of now writes them. An error has each place that is not
    /// in the ribbon, and the number of places that are.
    fn places_of_text(text: &str, file: &[String]) -> Result<usize, String> {
        // Japanese texts write a place as ［枠］>［ミシンと枠］.
        let text: String = text.replace(['［', '［', '］', '[', ']'], "");
        let mut found = 0;
        for (i, _) in text.match_indices('>') {
            let before = text[..i].trim_end();
            let after = text[i + 1..].trim_start();
            // The panel in the middle of a longer place is not a tab, also
            // when its name ends with the name of one (模様と色 and 色).
            let last = before.rsplit('>').next().unwrap_or_default().trim();
            let panel = |t: &RibbonTab| {
                PANEL_CONTEXT.with(|ctx| crate::ribbon::help_panels(*t, ctx).iter().any(|p| p.title == last))
            };
            if before.contains('>') && RibbonTab::ALL.iter().any(panel) {
                continue;
            }
            let (tab, names) = if before.ends_with(tr("File")) {
                (
                    tr("File"),
                    file.iter()
                        .map(|f| f.trim_end_matches('…').to_string())
                        .collect::<Vec<_>>(),
                )
            } else if let Some(t) = RibbonTab::ALL.iter().find(|t| before.ends_with(t.label())) {
                let panels = PANEL_CONTEXT.with(|ctx| crate::ribbon::help_panels(*t, ctx));
                let names = panels.iter().flat_map(|p| {
                    std::iter::once(p.title.to_string()).chain(p.commands.iter().map(|c| c.label.to_string()))
                });
                (t.label(), names.collect())
            } else {
                continue;
            };
            let after = after.to_lowercase();
            if !names.iter().any(|n| after.starts_with(&n.to_lowercase())) {
                return Err(format!("no \"{tab} > {}\"", after.chars().take(30).collect::<String>()));
            }
            found += 1;
        }
        Ok(found)
    }

    /// Each place of the ribbon that a text of the program names ("Select a
    /// hoop first (Hoop > Machine and Hoop)") is there, in each language.
    #[test]
    fn the_places_in_the_texts_are_in_the_program() {
        let texts: Vec<String> = include_str!("../../../data/lang/template.toml")
            .lines()
            .filter_map(|l| {
                l.strip_prefix('"')?
                    .split_once("\" = \"")
                    .map(|(k, _)| k.replace("\\\"", "\""))
            })
            .filter(|k| k.contains('>'))
            .collect();
        assert!(texts.len() > 40, "{}", texts.len());
        let mut errors = Vec::new();
        let mut places = vec![0; texts.len()];
        for lang in LANGUAGES {
            let mut r = Runner::new(lang, false);
            let file = r.file_menu().unwrap_or_else(|e| panic!("{lang}: {e}"));
            for (i, text) in texts.iter().enumerate() {
                match places_of_text(tr(text), &file) {
                    Ok(n) if lang == "en" => places[i] = n,
                    Ok(n) if n < places[i] => errors.push(format!("{lang} \"{text}\": a place is missing")),
                    Ok(_) => {}
                    Err(e) => errors.push(format!("{lang} \"{text}\": {e}")),
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }

    /// "On the **Hoop** tab" in a tutorial names a tab of the ribbon (or the
    /// Library tab).
    #[test]
    fn the_tabs_in_the_tutorials_are_in_the_ribbon() {
        crate::i18n::set_language("en");
        for t in help::file_topics("en").iter().filter(|t| t.group == Group::Tutorials) {
            let body = t.body.split_whitespace().collect::<Vec<_>>().join(" ");
            for (i, _) in body.match_indices("** tab") {
                let name = body[..i].rsplit("**").next().unwrap_or_default();
                let known = name == "Library" || RibbonTab::ALL.iter().any(|r| r.label() == name);
                assert!(known, "{}: no tab \"{name}\"", t.id);
            }
        }
    }

    /// The panels of each tab on a Mac (egui shows ⌘ and ⌥ there, from
    /// the fonts): the check of the places reads them with no panic.
    #[test]
    fn the_panels_of_the_tabs_read_on_a_mac() {
        PANEL_CONTEXT.with(|ctx| {
            ctx.set_os(egui::os::OperatingSystem::Mac);
            for t in RibbonTab::ALL {
                crate::ribbon::help_panels(t, ctx);
            }
        });
        assert!(check_place(&[RibbonTab::ALL[0].label(), "no such panel"], &[]).is_err());
    }

    #[test]
    fn bold_places_are_found_over_two_lines() {
        let body = "Click **Digitize > Basic Shapes\n   > Ellipse**, then **Esc** and **Hoop >\nFabric**.";
        assert_eq!(
            bold_places(body),
            ["Digitize > Basic Shapes > Ellipse", "Hoop > Fabric"]
        );
    }

    /// Each scene makes the pictures of its topic that are not of a
    /// tutorial.
    #[test]
    fn each_scene_makes_its_pictures() {
        let of_tutorials: std::collections::BTreeSet<String> = step_files()
            .iter()
            .flat_map(|(_, t)| crate::steps::parse(t).unwrap().step)
            .filter_map(|s| s.picture)
            .collect();
        let scenes = scene_files();
        assert!(!scenes.is_empty());
        for (id, text) in &scenes {
            let own: Vec<String> = (topic_pictures(id).into_iter())
                .filter(|p| !p.starts_with(crate::samples::LINK) && !of_tutorials.contains(p))
                .collect();
            for lang in LANGUAGES {
                let made = run(id, text, lang, false).unwrap_or_else(|e| panic!("{e}"));
                let made: Vec<String> = made.into_iter().map(|m| m.name).collect();
                assert_eq!(made, own, "{id} in {lang}");
            }
        }
    }

    /// A click on the marked button counts when the click itself moves the
    /// button (the audit of P19: in Japanese on a laptop, the number of the
    /// page before **Next page** gets wider, and the lesson did not go on).
    /// The pictures of the movie are part of the case.
    #[test]
    fn a_button_that_moves_at_its_click_counts() {
        let text = step_files()
            .into_iter()
            .find(|(id, _)| id == "tutorial-quote")
            .unwrap()
            .1;
        let shots = shots("tutorial-quote", &text, "ja").unwrap();
        assert!(shots.len() > 10);
    }

    /// Writes the pictures of the tutorials to `docs/help/pictures` (the
    /// canvas from the English run, the windows in each language).
    #[test]
    #[ignore = "writes the pictures of the tutorials; run it by hand in a release build"]
    fn write_tutorial_pictures() {
        let dir = pictures_dir();
        let mut written = 0;
        let only = std::env::var("EMB_TUTORIAL").unwrap_or_default();
        for (id, text) in (step_files().into_iter())
            .chain(scene_files())
            .filter(|(id, _)| only.is_empty() || *id == only)
        {
            for lang in LANGUAGES {
                let made = run(&id, &text, lang, true).unwrap_or_else(|e| panic!("{e}"));
                for m in made {
                    let path = match (m.text, lang) {
                        (false, "en") => dir.join(format!("{}.png", m.name)),
                        (false, _) => continue,
                        (true, _) => dir.join(lang).join(format!("{}.png", m.name)),
                    };
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    m.picture.expect("painted").save(&path).unwrap();
                    println!("{}", path.display());
                    written += 1;
                }
            }
        }
        crate::i18n::set_language("en");
        assert!(written > 0);
    }
}
