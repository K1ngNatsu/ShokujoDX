//! Lettering from Shapes (P23 Milestone 3, ADR 0182): the selected fills
//! and vector shapes (the text of a logo that has no font) become lettering
//! objects whose letters are the shapes (`emb_letter::shape_letters`).
//! Selected satin columns of a thread (the columns that Convert to Satin
//! or Picture to Design made of letters) are one area together, and the
//! selected runs in that area (their travel) go with them (ADR 0195).
//! Make Letters Again makes the kept letters of lettering from shapes again
//! with the engine of this version (ADR 0215). The steps are in
//! `emb_letter::shape_objects` (ADR 0216), which `emb-cli mcp` uses too.
//!
//! The letters are made on threads in the background. A window shows the
//! progress and a Stop button. The shapes of each thread (or of each color
//! of vectors) become lettering objects of that thread, in the place of the
//! first of them in the sew order. It is one undo step.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use emb_geom::Point;
use emb_letter::shape_objects::{self, Made, Part};
use emb_model::{DesignObject, ShapeLetters};

use crate::app::AppState;
use crate::background::{Go, Task};
use crate::i18n::{fill, tr};

/// What a job makes.
enum What {
    /// Lettering from the shapes of each part.
    Shapes(Vec<Part>),
    /// The letters of each lettering from shapes again, from its kept
    /// shapes (Make Letters Again, ADR 0215), of Japanese text or not if
    /// `japanese` says (the check box Japanese text, ADR 0218). Each gives
    /// one group.
    Again {
        objects: Vec<Arc<DesignObject>>,
        japanese: Option<bool>,
    },
}

impl What {
    /// The name of the command (translated), for the window, the messages
    /// and the undo step.
    fn command(&self) -> &'static str {
        match self {
            What::Shapes(_) => tr("Lettering from Shapes"),
            What::Again { japanese: None, .. } => tr("Make Letters Again"),
            What::Again { japanese: Some(_), .. } => tr("Japanese Text"),
        }
    }
}

/// A conversion that runs.
pub struct ShapesJob {
    /// The design (tab) of the shapes: the result goes only there.
    doc_id: u64,
    what: What,
    /// The letters that the engine found (0 while it looks for them), and
    /// the letters that are made.
    total: Arc<AtomicUsize>,
    done: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    result: Receiver<Made>,
}

/// Lettering from Shapes in the background: the shapes of each part.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ShapesTask {
    shapes: Vec<Vec<Vec<Vec<Point>>>>,
}

impl Task for ShapesTask {
    const NAME: &'static str = "letters-from-shapes";
    type Out = Made;

    fn run(self, go: &Go) -> Made {
        shape_objects::make(&self.shapes, false, &go.total, &go.done, &go.stop)
    }

    fn stopped() -> Option<Made> {
        Some(None)
    }
}

/// Make Letters Again in the background.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct AgainTask {
    groups: Vec<emb_letter::shape_letters::FoundGroup>,
}

impl Task for AgainTask {
    const NAME: &'static str = "letters-again";
    type Out = Made;

    fn run(self, go: &Go) -> Made {
        go.total.store(
            emb_letter::shape_letters::letters_to_make(&self.groups).max(1),
            Ordering::Relaxed,
        );
        let made = emb_letter::shape_letters::make_letters(&self.groups, &go.stop, &go.done)?;
        Some(made.into_iter().map(|m| vec![(Point::ZERO, m)]).collect())
    }

    fn stopped() -> Option<Made> {
        Some(None)
    }
}

impl AppState {
    /// Starts Lettering from Shapes on the selected fills and vectors.
    pub fn start_lettering_from_shapes(&mut self) {
        if self.shapes_job_busy() {
            return;
        }
        let selected = self.selection.ids();
        let mut parts = shape_objects::parts(self.doc.design(), |id| selected.contains(&id));
        if parts.is_empty() {
            self.message = tr("Select the fills, satin columns or vector shapes of the letters first.").into();
            return;
        }
        let shapes: Vec<Vec<Vec<Vec<Point>>>> = parts.iter_mut().map(|p| std::mem::take(&mut p.shapes)).collect();
        self.start_shapes_job(What::Shapes(parts), ShapesTask { shapes });
    }

    /// Starts Make Letters Again on the selected lettering from shapes (ADR
    /// 0215): the engine makes the columns, the joins and the route of the
    /// kept letters again.
    pub fn start_make_letters_again(&mut self) {
        if self.shapes_job_busy() {
            return;
        }
        let selected = self.selection.ids();
        let objects: Vec<Arc<DesignObject>> = self
            .doc
            .design()
            .objects()
            .iter()
            .filter(|o| selected.contains(&o.id) && shape_objects::kept_shapes(&o.kind).is_some())
            .cloned()
            .collect();
        if objects.is_empty() {
            self.message = tr("Select lettering from shapes first.").into();
            return;
        }
        self.start_letters_again(objects, None);
    }

    /// Makes the letters of the lettering from shapes `id` again as letters
    /// of Japanese text, or not (the check box Japanese text of Object
    /// Properties, ADR 0218).
    pub fn start_japanese_text(&mut self, id: emb_model::ObjectId, japanese: bool) {
        if self.shapes_job_busy() {
            return;
        }
        let objects: Vec<Arc<DesignObject>> = self
            .doc
            .design()
            .objects()
            .iter()
            .filter(|o| o.id == id && shape_objects::kept_shapes(&o.kind).is_some())
            .cloned()
            .collect();
        if !objects.is_empty() {
            self.start_letters_again(objects, Some(japanese));
        }
    }

    /// Starts the job that makes the letters of `objects` again (with
    /// `japanese`, of Japanese text or not).
    fn start_letters_again(&mut self, objects: Vec<Arc<DesignObject>>, japanese: Option<bool>) {
        let groups = shape_objects::found_again(&objects, japanese);
        self.start_shapes_job(What::Again { objects, japanese }, AgainTask { groups });
    }

    /// `true` if a job runs; it says so if it runs on another design tab.
    fn shapes_job_busy(&mut self) -> bool {
        let Some(job) = &self.shapes_job else {
            return false;
        };
        if job.doc_id != self.doc_id {
            self.message = fill("{} is working on another design tab.", &[&job.what.command()]);
        }
        true
    }

    /// Starts the job that makes `what` with `task`.
    fn start_shapes_job(&mut self, what: What, task: impl Task<Out = Made>) {
        let go = Go::default();
        let rx = match crate::background::start(task, &go, || ()) {
            Ok(rx) => rx,
            Err(e) => {
                self.message = e.to_string();
                return;
            }
        };
        let Go { total, done, stop, .. } = go;
        self.shapes_job = Some(ShapesJob {
            doc_id: self.doc_id,
            what,
            total,
            done,
            stop,
            result: rx,
        });
    }

    /// Takes the result of Lettering from Shapes when it is there (with
    /// `wait`, waits for it). Returns `true` while it runs.
    pub fn poll_shapes_job(&mut self, wait: bool) -> bool {
        let Some(job) = &self.shapes_job else {
            return false;
        };
        // The job of another tab waits for its tab (it shows no window
        // here); the job of a closed tab stops.
        if job.doc_id != self.doc_id {
            if !self.tabs.iter().flatten().any(|s| s.doc_id == job.doc_id) {
                job.stop.store(true, Ordering::Relaxed);
                self.shapes_job = None;
            }
            return false;
        }
        // A window that previews its result as one merged step (the
        // Lettering window, Clean Up and others): the result waits, so its
        // Cancel can still take that step back.
        if self.previewing() && !wait {
            return true;
        }
        let made = if wait {
            job.result.recv().ok()
        } else {
            match job.result.try_recv() {
                Ok(m) => Some(m),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => None,
            }
        };
        let Some(job) = self.shapes_job.take() else {
            return false;
        };
        match (job.what, made.flatten()) {
            (What::Shapes(parts), Some(made)) => self.finish_lettering_from_shapes(parts, made),
            (What::Again { objects, japanese }, Some(made)) => {
                let label = What::Again {
                    objects: Vec::new(),
                    japanese,
                }
                .command();
                self.finish_letters_again(objects, made.into_iter().flatten().map(|(_, m)| m).collect(), label)
            }
            (what, None) => self.message = fill("{} stopped. The design did not change.", &[&what.command()]),
        }
        false
    }

    /// Puts the letters made again in the lettering `objects`, as one undo
    /// step with the name of the command `label`. No step if nothing
    /// changes.
    fn finish_letters_again(&mut self, objects: Vec<Arc<DesignObject>>, made: Vec<ShapeLetters>, label: &str) {
        let d = self.doc.design();
        if !objects.iter().all(|o| d.objects().iter().any(|x| Arc::ptr_eq(x, o))) {
            self.message = fill(
                "The lettering changed while its letters were made. Use {} once more.",
                &[&label],
            );
            return;
        }
        let again = shape_objects::again(&objects, made);
        if again.new.is_empty() {
            self.message = tr("The letters did not change: they are the letters of this version.").into();
            return;
        }
        let changed: Vec<emb_model::ObjectId> = again.new.iter().map(|(id, _)| *id).collect();
        let letter = self.reshape_letter_key();
        self.doc.edit(label, |d| shape_objects::set_again(d, again.new));
        // The letters of a changed lettering can be in another order and
        // have other parts: the letter that Reshape selected stays the same
        // letter (at its new place), and the node (a place in the paths)
        // goes.
        self.set_reshape_letter_key(letter);
        if changed.iter().any(|&id| self.selection.contains(id)) {
            self.select_nodes(Default::default());
        }
        self.message = if again.changed > 0 {
            fill("{} of {} letters changed.", &[&again.changed, &again.letters])
        } else if again.order_changed {
            tr("No letter changed. The lines sew in a new order.").into()
        } else {
            tr("No letter changed. The lettering keeps the new choice.").into()
        };
    }

    /// Puts the lettering made from the shapes of `parts` in their place,
    /// as one undo step.
    fn finish_lettering_from_shapes(&mut self, parts: Vec<Part>, made: Vec<Vec<(Point, ShapeLetters)>>) {
        // The shapes must be as they were when the job started.
        let d = self.doc.design();
        if !shape_objects::same(d, &parts) {
            self.message =
                tr("The shapes changed while the letters were made. Use Lettering from Shapes again.").into();
            return;
        }
        let kinds = shape_objects::lettering(made, &d.fabric_change(&self.fabrics));
        if kinds.iter().all(Vec::is_empty) {
            self.message = tr("No letters were found in the selected shapes.").into();
            return;
        }
        let colors = d.color_functions();
        let new = self
            .doc
            .edit(tr("Lettering from Shapes"), |d| shape_objects::place(d, &parts, kinds));
        self.message = fill("{} lettering objects made from the shapes.", &[&new.len()]);
        self.selection.set_all(new);
        self.tell_lost_functions(colors.saturating_sub(self.doc.design().color_functions()));
    }
}

#[cfg(test)]
impl AppState {
    /// A job that does not end, with `done` of `total` letters made (the
    /// pictures of the windows): of Make Letters Again with `again`, else
    /// of Lettering from Shapes.
    pub(crate) fn show_letters_job(&mut self, again: bool, total: usize, done: usize) {
        let (tx, rx) = std::sync::mpsc::channel();
        // The job ends when the sender goes: it stays to the end of the test.
        std::mem::forget(tx);
        let what = if again {
            What::Again {
                objects: Vec::new(),
                japanese: None,
            }
        } else {
            What::Shapes(Vec::new())
        };
        self.shapes_job = Some(ShapesJob {
            doc_id: self.doc_id,
            what,
            total: Arc::new(AtomicUsize::new(total)),
            done: Arc::new(AtomicUsize::new(done)),
            stop: Arc::new(AtomicBool::new(false)),
            result: rx,
        });
    }
}

/// The window of a job: the progress and Stop.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.poll_shapes_job(false) {
        return;
    }
    let Some(job) = &st.shapes_job else {
        return;
    };
    let (total, done) = (job.total.load(Ordering::Relaxed), job.done.load(Ordering::Relaxed));
    let mut stop = false;
    // One window id for both commands (the help of F1 and the place).
    crate::dock::docked(
        crate::kit::Window::new(job.what.command()).id(egui::Id::new("Lettering from Shapes")),
        ctx,
        egui::Id::new("Lettering from Shapes"),
        st.canvas_rect,
    )
    .resizable(false)
    .show(ctx, |ui| {
        if total == 0 {
            ui.label(tr("Finding the letters…"));
            ui.add(egui::ProgressBar::new(0.0).animate(true));
        } else {
            ui.label(fill("Making the letters: {} of {}", &[&done.min(total), &total]));
            ui.add(egui::ProgressBar::new(done as f32 / total as f32));
        }
        let keep = match job.what {
            What::Shapes(_) => tr("Stop and keep the shapes as they are."),
            What::Again { .. } => tr("Stop and keep the letters as they are."),
        };
        stop = ui.button(tr("Stop")).on_hover_text(keep).clicked();
    });
    if stop {
        job.stop.store(true, Ordering::Relaxed);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{
        FillParams, HoopCatalog, Lettering, MachineCatalog, ObjectId, ObjectKind, Rgb, ThreadId, VectorStyle,
    };

    use super::*;

    /// A fill for each letter of `text` in Lato Bold, at capital height
    /// 20 mm from `at` (Y down); with `vector`, the last letter is a vector
    /// shape in red.
    fn letters(st: &mut AppState, text: &str, at: Point, vector: bool) -> Vec<ObjectId> {
        let f = emb_letter::bundled::font("Lato", "Bold").unwrap();
        let s = 20.0 / f.cap_height;
        let mut x = 0.0;
        let mut ids = Vec::new();
        let n = text.chars().count();
        for (i, c) in text.chars().enumerate() {
            let g = f.glyph(c).unwrap();
            let rings: Vec<Path> = f
                .contours(g)
                .into_iter()
                .map(|r| {
                    let pts: Vec<Point> = r
                        .iter()
                        .map(|p| Point::new(at.x + x + p.x * s, at.y + p.y * s))
                        .collect();
                    Path::polygon(&pts)
                })
                .collect();
            x += f.advance(g) * s;
            let kind = if vector && i + 1 == n {
                ObjectKind::Vector {
                    path: Path::joined(&rings),
                    style: VectorStyle::filled(Rgb(200, 20, 20)),
                }
            } else {
                let groups = emb_geom::region::nest(&rings);
                let outers: Vec<Path> = groups.iter().map(|(o, _)| o.clone()).collect();
                ObjectKind::Fill {
                    outer: Path::joined(&outers),
                    holes: groups.into_iter().flat_map(|(_, h)| h).collect(),
                    params: FillParams::default(),
                }
            };
            ids.push(st.doc.edit("add", |d| d.add_object(ThreadId(0), kind)));
        }
        ids
    }

    /// The objects of a design, to compare.
    fn objects(d: &emb_model::Design) -> Vec<(ObjectId, ThreadId, ObjectKind)> {
        d.objects().iter().map(|o| (o.id, o.thread, o.kind.clone())).collect()
    }

    fn state() -> AppState {
        AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new())
    }

    /// The exit test of P23 Milestone 3: the command makes lettering objects
    /// in one undo step, Undo gives the shapes back, and Stop leaves the
    /// design as it was.
    #[test]
    fn shapes_become_lettering_in_one_undo_step() {
        let mut st = state();
        let ids = letters(&mut st, "Logo", Point::new(-30.0, 10.0), true);
        let other = letters(&mut st, "x", Point::new(40.0, 10.0), false)[0];
        st.selection.set_all(ids.clone());
        let before = st.doc.design().clone();
        let steps = st.doc.undo_len();
        let s = crate::ribbon::SelInfo::of(&st);
        assert!(st.can(crate::ribbon::Cmd::LetteringFromShapes, &s));
        st.start_lettering_from_shapes();
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1);
        let d = st.doc.design();
        let lettering: Vec<&Lettering> = d
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) => Some(&**l),
                _ => None,
            })
            .collect();
        // The fills of "Log" are one object; the red vector "o" is another.
        assert_eq!(lettering.len(), 2, "{}", st.message);
        assert_eq!(lettering.iter().map(|l| l.letters.len()).sum::<usize>(), 4);
        assert!(lettering.iter().all(|l| l.from_shapes() && !l.letters.is_empty()));
        // In the place of the shapes, before the other fill; the shapes are gone.
        assert_eq!(d.objects().len(), 3);
        assert_eq!(d.objects()[2].id, other);
        assert!(ids.iter().all(|id| d.object(*id).is_none()));
        assert_eq!(st.selection.len(), 2);
        // The letter of the red vector has a red thread.
        let red = d.objects()[1].thread;
        let color = d.threads.iter().find(|t| t.id == red).unwrap().color;
        assert!(emb_model::Lab::of(color).distance(emb_model::Lab::of(Rgb(200, 20, 20))) <= 12.0);
        st.doc.undo();
        assert_eq!(objects(st.doc.design()), objects(&before));
        // Stop: no change and no undo step.
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        st.shapes_job.as_ref().unwrap().stop.store(true, Ordering::Relaxed);
        assert!(!st.poll_shapes_job(true));
        assert_eq!(objects(st.doc.design()), objects(&before));
        assert_eq!(st.doc.undo_len(), steps);
    }

    /// The lettering object `id`.
    fn lettering_of(st: &AppState, id: ObjectId) -> Lettering {
        match &st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            k => panic!("{k:?}"),
        }
    }

    /// Make Letters Again (ADR 0215): lettering from shapes with a letter
    /// that an older version made (no columns) gets the letters of this
    /// version in one undo step, and the change of a single letter stays.
    /// A second time changes nothing and makes no undo step.
    /// The functions of all the shapes go along (ADR 0280); a color change
    /// cannot, and the program says so.
    #[test]
    fn the_lettering_keeps_the_functions_of_the_shapes() {
        use emb_model::{FunctionKind, StitchFunction, StitchPlace};
        let mut st = state();
        let ids = letters(&mut st, "Logo", Point::new(-30.0, 10.0), false);
        st.doc.edit("t", |d| {
            let t = d.add_thread("Gold", Rgb(200, 180, 0));
            for (k, id) in ids.iter().enumerate() {
                let at = StitchPlace::at(d.bbox_of(&[*id]).unwrap().center());
                let list = &mut d.object_mut(*id).unwrap().stitch_functions;
                list.push(StitchFunction::new(
                    at,
                    FunctionKind::Stop {
                        note: format!("Stop {k}"),
                    },
                ));
                if k == 2 {
                    list.push(StitchFunction::new(at, FunctionKind::Color { thread: t }));
                }
            }
        });
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        assert!(!st.poll_shapes_job(true));
        let id = st.selection.single().unwrap();
        let stops = &st.doc.design().object(id).unwrap().stitch_functions;
        assert_eq!(stops.len(), 4, "{stops:?}");
        assert!(st.message.contains("that went: 1"), "{}", st.message);
    }

    #[test]
    fn make_letters_again_gives_the_letters_of_this_version() {
        let mut st = state();
        let ids = letters(&mut st, "Rab", Point::new(-20.0, 10.0), false);
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        st.poll_shapes_job(true);
        let id = st.selection.single().unwrap();
        let made = lettering_of(&st, id);
        st.doc.edit("older", |d| {
            while !d.threads.iter().any(|t| t.id == ThreadId(7)) {
                d.add_thread("Red", emb_model::Rgb(200, 20, 40));
            }
            let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind else {
                panic!()
            };
            let second = &mut l.shapes.as_mut().unwrap().letters[1];
            second.columns.clear();
            second.routed = false;
            second.columns_cover = false;
            l.edit_mut(0).rotate_deg = 10.0;
            l.edit_mut(1).thread = Some(ThreadId(7));
            emb_letter::relayout_shapes(l);
            // An object inside it and a stop stay (P26).
            let at = emb_model::StitchPlace::at(d.bbox_of(&[id]).unwrap().center());
            let square = emb_geom::Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(4.0, 4.0)));
            let guest = d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer: square,
                    holes: Vec::new(),
                    params: Default::default(),
                },
            );
            d.insert_into(id, at, &[guest]);
            let stop = emb_model::FunctionKind::Stop { note: "Look".into() };
            let list = &mut d.object_mut(id).unwrap().stitch_functions;
            list.push(emb_model::StitchFunction::new(at, stop));
        });
        let functions = |st: &AppState| st.doc.design().object(id).unwrap().stitch_functions.clone();
        let old_functions = functions(&st);
        assert_eq!(old_functions.len(), 2);
        let older = lettering_of(&st, id);
        let steps = st.doc.undo_len();
        let s = crate::ribbon::SelInfo::of(&st);
        assert!(st.can(crate::ribbon::Cmd::MakeLettersAgain, &s));
        st.start_make_letters_again();
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1, "{}", st.message);
        let again = lettering_of(&st, id);
        assert_eq!(again.shapes, made.shapes);
        assert_eq!(again.edit(0).map(|e| e.rotate_deg), Some(10.0));
        assert_eq!(again.edit(1).and_then(|e| e.thread), Some(ThreadId(7)));
        assert_ne!(again.letters, older.letters);
        assert_eq!(functions(&st), old_functions);
        assert_eq!(st.doc.design().inserted().len(), 1);
        st.start_make_letters_again();
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1, "{}", st.message);
        st.doc.undo();
        assert_eq!(lettering_of(&st, id), older);
        // Not for other objects.
        let other = letters(&mut st, "x", Point::new(40.0, 10.0), false)[0];
        st.selection.set_all(vec![other]);
        let s = crate::ribbon::SelInfo::of(&st);
        assert!(!st.can(crate::ribbon::Cmd::MakeLettersAgain, &s));
    }

    /// The last font of the user is a special font (P32): the lettering from
    /// shapes and Make Letters Again take no foam, no fabric and no color of
    /// it, and the lettering in that font stays as it is.
    #[test]
    fn make_letters_again_after_a_special_font() {
        let mut st = state();
        use emb_letter::special::Look;
        let block = emb_letter::bundled::embroidery("Block Sans").unwrap();
        for (k, look) in [Look::Foam, Look::Applique, Look::Shadow].into_iter().enumerate() {
            let name = look.name();
            let f = emb_letter::special::make(&block, look, name).unwrap();
            let mut l = Lettering::new(
                "AB",
                emb_letter::LetterSource::font_ref(&f),
                30.0,
                Point::new(-30.0, 60.0 + 50.0 * k as f64),
            );
            emb_letter::relayout(&mut l, &f);
            let special = st.doc.edit("special", |d| {
                emb_letter::special::set_up(d, &mut l, None, &f, None);
                d.add_object(ThreadId(0), ObjectKind::Lettering(Box::new(l)))
            });
            let before = lettering_of(&st, special);
            st.letter_font = before.font.clone();
            let ids = letters(&mut st, "Rab", Point::new(-20.0, 10.0), false);
            st.selection.set_all(ids);
            st.start_lettering_from_shapes();
            st.poll_shapes_job(true);
            let id = st.selection.single().unwrap();
            let made = lettering_of(&st, id);
            assert!(made.from_shapes() && made.part_threads.is_empty(), "{name}");
            assert!(made.applique.is_none() && !made.satin.puff, "{name}");
            st.doc.edit("older", |d| {
                let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind else {
                    panic!()
                };
                l.shapes.as_mut().unwrap().letters[1].columns.clear();
                emb_letter::relayout_shapes(l);
            });
            st.selection.set_all(vec![special, id]);
            st.start_make_letters_again();
            assert!(!st.poll_shapes_job(true));
            assert_eq!(lettering_of(&st, id), made, "{name}");
            assert_eq!(lettering_of(&st, special), before, "{name}");
        }
    }

    /// The check box Japanese text (ADR 0218): the letters are made again
    /// as letters of Japanese text in one undo step, and the lettering keeps
    /// the choice: Make Letters Again keeps it, and Undo takes it back.
    #[test]
    fn japanese_text_makes_the_letters_again() {
        let mut st = state();
        let ids = letters(&mut st, "Rab", Point::new(-20.0, 10.0), false);
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        st.poll_shapes_job(true);
        let id = st.selection.single().unwrap();
        let japanese = |st: &AppState| lettering_of(st, id).shapes.unwrap().japanese;
        assert!(!japanese(&st));
        let steps = st.doc.undo_len();
        st.start_japanese_text(id, true);
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1, "{}", st.message);
        assert!(japanese(&st));
        st.selection.set_all(vec![id]);
        st.start_make_letters_again();
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1, "{}", st.message);
        assert!(japanese(&st));
        st.doc.undo();
        assert!(!japanese(&st));
    }

    /// The audit of 2026-12-14: Make Letters Again of lettering of two
    /// lines from an earlier version gives the second line its order from
    /// right to left (ADR 0221). That moves the places of the letters: the
    /// letter that Reshape selected stays the same letter, at its new place,
    /// also after an undo and a redo, and the node goes (a Delete took a
    /// node of another letter). With no change of a letter, the message
    /// says that the order changed.
    #[test]
    fn make_letters_again_keeps_the_reshape_letter() {
        let mut st = state();
        let mut ids = letters(&mut st, "lll", Point::new(-20.0, 10.0), false);
        ids.extend(letters(&mut st, "lll", Point::new(-20.0, 40.0), false));
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        st.poll_shapes_job(true);
        let id = st.selection.single().unwrap();
        let order: Vec<usize> = lettering_of(&st, id).letters.iter().map(|l| l.index).collect();
        assert_eq!(order, vec![0, 1, 2, 5, 4, 3]);
        // As a design of v0.8.0: no sew order.
        st.doc.edit("older", |d| {
            let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind else {
                panic!()
            };
            l.shapes.as_mut().unwrap().sew_order.clear();
            emb_letter::relayout_shapes(l);
        });
        st.reshape.letter = Some((id, 3));
        st.reshape.node = Some((20, emb_geom::nodes::NodeId { sub: 0, idx: 0 }));
        let steps = st.doc.undo_len();
        st.start_make_letters_again();
        assert!(!st.poll_shapes_job(true));
        assert_eq!(st.doc.undo_len(), steps + 1, "{}", st.message);
        let order: Vec<usize> = lettering_of(&st, id).letters.iter().map(|l| l.index).collect();
        assert_eq!(order, vec![0, 1, 2, 5, 4, 3]);
        assert_eq!(st.reshape.letter, Some((id, 5)));
        assert_eq!(st.reshape.node, None);
        assert_eq!(st.message, tr("No letter changed. The lines sew in a new order."));
        st.undo();
        assert_eq!(st.reshape.letter, Some((id, 3)));
        st.redo();
        assert_eq!(st.reshape.letter, Some((id, 5)));
    }

    /// A selected shape with no area (a line) is not a letter: it stays as
    /// it is.
    #[test]
    fn a_shape_with_no_area_stays() {
        let mut st = state();
        let mut ids = letters(&mut st, "Hi", Point::new(0.0, 10.0), false);
        let line = st.doc.edit("add", |d| {
            d.add_object(
                ThreadId(0),
                ObjectKind::Vector {
                    path: Path::new()
                        .move_to(Point::new(0.0, 30.0))
                        .line_to(Point::new(40.0, 30.0)),
                    style: VectorStyle::filled(Rgb(200, 20, 20)),
                },
            )
        });
        ids.push(line);
        st.selection.set_all(ids);
        st.start_lettering_from_shapes();
        assert!(!st.poll_shapes_job(true));
        let d = st.doc.design();
        assert_eq!(d.objects().len(), 2, "{}", st.message);
        assert!(d.object(line).is_some());
    }

    /// A selection with no fills or vectors cannot use the command.
    #[test]
    fn the_command_needs_shapes() {
        let mut st = state();
        let s = crate::ribbon::SelInfo::of(&st);
        assert!(!st.can(crate::ribbon::Cmd::LetteringFromShapes, &s));
        st.start_lettering_from_shapes();
        assert!(st.shapes_job.is_none());
    }

    /// The owner's request of 2026-12-10 (ADR 0195): the satin columns that
    /// Convert to Satin (or Picture to Design) made of letters, with the
    /// travel runs of their route, become lettering. The columns of a letter
    /// are one area, so each letter is one letter; a selected run away from
    /// them stays.
    #[test]
    fn satin_columns_and_their_travel_become_lettering() {
        let mut st = state();
        let ids = letters(&mut st, "HT", Point::new(-20.0, 10.0), false);
        let current = st.doc.design().current.clone();
        let made: Vec<Vec<ObjectKind>> = ids
            .iter()
            .map(|id| {
                let kind = &st.doc.design().object(*id).unwrap().kind;
                emb_letter::satin_columns::convert(kind, emb_model::ConvertTo::Satin, &current, 0.0).unwrap()
            })
            .collect();
        assert!(
            made.iter()
                .all(|m| m.iter().filter(|k| matches!(k, ObjectKind::Satin { .. })).count() >= 2)
        );
        assert!(
            made.iter().flatten().any(|k| matches!(k, ObjectKind::Running { .. })),
            "a travel run"
        );
        let away = ObjectKind::Running {
            path: Path::new()
                .move_to(Point::new(60.0, 60.0))
                .line_to(Point::new(80.0, 60.0)),
            params: Default::default(),
        };
        st.doc.edit("convert", |d| {
            for (id, kinds) in ids.iter().zip(made) {
                crate::actions::replace_with(d, *id, kinds);
            }
            d.add_object(ThreadId(0), away.clone());
        });
        let all: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        st.selection.set_all(all);
        let s = crate::ribbon::SelInfo::of(&st);
        assert!(st.can(crate::ribbon::Cmd::LetteringFromShapes, &s));
        st.start_lettering_from_shapes();
        st.poll_shapes_job(true);
        let d = st.doc.design();
        let kinds: Vec<&ObjectKind> = d.objects().iter().map(|o| &o.kind).collect();
        assert_eq!(kinds.len(), 2, "{kinds:?}");
        let ObjectKind::Lettering(l) = kinds[0] else {
            panic!("{:?}", kinds[0]);
        };
        assert_eq!(l.shapes.as_ref().unwrap().letters.len(), 2);
        assert_eq!(*kinds[1], away);
    }
}
