//! The start page (P10 Milestone 4): a dock tab next to the design, at the
//! start of the program (a setting) and from Help > Start page.
//!
//! - Start: New design, New from template, Open, Picture to design, the
//!   design library.
//! - Learn: the first path of the tutorials and the list of all tutorials,
//!   the help, the keyboard shortcuts, and a box for a question (the help
//!   search answers it).
//! - The recent designs of the user, with a picture of each. A thread makes
//!   the pictures, so the page shows at once. A new user starts with a
//!   clean slate: the program has no sample designs (ADR 0080).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText, Vec2};

use crate::app::AppState;
use crate::file::Pending;
use crate::i18n::tr;
use crate::ribbon::Cmd;

/// The size of a design picture on the start page, points.
const THUMB: f32 = 96.0;

/// The size of a card of an action, points.
const ACTION: Vec2 = Vec2::new(184.0, 104.0);

/// The start page checks again after this time which recent files are on
/// the disk, in seconds.
const RECHECK_S: f64 = 2.0;

/// The state of the start page.
#[derive(Default)]
pub struct StartState {
    /// The pictures of the designs (`None`: the design cannot be read).
    thumbs: HashMap<PathBuf, Option<egui::TextureHandle>>,
    /// Designs whose pictures are asked for.
    asked: HashSet<PathBuf>,
    /// The pictures that the thread makes.
    incoming: Option<Receiver<(PathBuf, Option<egui::ColorImage>)>>,
    /// The question box.
    pub question: String,
    /// The recent files that are on the disk: the list that was checked,
    /// the time of the check, and the files found. Not checked on each
    /// frame: a file on a network drive can be slow to find.
    recent: Option<(Vec<PathBuf>, f64, Vec<PathBuf>)>,
    /// A check that runs on a thread: its list and the files found.
    check: Option<(Vec<PathBuf>, std::sync::mpsc::Receiver<Vec<PathBuf>>)>,
}

/// The start page waits this long for a check of the recent files: a disk
/// of the computer answers in this time, a network drive that is off takes
/// seconds.
const CHECK_WAIT: crate::clock::Duration = crate::clock::Duration::from_millis(50);

impl StartState {
    /// The files of `list` that are on the disk, checked again when the
    /// list changes or after `RECHECK_S` seconds.
    fn recent_files(&mut self, list: &[PathBuf], now: f64) -> Vec<PathBuf> {
        if let Some((l, at, found)) = &self.recent
            && l == list
            && (0.0..RECHECK_S).contains(&(now - at))
        {
            return found.clone();
        }
        let new = self.check.as_ref().is_none_or(|(l, _)| l != list);
        if new {
            let (tx, rx) = std::sync::mpsc::channel();
            let files = list.to_vec();
            crate::background::spawn(move || {
                let found: Vec<PathBuf> = files.into_iter().filter(|p| emb_geom::fs::is_file(p)).collect();
                let _ = tx.send(found);
            });
            self.check = Some((list.to_vec(), rx));
        }
        // Only the first frame of a check waits.
        let wait = if new { CHECK_WAIT } else { Default::default() };
        let found = self
            .check
            .as_ref()
            .and_then(|(_, rx)| crate::background::receive(rx, wait).ok());
        match found {
            Some(found) => {
                self.check = None;
                self.recent = Some((list.to_vec(), now, found.clone()));
                found
            }
            // The files of the last check show until the new one ends.
            None => match &self.recent {
                Some((_, _, old)) => old.iter().filter(|p| list.contains(p)).cloned().collect(),
                None => Vec::new(),
            },
        }
    }
}

/// The picture of a design file, for the start page.
pub fn thumbnail(path: &Path) -> Option<egui::ColorImage> {
    let s = emb_library::index::read_stitches(path).ok()?;
    let png = emb_library::index::thumbnail(&s);
    let img = image::load_from_memory(&png).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

impl AppState {
    /// Shows the start page in front.
    pub fn show_start_page(&mut self) {
        self.show_start = true;
        self.focus_start = true;
    }

    /// The picture of `path` is made again (a save changed the file). The old
    /// one shows until then.
    pub fn forget_thumbnail(&mut self, path: &Path) {
        self.start.asked.remove(path);
    }

    /// Asks for the pictures of `paths` that are not asked for yet (a thread makes them).
    fn ask_thumbnails(&mut self, paths: &[PathBuf]) {
        let new: Vec<PathBuf> = paths
            .iter()
            .filter(|p| !self.start.asked.contains(*p))
            .cloned()
            .collect();
        if new.is_empty() || self.start.incoming.is_some() {
            return;
        }
        self.start.asked.extend(new.iter().cloned());
        let (tx, rx) = channel();
        crate::background::spawn(move || {
            for p in new {
                let img = thumbnail(&p);
                if tx.send((p, img)).is_err() {
                    return;
                }
            }
        });
        self.start.incoming = Some(rx);
    }

    /// Takes the pictures that are ready. Returns `true` while more come.
    fn take_thumbnails(&mut self, ctx: &egui::Context) -> bool {
        let Some(rx) = &self.start.incoming else { return false };
        loop {
            match rx.try_recv() {
                Ok((p, img)) => {
                    let tex = img.map(|i| ctx.load_texture(format!("start {}", p.display()), i, Default::default()));
                    self.start.thumbs.insert(p, tex);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.start.incoming = None;
                    return false;
                }
            }
        }
    }
}

/// A card of a design: its picture and its name. Returns `true` on a click.
fn card(ui: &mut egui::Ui, st: &AppState, p: &Path) -> bool {
    let name = p
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let resp = ui
        .vertical(|ui| {
            ui.set_width(THUMB + 8.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(THUMB), egui::Sense::click());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            if resp.hovered() {
                painter.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.5, ui.visuals().selection.stroke.color),
                    egui::StrokeKind::Inside,
                );
            }
            match st.start.thumbs.get(p) {
                Some(Some(tex)) => {
                    let size = tex.size_vec2();
                    let k = (THUMB - 8.0) / size.x.max(size.y).max(1.0);
                    let r = egui::Rect::from_center_size(rect.center(), size * k);
                    painter.image(
                        tex.id(),
                        r,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                Some(None) => {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "?",
                        egui::FontId::proportional(20.0),
                        ui.visuals().weak_text_color(),
                    );
                }
                None => {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "…",
                        egui::FontId::proportional(20.0),
                        ui.visuals().weak_text_color(),
                    );
                }
            }
            ui.add(egui::Label::new(RichText::new(&name).small()).truncate());
            resp
        })
        .inner;
    resp.on_hover_text(format!("{name}\n{folder}")).clicked()
}

/// Design cards in rows that fit the width. Returns the design that was clicked.
fn cards(ui: &mut egui::Ui, st: &AppState, paths: &[PathBuf]) -> Option<PathBuf> {
    let mut open = None;
    let per_row = ((ui.available_width() / (THUMB + 16.0)).floor() as usize).max(1);
    for row in paths.chunks(per_row) {
        ui.horizontal(|ui| {
            for p in row {
                if card(ui, st, p) {
                    open = Some(p.clone());
                }
            }
        });
    }
    open
}

/// A large card with an icon, a name and a line about it. Returns `true` on
/// a click.
fn action(ui: &mut egui::Ui, icon: &str, name: &str, about: &str, tip: &str, main: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(ACTION, egui::Sense::click());
    let resp = crate::a11y::named(resp, name).on_hover_text(tip);
    let v = ui.visuals();
    let hot = resp.hovered() || resp.has_focus();
    let (fill, text, quiet) = if main {
        let fill = crate::kit::accent(v);
        (fill, crate::kit::text_on(fill), crate::kit::text_on(fill))
    } else {
        (
            v.widgets.inactive.weak_bg_fill,
            v.strong_text_color(),
            v.weak_text_color(),
        )
    };
    let edge = if hot {
        v.text_color()
    } else {
        v.widgets.noninteractive.bg_stroke.color
    };
    let p = ui.painter().with_clip_rect(rect);
    p.rect(rect, 8.0, fill, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let left = rect.left() + 14.0;
    p.text(
        egui::pos2(left, rect.top() + 24.0),
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(28.0),
        text,
    );
    let width = rect.width() - 28.0;
    let line = |s: &str, size: f32, color| {
        let mut job = egui::text::LayoutJob::simple(s.to_owned(), egui::FontId::proportional(size), color, width);
        job.wrap.max_rows = 2;
        ui.ctx().fonts_mut(|f| f.layout_job(job))
    };
    let title = line(name, 16.0, text);
    let under = rect.top() + 44.0 + title.size().y;
    p.galley(egui::pos2(left, rect.top() + 42.0), title, text);
    p.galley(egui::pos2(left, under), line(about, 12.0, quiet), quiet);
    resp.clicked()
}

/// What the user wants to do with the program (P19 Part 1 Milestone 6, ADR
/// 0383): the start page asks one time, and then shows the first topics and
/// lessons for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// A home machine.
    Home,
    /// A shop with orders.
    Shop,
    /// The user knows another embroidery program.
    Knows,
    /// The user did not want to say.
    Any,
}

impl Way {
    fn label(self) -> &'static str {
        match self {
            Way::Home => tr("I sew at home"),
            Way::Shop => tr("I have a shop"),
            Way::Knows => tr("I know another embroidery program"),
            Way::Any => tr("Not Now"),
        }
    }

    /// The topics and the tutorials of the way, in order.
    fn topics(self) -> &'static [&'static str] {
        match self {
            Way::Home => &[
                "embroidery-basics",
                "tutorial-to-machine",
                "tutorial-lettering",
                "tutorial-patch",
                "tutorial-sew-well",
            ],
            Way::Shop => &[
                "tutorial-customer-file",
                "tutorial-multi-needle",
                "tutorial-team-names",
                "tutorial-quote",
                "tutorial-output",
            ],
            Way::Knows => &[
                "other-programs",
                "tutorial-logo-by-hand",
                "tutorial-columns",
                "tutorial-customer-file",
                crate::help::KEYBOARD_ID,
            ],
            Way::Any => &["getting-started", "tutorial-to-machine", crate::help::KEYBOARD_ID],
        }
    }
}

/// The Learn part of the start page: the question, or the topics of the way
/// of the user.
fn learn_ui(ui: &mut egui::Ui, st: &mut AppState) {
    let mut choose: Option<Option<Way>> = None;
    match st.settings.start_way {
        None => {
            ui.label(tr(
                "What do you want to do? The page then shows the first topics for you.",
            ));
            for way in [Way::Home, Way::Shop, Way::Knows, Way::Any] {
                let b = if way == Way::Any {
                    egui::Button::new(way.label()).frame(false)
                } else {
                    egui::Button::new(way.label()).wrap()
                };
                if ui.add(b).clicked() {
                    choose = Some(Some(way));
                }
            }
        }
        Some(way) => {
            st.help.ensure(ui.ctx());
            for id in way.topics() {
                let title = st.help.title(id).unwrap_or_default();
                if ui.link(title).clicked() {
                    st.open_help(id, None);
                }
            }
            if ui.link(tr("All tutorials")).clicked() {
                st.open_help(crate::help::TUTORIALS_ID, None);
            }
            if ui
                .add(egui::Button::new(tr("Show Other Topics")).small())
                .on_hover_text(tr(
                    "Choose again: at home, in a shop, or with the knowledge of another program.",
                ))
                .clicked()
            {
                choose = Some(None);
            }
        }
    }
    if let Some(way) = choose {
        let mut s = st.settings.clone();
        s.start_way = way;
        st.set_settings(s);
    }
}

/// The start page.
pub fn page(ui: &mut egui::Ui, st: &mut AppState) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let recent = st.start.recent_files(&st.settings.recent, now);
    st.ask_thumbnails(&recent);
    if st.take_thumbnails(&ctx) {
        ctx.request_repaint_after(crate::clock::Duration::from_millis(100));
    }
    let mut run: Option<Cmd> = None;
    let mut open: Option<PathBuf> = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr("ShokujoDX")).size(24.0).strong());
                ui.weak(crate::i18n::fill("Version {}", &[&(crate::about::VERSION)]));
                if st.updates.whats_new
                    && ui
                        .link(tr("See what is new in this version"))
                        .on_hover_text(tr("The changes since the version that you had before."))
                        .clicked()
                {
                    st.open_help("whats-new", None);
                }
                ui.add_space(12.0);
                use egui_phosphor::regular as ph;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(12.0);
                    let cards = [
                        (Cmd::New, ph::FILE_PLUS, tr("New Design"), tr("An empty hoop to draw in")),
                        (Cmd::Open, ph::FOLDER_OPEN, tr("Open a Design"), tr("A project or a machine file")),
                        (Cmd::PictureWizard, ph::IMAGE, tr("From a Picture"), tr("A logo or a photo becomes stitches")),
                        (
                            Cmd::Tool(crate::draw::Tool::Lettering),
                            ph::TEXT_AA,
                            tr("Add a Name"),
                            tr("Type a name and choose the letters"),
                        ),
                    ];
                    for (cmd, icon, name, about) in cards {
                        if action(ui, icon, name, about, cmd.meta().2, false) {
                            run = Some(cmd);
                        }
                    }
                    // The first tutorial as a lesson in the program (ADR 0177).
                    let tip = tr("Do the first tutorial in the program: the lesson shows one step at a time, marks what to click and checks the design.");
                    if action(ui, ph::GRADUATION_CAP, tr("Start the Lesson"), tr("Your first design, step by step"), tip, true) {
                        st.start_lesson("tutorial-first-design", 0);
                    }
                });
                ui.add_space(20.0);
                ui.label(RichText::new(tr("Recent designs")).size(16.0).strong());
                ui.add_space(4.0);
                if recent.is_empty() {
                    ui.weak(tr("The designs that you open and save show here."));
                } else if let Some(p) = cards(ui, st, &recent) {
                    open = Some(p);
                }
                ui.add_space(20.0);
                // One column on a narrow screen (a phone): two columns
                // there put the words over each other.
                let n = if ui.available_width() < 560.0 { 1 } else { 2 };
                ui.columns(n, |cols| {
                    let ui = &mut cols[0];
                    ui.label(RichText::new(tr("More ways to start")).size(16.0).strong());
                    for cmd in [Cmd::NewFromTemplate, Cmd::Library, Cmd::Kiosk] {
                        let (_, label, tip) = cmd.meta();
                        let label = match cmd {
                            Cmd::Library => tr("Design Library"),
                            Cmd::Kiosk => tr("Lettering kiosk (for shops)"),
                            _ => label,
                        };
                        if ui.link(label).on_hover_text(tip).clicked() {
                            run = Some(cmd);
                        }
                    }
                    ui.add_space(12.0);
                    let mut s = st.settings.clone();
                    if ui
                        .checkbox(&mut s.simple_mode, tr("Simple mode: fewer tools, larger buttons"))
                        .on_hover_text(tr("The tools to draw a design, letter it and send it to the machine. Help > Simple Mode changes it again."))
                        .changed()
                    {
                        run = Some(Cmd::Toggle(crate::ribbon::Flag::SimpleMode));
                    }
                    let last = cols.len() - 1;
                    if last == 0 {
                        cols[0].add_space(16.0);
                    }
                    let ui = &mut cols[last];
                    ui.label(RichText::new(tr("Learn")).size(16.0).strong());
                    learn_ui(ui, st);
                    ui.add_space(8.0);
                    ui.label(tr("Ask a question:"));
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut st.start.question)
                                .hint_text(tr("for example: how do I change the hoop"))
                                .desired_width(220.0),
                        );
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.button(tr("Ask")).clicked() || enter) && !st.start.question.trim().is_empty() {
                            let q = st.start.question.clone();
                            st.ask_help(&q);
                        }
                    });
                });
                ui.add_space(16.0);
                let mut s = st.settings.clone();
                if ui
                    .checkbox(&mut s.start_page, tr("Show at start"))
                    .on_hover_text(tr("Show this page when the program starts. Help > Start Page shows it at any time."))
                    .changed()
                {
                    st.set_settings(s);
                }
            });
        });
    });
    if let Some(cmd) = run {
        // Add a Name: in a new design, if the open one has objects.
        if cmd == Cmd::Tool(crate::draw::Tool::Lettering) && !st.doc.design().objects().is_empty() {
            st.run(Cmd::New, &ctx);
        }
        st.run(cmd, &ctx);
        // A new or opened design shows; the mode switch stays on this page.
        if !matches!(cmd, Cmd::Toggle(_)) {
            st.focus_canvas = true;
        }
    }
    if let Some(p) = open {
        st.request(Pending::Open(Some(p)));
        st.focus_canvas = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files after the check of `list` ended. A check can take longer
    /// than `CHECK_WAIT` on a busy computer; then the page has the files in
    /// a later frame.
    fn files_after_check(s: &mut StartState, list: &[PathBuf], now: f64) -> Vec<PathBuf> {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            let found = s.recent_files(list, now);
            if s.check.is_none() {
                return found;
            }
            assert!(std::time::Instant::now() < end, "the check does not end");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn the_recent_files_are_checked_again_after_a_time() {
        let dir = std::env::temp_dir().join(format!("emb-start-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.embproj");
        std::fs::write(&a, "x").unwrap();
        let list = vec![a.clone(), dir.join("gone.embproj")];
        let mut s = StartState::default();
        assert_eq!(files_after_check(&mut s, &list, 10.0), vec![a.clone()]);
        std::fs::remove_file(&a).unwrap();
        assert_eq!(
            s.recent_files(&list, 11.0),
            vec![a.clone()],
            "not checked again so soon"
        );
        assert!(files_after_check(&mut s, &list, 10.0 + RECHECK_S).is_empty());
        std::fs::write(&a, "x").unwrap();
        assert_eq!(
            files_after_check(&mut s, &list[..1], 12.5),
            vec![a],
            "a new list is checked"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_pictures_of_designs() {
        let dir = std::env::temp_dir().join(format!("emb-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = emb_cli::corpus::build("two-color-patch").unwrap();
        let p = dir.join("patch.embproj");
        emb_model::project::save(&d, &p).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let img = thumbnail(&p).expect("a picture");
        assert!(img.size[0] > 10 && img.size[1] > 10);
        assert!(thumbnail(&dir.join("notes.txt")).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The page in the width of a phone (one column) and of a window. (The
    /// browser version stopped here one time: the second column was not
    /// there.)
    #[test]
    fn the_page_draws_in_each_width() {
        let mut h = crate::test_util::Harness::empty();
        for width in [320.0, 390.0, 600.0, 1400.0] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 2400.0))),
                ..Default::default()
            };
            let mut nodes = Vec::new();
            for _ in 0..3 {
                let mut out = ctx.run_ui(input.clone(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| page(ui, &mut h.st));
                });
                out.textures_delta.clear();
                nodes = crate::test_util::reader_nodes(&out);
            }
            assert!(nodes.iter().any(|(n, _)| n == tr("Learn")), "{width}");
        }
    }

    #[test]
    fn the_page_draws_and_makes_the_pictures() {
        let mut h = crate::test_util::Harness::empty();
        // A folder of its own: the test of the recent files runs at the same
        // time, and the end of this test removes the folder.
        let dir = std::env::temp_dir().join(format!("emb-start-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("recent.embproj");
        let d = emb_cli::corpus::build("satin-column").unwrap();
        emb_model::project::save(&d, &p).unwrap();
        h.st.save_settings = false;
        h.st.settings.recent = vec![p.clone()];
        let ctx = egui::Context::default();
        // A time limit, not a number of frames, for slow computers.
        let end = crate::clock::Instant::now() + crate::clock::Duration::from_secs(60);
        while crate::clock::Instant::now() < end {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| page(ui, &mut h.st));
            });
            out.textures_delta.clear();
            if h.st.start.thumbs.contains_key(&p) {
                break;
            }
            std::thread::sleep(crate::clock::Duration::from_millis(10));
        }
        assert!(
            matches!(h.st.start.thumbs.get(&p), Some(Some(_))),
            "the picture of the recent design"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
