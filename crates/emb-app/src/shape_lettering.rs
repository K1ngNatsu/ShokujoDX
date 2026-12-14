//! Lettering from Shapes (P23 Milestone 3, ADR 0182): the selected fills
//! and vector shapes (the text of a logo that has no font) become lettering
//! objects whose letters are the shapes (`emb_letter::shape_letters`).
//! Selected satin columns of a thread (the columns that Convert to Satin
//! or Picture to Design made of letters) are one area together, and the
//! selected runs in that area (their travel) go with them (ADR 0195).
//!
//! The letters are made on threads in the background. A window shows the
//! progress and a Stop button. The shapes of each thread (or of each color
//! of vectors) become lettering objects of that thread, in the place of the
//! first of them in the sew order. It is one undo step.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;
use emb_geom::{Path, Point};
use emb_letter::shape_letters;
use emb_model::{DesignObject, Lettering, ObjectKind, Rgb, ShapeLetters, ThreadId};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The tolerance of the rings of the shapes, in mm.
const FLATTEN_TOL_MM: f64 = 0.02;

/// The thread of the new lettering of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Color {
    /// The thread of the fills.
    Thread(ThreadId),
    /// A thread for the color of the vectors (`vectors::nearest_thread`).
    Rgb(Rgb),
    /// Vectors with no color: the thread of the first shape.
    None,
}

/// The shapes of one thread, in sew order.
struct Part {
    color: Color,
    objects: Vec<Arc<DesignObject>>,
    /// The selected runs in the area of the satin columns of the part (the
    /// travel of their route): they go with the columns.
    riders: Vec<Arc<DesignObject>>,
}

/// A selected run of a thread with satin columns goes with them if each
/// of its points is in their area or this near to it, mm.
const RIDER_MM: f64 = 0.3;

/// What the thread of a job gives: for each part, the origin and the
/// letters of each of its lettering objects. `None`: the user stopped it.
type Made = Option<Vec<Vec<(Point, ShapeLetters)>>>;

/// What a job makes.
enum What {
    /// Lettering from the shapes of each part.
    Shapes(Vec<Part>),
    /// The letters of each lettering from shapes again, from its kept
    /// shapes (Make Letters Again, ADR 0215). Each gives one group.
    Again(Vec<Arc<DesignObject>>),
}

impl What {
    /// The name of the command, for the window and the messages.
    fn command(&self) -> &'static str {
        match self {
            What::Shapes(_) => "Lettering from Shapes",
            What::Again(_) => "Make Letters Again",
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

/// The rings of a fill, of a vector with closed subpaths or of a satin
/// column (the ring between its rails), in mm. `None` for another object.
fn rings_of(kind: &ObjectKind) -> Option<Vec<Vec<Point>>> {
    let paths: Vec<Path> = match kind {
        ObjectKind::Satin { geometry, .. } => {
            let points =
                |p: &Path| -> Vec<Point> { p.flatten(FLATTEN_TOL_MM).into_iter().flat_map(|l| l.points).collect() };
            let mut ring = points(&geometry.rail_a);
            ring.extend(points(&geometry.rail_b).into_iter().rev());
            return (ring.len() >= 3).then(|| vec![ring]);
        }
        ObjectKind::Fill { outer, holes, .. } => std::iter::once(outer)
            .chain(holes)
            .flat_map(Path::subpaths)
            .map(Path::closed)
            .collect(),
        ObjectKind::Vector { path, .. } => path.subpaths().into_iter().map(Path::closed).collect(),
        _ => return None,
    };
    let rings: Vec<Vec<Point>> = paths
        .iter()
        .flat_map(|p| p.flatten(FLATTEN_TOL_MM))
        .map(|l| l.points)
        .filter(|r| r.len() >= 3)
        .collect();
    (!rings.is_empty()).then_some(rings)
}

/// The thread of the lettering made from `o`.
fn color_of(o: &DesignObject) -> Color {
    match &o.kind {
        ObjectKind::Vector { style, .. } => emb_model::ConvertTo::Fill.color(style).map_or(Color::None, Color::Rgb),
        _ => Color::Thread(o.thread),
    }
}

impl AppState {
    /// Starts Lettering from Shapes on the selected fills and vectors.
    pub fn start_lettering_from_shapes(&mut self) {
        if self.shapes_job_busy() {
            return;
        }
        let d = self.doc.design();
        let selected = self.selection.ids();
        // The shapes in sew order, in parts by thread.
        let mut parts: Vec<Part> = Vec::new();
        for o in d.objects() {
            // A shape with no area stays as it is.
            if !selected.contains(&o.id) || !rings_of(&o.kind).is_some_and(|r| shape_letters::usable(&r)) {
                continue;
            }
            let color = color_of(o);
            match parts.iter_mut().find(|p| p.color == color) {
                Some(p) => p.objects.push(o.clone()),
                None => parts.push(Part {
                    color,
                    objects: vec![o.clone()],
                    riders: Vec::new(),
                }),
            }
        }
        if parts.is_empty() {
            self.message = tr("Select the fills, satin columns or vector shapes of the letters first.").into();
            return;
        }
        let shapes: Vec<Vec<Vec<Vec<Point>>>> = parts.iter().map(shapes_of).collect();
        // The runs in the area of the columns of a part go with them.
        for (part, shapes) in parts.iter_mut().zip(&shapes) {
            let Color::Thread(thread) = part.color else { continue };
            if !part.objects.iter().any(|o| matches!(o.kind, ObjectKind::Satin { .. })) {
                continue;
            }
            for o in d.objects() {
                if selected.contains(&o.id) && o.thread == thread && is_rider(&o.kind, shapes) {
                    part.riders.push(o.clone());
                }
            }
        }
        self.start_shapes_job(What::Shapes(parts), move |t, n, s| make(&shapes, t, n, s));
    }

    /// Starts Make Letters Again on the selected lettering from shapes (ADR
    /// 0215): the engine makes the columns, the joins and the route of the
    /// kept letters again.
    pub fn start_make_letters_again(&mut self) {
        if self.shapes_job_busy() {
            return;
        }
        let d = self.doc.design();
        let selected = self.selection.ids();
        let objects: Vec<Arc<DesignObject>> = d
            .objects()
            .iter()
            .filter(|o| selected.contains(&o.id) && kept_shapes(&o.kind).is_some())
            .cloned()
            .collect();
        if objects.is_empty() {
            self.message = tr("Select lettering from shapes first.").into();
            return;
        }
        let groups: Vec<shape_letters::FoundGroup> = objects
            .iter()
            .filter_map(|o| kept_shapes(&o.kind))
            .map(shape_letters::found_again)
            .collect();
        self.start_shapes_job(What::Again(objects), move |t, n, s| {
            t.store(
                groups.iter().map(|g| g.letters.len()).sum::<usize>().max(1),
                Ordering::Relaxed,
            );
            let made = shape_letters::make_letters(&groups, s, n)?;
            Some(made.into_iter().map(|m| vec![(Point::ZERO, m)]).collect())
        });
    }

    /// `true` if a job runs; it says so if it runs on another design tab.
    fn shapes_job_busy(&mut self) -> bool {
        let Some(job) = &self.shapes_job else {
            return false;
        };
        if job.doc_id != self.doc_id {
            self.message = fill("{} is working on another design tab.", &[&tr(job.what.command())]);
        }
        true
    }

    /// Starts the thread of a job that makes `what` with `work` (with the
    /// counts of the letters and the stop flag).
    fn start_shapes_job(
        &mut self,
        what: What,
        work: impl FnOnce(&AtomicUsize, &AtomicUsize, &AtomicBool) -> Made + Send + 'static,
    ) {
        let (tx, rx) = channel();
        let (total, done, stop) = (
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let (t, n, s) = (total.clone(), done.clone(), stop.clone());
        std::thread::spawn(move || {
            tx.send(work(&t, &n, &s)).ok();
        });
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
            (What::Again(objects), Some(made)) => {
                self.finish_letters_again(objects, made.into_iter().flatten().map(|(_, m)| m).collect())
            }
            (what, None) => self.message = fill("{} stopped. The design did not change.", &[&tr(what.command())]),
        }
        false
    }

    /// Puts the letters made again in the lettering `objects`, as one undo
    /// step. No step if no letter changes.
    fn finish_letters_again(&mut self, objects: Vec<Arc<DesignObject>>, made: Vec<ShapeLetters>) {
        let d = self.doc.design();
        if !objects.iter().all(|o| d.objects().iter().any(|x| Arc::ptr_eq(x, o))) {
            self.message =
                tr("The lettering changed while its letters were made. Click Make Letters Again once more.").into();
            return;
        }
        let (mut changed, mut letters) = (0, 0);
        let mut new = Vec::new();
        for (o, m) in objects.iter().zip(made) {
            let Some(old) = kept_shapes(&o.kind) else { continue };
            letters += m.letters.len();
            let n = old.letters.iter().zip(&m.letters).filter(|(a, b)| a != b).count();
            changed += n;
            if *old != m {
                new.push((o.id, m));
            }
        }
        if new.is_empty() {
            self.message = tr("The letters did not change: they are the letters of this version.").into();
            return;
        }
        self.doc.edit(tr("Make Letters Again"), |d| {
            for (id, m) in new {
                if let Some(o) = d.object_mut(id)
                    && let ObjectKind::Lettering(l) = &mut o.kind
                {
                    l.shapes = Some(Box::new(m));
                    emb_letter::relayout_shapes(l);
                }
            }
        });
        self.message = fill("{} of {} letters changed.", &[&changed, &letters]);
    }

    /// Puts the lettering made from the shapes of `parts` in their place,
    /// as one undo step.
    fn finish_lettering_from_shapes(&mut self, parts: Vec<Part>, made: Vec<Vec<(Point, ShapeLetters)>>) {
        // The shapes must be as they were when the job started.
        let d = self.doc.design();
        let same = parts
            .iter()
            .flat_map(|p| p.objects.iter().chain(&p.riders))
            .all(|o| d.objects().iter().any(|x| Arc::ptr_eq(x, o)));
        if !same {
            self.message =
                tr("The shapes changed while the letters were made. Use Lettering from Shapes again.").into();
            return;
        }
        let change = d.fabric_change(&self.fabrics);
        let kinds: Vec<Vec<ObjectKind>> = made
            .into_iter()
            .map(|groups| {
                groups
                    .into_iter()
                    .map(|(origin, letters)| {
                        let mut l = Lettering::of_shapes(letters, origin);
                        // New lettering suits the fabric of the design (ADR 0163).
                        change.satin(&mut l.satin);
                        change.fill(&mut l.fill);
                        emb_letter::relayout_shapes(&mut l);
                        ObjectKind::Lettering(Box::new(l))
                    })
                    .collect()
            })
            .collect();
        let letters: usize = kinds.iter().map(Vec::len).sum();
        if letters == 0 {
            self.message = tr("No letters were found in the selected shapes.").into();
            return;
        }
        let new = self.doc.edit(tr("Lettering from Shapes"), |d| {
            let mut new = Vec::new();
            for (part, kinds) in parts.iter().zip(kinds) {
                // A part with no letters stays as it is.
                if kinds.is_empty() {
                    continue;
                }
                let thread = match part.color {
                    Color::Rgb(c) => Some(crate::vectors::nearest_thread(d, c)),
                    Color::Thread(_) | Color::None => None,
                };
                for o in part.objects[1..].iter().chain(&part.riders) {
                    d.remove_object(o.id);
                }
                let ids = crate::actions::replace_with(d, part.objects[0].id, kinds);
                for id in &ids {
                    if let (Some(t), Some(o)) = (thread, d.object_mut(*id)) {
                        o.thread = t;
                    }
                }
                new.extend(ids);
            }
            new
        });
        self.message = fill("{} lettering objects made from the shapes.", &[&new.len()]);
        self.selection.set_all(new);
    }
}

/// The shapes of the letters of `part`: the rings of each fill and vector,
/// and the area of all its satin columns as one (the columns of a letter
/// overlap at its joints), each region a shape.
fn shapes_of(part: &Part) -> Vec<Vec<Vec<Point>>> {
    let mut shapes = Vec::new();
    let mut columns = Vec::new();
    for o in &part.objects {
        let Some(mut rings) = rings_of(&o.kind) else { continue };
        if matches!(o.kind, ObjectKind::Satin { .. }) {
            // All the same way round, so the nonzero rule joins them.
            for r in &mut rings {
                if emb_geom::region::ring_signed_area(r) < 0.0 {
                    r.reverse();
                }
            }
            columns.extend(rings);
        } else {
            shapes.push(rings);
        }
    }
    shapes.extend(
        emb_geom::region::fill_nonzero(&columns)
            .into_iter()
            .map(|r| std::iter::once(r.outer).chain(r.holes).collect()),
    );
    shapes
}

/// `true` if `kind` is a run whose points are all in the `shapes` (each
/// its rings, even-odd) or within [`RIDER_MM`] of them.
fn is_rider(kind: &ObjectKind, shapes: &[Vec<Vec<Point>>]) -> bool {
    let ObjectKind::Running { path, .. } = kind else {
        return false;
    };
    let near = |q: Point| {
        shapes.iter().any(|rings| {
            emb_geom::region::rings_contain(rings, q)
                || rings
                    .iter()
                    .any(|r| (0..r.len()).any(|i| q.distance_to_segment(r[i], r[(i + 1) % r.len()]) < RIDER_MM))
        })
    };
    let points: Vec<Point> = path
        .flatten(FLATTEN_TOL_MM)
        .into_iter()
        .flat_map(|l| l.points)
        .collect();
    !points.is_empty() && points.into_iter().all(near)
}

/// The work of the thread of a job: the letters of the shapes of each part
/// (`total` when they are found, `done` for each letter that is made).
fn make(shapes: &[Vec<Vec<Vec<Point>>>], total: &AtomicUsize, done: &AtomicUsize, stop: &AtomicBool) -> Made {
    let found: Vec<Vec<shape_letters::FoundGroup>> = shapes.iter().map(|s| shape_letters::find_letters(s)).collect();
    total.store(
        found.iter().flatten().map(|g| g.letters.len()).sum::<usize>().max(1),
        Ordering::Relaxed,
    );
    let all: Vec<shape_letters::FoundGroup> = found.iter().flatten().cloned().collect();
    let mut made = shape_letters::make_letters(&all, stop, done)?.into_iter();
    Some(
        found
            .iter()
            .map(|groups| groups.iter().zip(made.by_ref()).map(|(g, s)| (g.origin, s)).collect())
            .collect(),
    )
}

/// The kept shapes of lettering from shapes.
fn kept_shapes(kind: &ObjectKind) -> Option<&ShapeLetters> {
    match kind {
        ObjectKind::Lettering(l) => l.shapes.as_deref(),
        _ => None,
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
        egui::Window::new(tr(job.what.command())).id(egui::Id::new("Lettering from Shapes")),
        ctx,
        egui::Id::new("Lettering from Shapes"),
        st.canvas_rect,
    )
    .collapsible(false)
    .resizable(false)
    .show(ctx, |ui| {
        if total == 0 {
            ui.label(tr("Finding the letters…"));
            ui.add(egui::ProgressBar::new(0.0).animate(true));
        } else {
            ui.label(fill("Making the letters: {} of {}", &[&done.min(total), &total]));
            ui.add(egui::ProgressBar::new(done as f32 / total as f32));
        }
        stop = ui
            .button(tr("Stop"))
            .on_hover_text(tr("Stop and keep the shapes as they are."))
            .clicked();
    });
    if stop {
        job.stop.store(true, Ordering::Relaxed);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
}

#[cfg(test)]
mod tests {
    use emb_model::{FillParams, HoopCatalog, MachineCatalog, ObjectId, VectorStyle};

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
            let ObjectKind::Lettering(l) = &mut d.object_mut(id).unwrap().kind else {
                panic!()
            };
            let second = &mut l.shapes.as_mut().unwrap().letters[1];
            second.columns.clear();
            second.routed = false;
            second.columns_cover = false;
            l.edit_mut(0).rotate_deg = 10.0;
            emb_letter::relayout_shapes(l);
        });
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
        assert_ne!(again.letters, older.letters);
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
