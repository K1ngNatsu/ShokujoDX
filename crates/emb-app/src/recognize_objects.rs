//! Recognize Objects (P18 Milestone 4, ADR 0134): the selected stitch
//! objects (from a machine file) become objects with stitch types: running
//! objects, satin columns and fills (`emb_art::part_objects::recognize`).
//!
//! The window shows the stitches of the file and the objects sewn again
//! next to each other, with the stitch counts and the places where the two
//! differ (red). Both pictures have the color of the kind of object that
//! the stitches become, so the areas of the file show before Accept (P24
//! Milestone 5). The list has each object that the stitches become: the
//! user keeps single objects as stitches. Accept makes the change as one
//! undo step; stitches kept one after the other are one stitch object.
//! With Options > Recognize objects when a machine file opens, Open does it
//! at once (`recognize_all`).
//!
//! Limits (P33 Milestone 3, ADR 0330): a closed part of the window has the
//! limits of `emb_art::parts::Limits`. A change makes the objects again on a
//! thread (`RecognizeDialog::follow`); the old ones show until the new ones
//! are there, and the choice stays for each object of the same stitches.
//! Make Objects keeps the limits in the settings.
//!
//! Outlines (P18 Milestone 7, ADR 0137): the user opens the outlines of
//! the same design (a vector file). The program puts them on the stitches
//! by their sizes, or by two points that the user clicks (an outline point,
//! then the same point of the stitches, two times). Each outline takes the
//! kind and the settings of the stitches inside it
//! (`emb_art::part_outlines`); the window draws the outlines on the stitches
//! of the file.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::mpsc;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};
use emb_art::part_objects::{Made, objects_with, recognize_with, stitch_design_of, stitches_of};
use emb_art::part_outlines::{self, Outline};
use emb_art::parts::{Limits, parts_with};
use emb_geom::{BBox, Point, Transform};
use emb_model::{Design, ObjectId, ObjectKind, Rgb, StitchDesign, StitchKind};
use emb_render::{Segment, SegmentKind};
use emb_stitch::PlanOptions;

use crate::app::AppState;
use crate::background::{Go, Task};
use crate::i18n::{fill, tr};
use crate::workspace::Length as _;

/// The size of each picture, screen points.
const PICTURE: Vec2 = Vec2::new(340.0, 260.0);
/// The pictures are compared in cells of at least this size, mm, and at
/// most this many cells on the long side.
const DIFF_CELL_MM: f64 = 1.0;
const DIFF_CELLS: f64 = 80.0;
/// A cell differs if one side has at least this much thread in it (mm of
/// thread for each mm of the cell side) and the other side less than this
/// part of it.
const DIFF_MIN: f64 = 0.8;
const DIFF_PART: f64 = 0.4;
/// The colors of the pictures: kept stitches, runs, satins, fills, the
/// places that differ, the background.
const KEPT: Rgb = Rgb(150, 150, 150);
const RUN: Rgb = Rgb(40, 110, 235);
const SATIN: Rgb = Rgb(240, 140, 20);
const FILL: Rgb = Rgb(30, 170, 80);
const DIFFER: Color32 = Color32::from_rgba_premultiplied(140, 20, 20, 110);
/// The outlines on the picture of the file: the ones that became objects,
/// the others.
const OUTLINE_USED: Color32 = Color32::from_rgb(200, 30, 200);
const OUTLINE_OTHER: Color32 = Color32::from_rgb(230, 160, 230);
/// A click snaps to an outline point or a needle point this near, mm.
const SNAP_MM: f64 = 3.0;
const BACKGROUND: Rgb = Rgb(250, 250, 250);

/// A stitch: from a needle point to the next, mm.
type Stitch = (Point, Point);
/// A stitch with the color of the kind of object that it becomes.
type Colored = (Stitch, Rgb);

/// A stitch object and the objects that its stitches become.
pub struct Target {
    pub id: ObjectId,
    s: StitchDesign,
    /// The objects that the stitches make with no outlines.
    base: Vec<Made>,
    pub made: Vec<Made>,
    /// The outline of each made object, if it has one.
    pub from: Vec<Option<usize>>,
    /// For each made object: make it (`true`) or keep its stitches.
    pub make: Vec<bool>,
    /// The stitches that each made object sews again.
    sewn: Vec<Vec<(Point, Point)>>,
}

/// The Recognize Objects window.
pub struct RecognizeDialog {
    pub targets: Vec<Target>,
    pictures: Option<Pictures>,
    /// The object of the list row under the pointer.
    hovered: Option<(usize, usize)>,
    /// The outlines of the design, if the user opened them.
    pub outlines: Option<Outlines>,
    opts: PlanOptions,
    /// The limits of the fields, and the limits of the objects that show.
    pub limits: Limits,
    shown_limits: Limits,
    /// The objects that a thread makes for other limits.
    job: Option<Job>,
    /// The part Limits opens or closes in the next frame (the first one:
    /// open when the limits are not the standard ones).
    unfold: Option<bool>,
    /// Counts the times that a job changed the objects (for the pictures).
    made_again: u64,
}

/// The objects of the targets for other limits, made on a thread.
struct Job {
    limits: Limits,
    /// The version of the outlines at the start: a job for other outlines
    /// is not used.
    version: u64,
    rx: mpsc::Receiver<Vec<MadeAgain>>,
}

/// The objects of the stitches of each target for the limits, made in the
/// background.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct MadeAgainTask {
    stitches: Vec<StitchDesign>,
    limits: Limits,
    placed: Vec<Outline>,
    opts: PlanOptions,
}

impl Task for MadeAgainTask {
    const NAME: &'static str = "recognize-objects";
    type Out = Vec<MadeAgain>;

    fn run(self, _: &Go) -> Vec<MadeAgain> {
        self.stitches
            .iter()
            .map(|s| {
                let base = objects_with(s, &parts_with(s, &self.limits), &self.limits);
                with_placed(s, base, &self.placed, &self.opts)
            })
            .collect()
    }
}

/// The first objects of the selected stitch objects: what the window opens
/// with.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RecognizeTask {
    kinds: Vec<(ObjectId, ObjectKind)>,
    limits: Limits,
    opts: PlanOptions,
}

/// The id of an object, its stitches, the objects that they make and how
/// these sew.
type Recognized = (ObjectId, StitchDesign, Vec<Made>, Vec<Vec<Stitch>>);

impl Task for RecognizeTask {
    const NAME: &'static str = "recognize-first";
    type Out = Vec<Recognized>;

    fn run(self, _: &Go) -> Vec<Recognized> {
        self.kinds
            .iter()
            .filter_map(|(id, kind)| {
                let (s, made) = recognize_with(kind, &self.limits)?;
                if made.is_empty() {
                    return None;
                }
                let sewn = sew_again(&s, &made, &self.opts);
                Some((*id, s, made, sewn))
            })
            .collect()
    }
}

/// The objects of one target.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct MadeAgain {
    base: Vec<Made>,
    made: Vec<Made>,
    from: Vec<Option<usize>>,
    sewn: Vec<Vec<Stitch>>,
}

/// The objects of the stitches `s` that come from `base` with the outlines
/// `placed` on them (none: `base`), and how they sew.
fn with_placed(s: &StitchDesign, base: Vec<Made>, placed: &[Outline], opts: &PlanOptions) -> MadeAgain {
    let (made, from) = if placed.is_empty() {
        (base.clone(), vec![None; base.len()])
    } else {
        part_outlines::with_outlines(s, base.clone(), placed)
    };
    let sewn = sew_again(s, &made, opts);
    MadeAgain { base, made, from, sewn }
}

/// The outlines that the user opened, and how they are on the stitches.
pub struct Outlines {
    /// The name of the file.
    pub file: String,
    /// The outlines as the file has them.
    raw: Vec<Outline>,
    /// From the file to the stitches.
    pub transform: Transform,
    /// The outlines on the stitches, each area on its own.
    pub placed: Vec<Outline>,
    /// Align by two points: the points clicked (an outline point, then the
    /// same point of the stitches, two times).
    pub aligning: Option<Vec<Point>>,
    /// Changes with each new place of the outlines (for the pictures).
    version: u64,
}

/// The two pictures for one choice of the objects to make.
struct Pictures {
    choice: Vec<Vec<bool>>,
    /// The version of the outlines and of the objects.
    version: (u64, u64),
    file: TextureHandle,
    objects: TextureHandle,
    /// The area of the pictures, mm.
    bbox: BBox,
    /// The cells that differ, mm.
    differ: Vec<BBox>,
    cell_mm: f64,
}

/// The color of a made object in the picture of the objects.
fn kind_color(kind: &ObjectKind) -> Rgb {
    match kind {
        ObjectKind::Running { .. } => RUN,
        ObjectKind::Satin { .. } => SATIN,
        ObjectKind::Fill { .. } => FILL,
        _ => KEPT,
    }
}

/// The stitches of a made object, as a key.
fn stitches_key(m: &Made) -> Vec<(usize, usize)> {
    m.records.iter().map(|r| (r.start, r.end)).collect()
}

/// The stitches of the records `rs` of `s`.
fn segments(s: &StitchDesign, rs: &[Range<usize>]) -> Vec<(Point, Point)> {
    rs.iter()
        .flat_map(|r| r.clone())
        .filter(|&i| i > 0 && s.records[i].kind == StitchKind::Stitch)
        .map(|i| (s.records[i - 1].pos, s.records[i].pos))
        .collect()
}

/// The stitches that each made object sews: the plan of the objects (with
/// the plan options `opts`), or the stitches of the file for stitches.
fn sew_again(s: &StitchDesign, made: &[Made], opts: &PlanOptions) -> Vec<Vec<(Point, Point)>> {
    let mut d = Design::new("");
    let t = d.add_thread("", Rgb(0, 0, 0));
    let ids: Vec<Option<ObjectId>> = made
        .iter()
        .map(|m| m.recognized().then(|| d.add_object(t, m.kind.clone())))
        .collect();
    let plan = emb_stitch::build_plan(&d, opts, &mut emb_stitch::StitchCache::default());
    made.iter()
        .zip(ids)
        .map(|(m, id)| match id {
            Some(id) => plan
                .spans
                .iter()
                .filter(|sp| sp.object == id)
                .flat_map(|sp| segments(&plan.stitches, std::slice::from_ref(&sp.records)))
                .collect(),
            None => segments(s, &m.records),
        })
        .collect()
}

/// The objects of a target for its choice: the made objects in order; the
/// stitches that stay, one after the other, are one stitch object.
fn kinds_of(t: &Target) -> Vec<ObjectKind> {
    let mut out = Vec::new();
    let mut kept: Vec<Range<usize>> = Vec::new();
    for (m, &make) in t.made.iter().zip(&t.make) {
        if make && m.recognized() {
            if !kept.is_empty() {
                kept.sort_by_key(|r| r.start);
                out.push(stitches_of(&t.s, &std::mem::take(&mut kept)));
            }
            out.push(m.kind.clone());
        } else {
            kept.extend(m.records.iter().cloned());
        }
    }
    // The stitches that stay sew in the order of the file (the audit of
    // P24: a fan before the passes of its column sewed after them).
    if !kept.is_empty() {
        kept.sort_by_key(|r| r.start);
        out.push(stitches_of(&t.s, &kept));
    }
    out
}

/// The thread of the segments in cells of `cell` mm.
fn thread_in_cells(segs: &[(Point, Point)], cell: f64) -> HashMap<(i64, i64), f64> {
    let mut out: HashMap<(i64, i64), f64> = HashMap::new();
    for &(a, b) in segs {
        let len = a.distance(b);
        let n = (len / (cell / 2.0)).ceil().max(1.0) as usize;
        for k in 0..n {
            let p = a.lerp(b, (k as f64 + 0.5) / n as f64);
            *out.entry(((p.x / cell).floor() as i64, (p.y / cell).floor() as i64))
                .or_default() += len / n as f64;
        }
    }
    out
}

/// The cells where the thread of `a` and `b` differ (see [`DIFF_MIN`]).
fn differ(a: &[(Point, Point)], b: &[(Point, Point)], cell: f64) -> Vec<BBox> {
    let (ma, mb) = (thread_in_cells(a, cell), thread_in_cells(b, cell));
    let mut keys: Vec<(i64, i64)> = ma.keys().chain(mb.keys()).copied().collect();
    keys.sort_unstable();
    keys.dedup();
    keys.into_iter()
        .filter(|k| {
            let (x, y) = (ma.get(k).copied().unwrap_or(0.0), mb.get(k).copied().unwrap_or(0.0));
            let most = x.max(y);
            most >= DIFF_MIN * cell && x.min(y) < DIFF_PART * most
        })
        .map(|(x, y)| {
            BBox::new(
                Point::new(x as f64 * cell, y as f64 * cell),
                Point::new((x + 1) as f64 * cell, (y + 1) as f64 * cell),
            )
        })
        .collect()
}

impl RecognizeDialog {
    fn choice(&self) -> Vec<Vec<bool>> {
        self.targets.iter().map(|t| t.make.clone()).collect()
    }

    fn version(&self) -> (u64, u64) {
        (self.outlines_version(), self.made_again)
    }

    fn outlines_version(&self) -> u64 {
        self.outlines.as_ref().map_or(0, |o| o.version)
    }

    /// The objects follow the limits of the fields: a thread makes them for
    /// limits that are new, one job at a time, and its result shows here.
    fn follow(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok(made) => {
                    let (limits, version) = (job.limits, job.version);
                    self.job = None;
                    if version == self.outlines_version() {
                        self.take_made(made, limits);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    // The job stopped with an error: the objects of before
                    // stay, with their limits.
                    self.job = None;
                    self.limits = self.shown_limits;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.job.is_some() || self.limits == self.shown_limits {
            return;
        }
        let limits = self.limits;
        let placed = self.outlines.as_ref().map(|o| o.placed.clone()).unwrap_or_default();
        let stitches: Vec<StitchDesign> = self.targets.iter().map(|t| t.s.clone()).collect();
        let task = MadeAgainTask {
            stitches,
            limits,
            placed,
            opts: self.opts.clone(),
        };
        let repaint = ctx.clone();
        match crate::background::start(task, &Go::default(), move || repaint.request_repaint()) {
            Ok(rx) => {
                self.job = Some(Job {
                    limits,
                    version: self.outlines_version(),
                    rx,
                })
            }
            Err(_) => self.limits = self.shown_limits,
        }
    }

    /// The objects of the limits `limits` show. An object of the same
    /// stitches keeps its choice.
    fn take_made(&mut self, all: Vec<MadeAgain>, limits: Limits) {
        for (t, new) in self.targets.iter_mut().zip(all) {
            let kept: HashMap<Vec<(usize, usize)>, bool> = t
                .made
                .iter()
                .zip(&t.make)
                .filter(|(m, _)| m.recognized())
                .map(|(m, make)| (stitches_key(m), *make))
                .collect();
            t.make = new
                .made
                .iter()
                .map(|m| m.recognized() && kept.get(&stitches_key(m)).copied().unwrap_or(true))
                .collect();
            t.base = new.base;
            t.made = new.made;
            t.from = new.from;
            t.sewn = new.sewn;
        }
        self.shown_limits = limits;
        self.made_again += 1;
        self.hovered = None;
    }

    /// The number of objects of each kind for the choice: running, satin,
    /// fill, stitches.
    pub fn kind_counts(&self) -> [usize; 4] {
        let mut out = [0; 4];
        for t in &self.targets {
            for (m, &make) in t.made.iter().zip(&t.make) {
                let c = if make { kind_color(&m.kind) } else { KEPT };
                let i = [RUN, SATIN, FILL].iter().position(|k| *k == c).unwrap_or(3);
                out[i] += 1;
            }
        }
        out
    }

    /// The box of the stitches of all targets.
    fn stitches_bbox(&self) -> Option<BBox> {
        BBox::from_points(self.targets.iter().flat_map(|t| {
            t.s.records
                .iter()
                .filter(|r| r.kind == StitchKind::Stitch)
                .map(|r| r.pos)
        }))
    }

    /// Opens the outlines `raw` of the file `file`: they go on the
    /// stitches by their sizes.
    pub fn set_outlines(&mut self, file: &str, raw: Vec<Outline>) {
        let t = match (part_outlines::outlines_bbox(&raw), self.stitches_bbox()) {
            (Some(o), Some(s)) => part_outlines::fit_by_size(o, s),
            _ => Transform::IDENTITY,
        };
        self.outlines = Some(Outlines {
            file: file.to_string(),
            raw,
            transform: t,
            placed: Vec::new(),
            aligning: None,
            version: 0,
        });
        self.place_outlines(t);
    }

    /// Puts the outlines on the stitches with `t` and makes the objects
    /// again; with no outlines, the objects of the stitches.
    pub fn place_outlines(&mut self, t: Transform) {
        let opts = self.opts.clone();
        let placed = match &mut self.outlines {
            Some(o) => {
                o.transform = t;
                o.version += 1;
                o.placed = part_outlines::split_areas(&part_outlines::transformed(&o.raw, &t));
                o.placed.clone()
            }
            None => Vec::new(),
        };
        for target in &mut self.targets {
            let new = with_placed(&target.s, std::mem::take(&mut target.base), &placed, &opts);
            target.make = new.made.iter().map(Made::recognized).collect();
            target.base = new.base;
            target.sewn = new.sewn;
            target.made = new.made;
            target.from = new.from;
        }
        self.pictures = None;
    }

    /// The outlines that became objects.
    pub fn used_outlines(&self) -> usize {
        let mut used: Vec<usize> = self
            .targets
            .iter()
            .flat_map(|t| t.from.iter().flatten().copied())
            .collect();
        used.sort_unstable();
        used.dedup();
        used.len()
    }

    /// A click at `p` (mm) to align by two points: an outline point and a
    /// needle point in turn, each snapped to the nearest one. After the
    /// fourth click the outlines move.
    pub fn align_click(&mut self, p: Point) {
        let needles: Vec<Point> = self
            .targets
            .iter()
            .flat_map(|t| {
                t.s.records
                    .iter()
                    .filter(|r| r.kind == StitchKind::Stitch)
                    .map(|r| r.pos)
            })
            .collect();
        let Some(o) = &mut self.outlines else { return };
        let Some(clicks) = &mut o.aligning else { return };
        let snap = |pts: &mut dyn Iterator<Item = Point>| {
            pts.map(|q| (q.distance(p), q))
                .filter(|x| x.0 <= SNAP_MM)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(p, |x| x.1)
        };
        let q = if clicks.len() % 2 == 0 {
            snap(&mut o.placed.iter().flat_map(|l| l.path.points().collect::<Vec<_>>()))
        } else {
            snap(&mut needles.into_iter())
        };
        clicks.push(q);
        if clicks.len() == 4 {
            let c = std::mem::take(clicks);
            o.aligning = None;
            if let Some(fit) = part_outlines::fit_two_points([c[0], c[2]], [c[1], c[3]]) {
                let t = o.transform.then(fit);
                self.place_outlines(t);
            }
        }
    }

    /// The stitches of the file and the stitches of the objects for the
    /// choice, with the colors of the kinds that they become.
    fn stitches(&self) -> (Vec<Colored>, Vec<Colored>) {
        let mut file = Vec::new();
        let mut objects = Vec::new();
        for t in &self.targets {
            for (k, m) in t.made.iter().enumerate() {
                let own = segments(&t.s, &m.records);
                if t.make[k] && m.recognized() {
                    let c = kind_color(&m.kind);
                    objects.extend(t.sewn[k].iter().map(|s| (*s, c)));
                    file.extend(own.iter().map(|s| (*s, c)));
                } else {
                    objects.extend(own.iter().map(|s| (*s, KEPT)));
                    file.extend(own.iter().map(|s| (*s, KEPT)));
                }
            }
        }
        (file, objects)
    }

    /// The stitch counts: in the file, and of the objects for the choice.
    pub fn counts(&self) -> (usize, usize) {
        let mut file = 0;
        let mut objects = 0;
        for t in &self.targets {
            for (k, m) in t.made.iter().enumerate() {
                file += m.stitch_count();
                objects += if t.make[k] && m.recognized() {
                    t.sewn[k].len()
                } else {
                    m.stitch_count()
                };
            }
        }
        (file, objects)
    }

    /// Makes the pictures for the choice.
    fn pictures(&self, ctx: &egui::Context) -> Option<Pictures> {
        let (file, objects) = self.stitches();
        let bbox = BBox::from_points(file.iter().chain(objects.iter()).flat_map(|((a, b), _)| [*a, *b]))?.expand(1.0);
        let ppp = f64::from(ctx.pixels_per_point());
        let points_per_mm = (f64::from(PICTURE.x) / bbox.width()).min(f64::from(PICTURE.y) / bbox.height());
        let px_per_mm = points_per_mm * ppp;
        let thread_mm = (1.0 / px_per_mm).max(0.15);
        let seg = |(a, b): (Point, Point), color: Rgb| Segment {
            a,
            b,
            color,
            kind: SegmentKind::Stitch,
            ..Default::default()
        };
        let texture = |name: &str, segs: Vec<Segment>| {
            let pic = emb_render::raster::picture_at(&segs, &[], bbox, px_per_mm, thread_mm, Some(BACKGROUND));
            let img = egui::ColorImage::from_rgba_unmultiplied([pic.width as usize, pic.height as usize], &pic.rgba);
            ctx.load_texture(name, img, egui::TextureOptions::LINEAR)
        };
        let cell_mm = DIFF_CELL_MM.max(bbox.width().max(bbox.height()) / DIFF_CELLS);
        let file_segs: Vec<(Point, Point)> = file.iter().map(|(s, _)| *s).collect();
        let object_segs: Vec<(Point, Point)> = objects.iter().map(|(s, _)| *s).collect();
        let differ = differ(&file_segs, &object_segs, cell_mm);
        Some(Pictures {
            choice: self.choice(),
            version: self.version(),
            file: texture("recognize-file", file.into_iter().map(|(s, c)| seg(s, c)).collect()),
            objects: texture(
                "recognize-objects",
                objects.into_iter().map(|(s, c)| seg(s, c)).collect(),
            ),
            bbox,
            differ,
            cell_mm,
        })
    }
}

impl AppState {
    /// Recognize Objects: opens the window for the selected stitch objects.
    pub fn open_recognize_objects(&mut self) {
        let ids: Vec<ObjectId> = self.sel();
        if self.refuse_linked(&ids) {
            return;
        }
        let opts = self.plan_options();
        let limits = self.settings.recognize_limits.in_range();
        let design = self.doc.design();
        let task = RecognizeTask {
            kinds: ids
                .iter()
                .filter_map(|id| design.object(*id))
                .filter(|o| matches!(o.kind, ObjectKind::Stitches { .. }))
                .map(|o| (o.id, o.kind.clone()))
                .collect(),
            limits,
            opts: opts.clone(),
        };
        crate::web::ask(self, "Recognize Objects", task, move |st, all| {
            st.show_recognized(all, limits, opts)
        });
    }

    /// Opens the Recognize Objects window on `all`.
    fn show_recognized(&mut self, all: Vec<Recognized>, limits: Limits, opts: PlanOptions) {
        let targets: Vec<Target> = all
            .into_iter()
            .map(|(id, s, made, sewn)| Target {
                id,
                make: made.iter().map(Made::recognized).collect(),
                s,
                from: vec![None; made.len()],
                base: made.clone(),
                made,
                sewn,
            })
            .collect();
        if targets.is_empty() {
            self.message = tr("Select stitch objects (from a machine file or a photo stitch) first.").into();
            return;
        }
        self.recognize_dialog = Some(RecognizeDialog {
            targets,
            pictures: None,
            hovered: None,
            outlines: None,
            opts,
            limits,
            shown_limits: limits,
            job: None,
            unfold: Some(limits != Limits::default()),
            made_again: 0,
        });
    }

    /// Asks for a vector file with the outlines of the design and puts them
    /// in the Recognize Objects window.
    fn open_outlines_dialog(&mut self, d: &mut RecognizeDialog) {
        let dialog = crate::dialog::FileDialog::new()
            .set_title(tr("Outlines of the design"))
            .add_filter(
                tr("Vector artwork (SVG, PDF, AI, EPS, DXF, EMF, WMF, PLT, CGM)"),
                &emb_formats::artwork::ARTWORK_EXTENSIONS,
            )
            .set_directory(self.dialog_dir());
        if crate::web::ON {
            // The file comes in a later frame, when the window is in its
            // place again.
            crate::dialog::open_then(dialog, self, |st, p| {
                if let Some(mut d) = st.recognize_dialog.take() {
                    st.open_outlines(&mut d, &p);
                    st.recognize_dialog = Some(d);
                }
            });
        } else if let Some(p) = dialog.pick_file() {
            self.open_outlines(d, &p);
        }
    }

    /// Puts the outlines of the vector file `p` in the Recognize Objects
    /// window `d`.
    fn open_outlines(&mut self, d: &mut RecognizeDialog, p: &std::path::Path) {
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let read = emb_geom::fs::read(p)
            .map_err(|e| e.to_string())
            .and_then(|b| emb_formats::artwork::import_artwork(&ext, &b, true).map_err(|e| e.to_string()));
        match read.map(|i| outlines_of(&i)) {
            Ok(o) if !o.is_empty() => {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                d.set_outlines(&name, o);
            }
            Ok(_) => self.message = tr("The file has no filled or stroked shapes.").into(),
            Err(e) => self.message = fill("Cannot read {}: {}", &[&(p.display()), &e]),
        }
    }

    /// Accept: each stitch object becomes its objects, as one undo step.
    pub fn accept_recognized(&mut self, d: RecognizeDialog) {
        // The window is not modal: an object that moved or changed since it
        // opened would come back at its old place.
        let same = |t: &Target| {
            let now = self.doc.design().object(t.id);
            now.is_some_and(|o| stitch_design_of(&o.kind).is_some_and(|s| s == t.s))
        };
        if !d.targets.iter().all(same) {
            self.message =
                tr("The stitch objects changed while the window was open. Open Recognize Objects again.").into();
            return;
        }
        if self.settings.recognize_limits != d.shown_limits {
            let mut s = self.settings.clone();
            s.recognize_limits = d.shown_limits;
            self.set_settings(s);
        }
        let work: Vec<(ObjectId, Vec<ObjectKind>)> = d.targets.iter().map(|t| (t.id, kinds_of(t))).collect();
        let recognized = work
            .iter()
            .flat_map(|(_, ks)| ks)
            .filter(|k| !matches!(k, ObjectKind::Stitches { .. }))
            .count();
        let new = self.doc.edit(tr("Recognize Objects"), |dd| {
            work.into_iter()
                .flat_map(|(id, ks)| replace_locked(dd, id, ks))
                .collect::<Vec<_>>()
        });
        self.message = fill(
            "{} objects made from the stitches: {} with a stitch type, {} stitch objects.",
            &[&new.len(), &recognized, &(new.len().saturating_sub(recognized))],
        );
        self.selection.set_all(new);
    }
}

/// All stitch objects of `d` become their objects (Options: Recognize
/// objects when a machine file opens), with the limits `lim`. The numbers of
/// objects made and of objects with a stitch type.
pub(crate) fn recognize_all(d: &mut Design, lim: &Limits) -> (usize, usize) {
    let ids: Vec<ObjectId> = d
        .objects()
        .iter()
        .filter(|o| matches!(o.kind, ObjectKind::Stitches { .. }))
        .map(|o| o.id)
        .collect();
    let (mut made, mut recognized) = (0, 0);
    for id in ids {
        let Some((s, m)) = d.object(id).and_then(|o| recognize_with(&o.kind, lim)) else {
            continue;
        };
        let t = Target {
            id,
            make: m.iter().map(Made::recognized).collect(),
            s,
            from: vec![None; m.len()],
            base: Vec::new(),
            made: m,
            sewn: Vec::new(),
        };
        let kinds = kinds_of(&t);
        recognized += kinds
            .iter()
            .filter(|k| !matches!(k, ObjectKind::Stitches { .. }))
            .count();
        made += kinds.len();
        replace_locked(d, id, kinds);
    }
    (made, recognized)
}

/// Puts the objects `kinds` in the place of the stitch object `id`
/// (`actions::replace_with`). The objects get Tie-In and Tie-Off: the
/// lock stitches of the file are not in their stitches (a stitch type
/// makes the stitches again, and the stitches that stay are cut from
/// their chains), so the stitch plan locks them (P22 Milestone 5, ADR
/// 0172). An object that stays as it was keeps its functions.
fn replace_locked(d: &mut Design, id: ObjectId, kinds: Vec<ObjectKind>) -> Vec<ObjectId> {
    let same = kinds.len() == 1 && d.object(id).is_some_and(|o| o.kind == kinds[0]);
    let new = crate::actions::replace_with(d, id, kinds);
    if !same {
        for x in &new {
            if let Some(o) = d.object_mut(*x) {
                o.functions.tie_in = true;
                o.functions.tie_off = true;
            }
        }
    }
    new
}

/// The outlines of a vector file: its shapes with a fill are areas, the
/// others lines.
pub fn outlines_of(read: &emb_formats::svg::SvgImport) -> Vec<Outline> {
    read.objects
        .iter()
        .filter_map(|o| match &o.kind {
            ObjectKind::Vector { path, style } => Some(Outline {
                path: path.clone(),
                filled: style.fill.is_some(),
                width_mm: style.stroke_mm,
                name: o.name.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// The rectangle of the picture of `bbox` in `rect` (fitted, centered), and
/// the map from mm to it.
fn fitted(rect: Rect, bbox: BBox) -> (Rect, impl Fn(Point) -> Pos2) {
    let s = (f64::from(rect.width()) / bbox.width()).min(f64::from(rect.height()) / bbox.height());
    let size = Vec2::new((bbox.width() * s) as f32, (bbox.height() * s) as f32);
    let inner = Rect::from_center_size(rect.center(), size);
    let min = bbox.min;
    let to = move |p: Point| inner.min + Vec2::new(((p.x - min.x) * s) as f32, ((p.y - min.y) * s) as f32);
    (inner, to)
}

/// The limits of the user, in a part that folds (`unfold`: open or closed
/// in this frame).
fn limits_part(ui: &mut egui::Ui, l: &mut Limits, unfold: Option<bool>) {
    let standard = Limits::default();
    let width = ui.available_width();
    egui::CollapsingHeader::new(tr("Limits"))
        .id_salt("recognize limits")
        .open(unfold)
        .show(ui, |ui| {
            // (On a phone the indent of the part needs its room.)
            let phone = crate::kit::on_phone(ui.ctx());
            if !phone {
                ui.set_max_width(width);
            }
            ui.weak(tr(
                "Set where a satin, a fill or a line ends. The picture and the list follow.",
            ));
            // A length of 0 is no limit.
            let or_none = |ui: &mut egui::Ui, v: &mut f64, top: f64, speed: f64, help: &str| {
                crate::kit::row(ui, |ui| {
                    ui.add(crate::workspace::drag(v).range(0.0..=top).speed(speed).max_decimals(2).length())
                        .on_hover_text(help);
                    if *v <= 0.0 {
                        ui.weak(tr("no limit"));
                    }
                });
            };
            egui::Grid::new("recognize limits")
                .num_columns(4)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(tr("Widest satin"));
                    or_none(
                        ui,
                        &mut l.satin_max_mm,
                        Limits::SATIN_TOP_MM,
                        0.1,
                        tr("A wider column becomes a fill. If its stitches turn, it stays stitches. 0: no limit."),
                    );
                    if phone {
                        ui.end_row();
                    }
                    ui.label(tr("Longest stitch"));
                    ui.add(
                        crate::workspace::drag(&mut l.stitch_max_mm)
                            .range(Limits::STITCH_RANGE_MM.0..=Limits::STITCH_RANGE_MM.1)
                            .speed(0.1)
                            .max_decimals(2)
                            .length(),
                    )
                    .on_hover_text(tr(
                        "A longer stitch is a move from one part to the next, not a stitch of a satin or a line.",
                    ));
                    ui.end_row();
                    ui.label(tr("Closest fill rows"));
                    or_none(
                        ui,
                        &mut l.rows_min_mm,
                        Limits::ROWS_TOP_MM,
                        0.02,
                        tr("Rows nearer together than this stay stitches. 0: no limit."),
                    );
                    if phone {
                        ui.end_row();
                    }
                    ui.label(tr("Widest fill rows"));
                    or_none(
                        ui,
                        &mut l.rows_max_mm,
                        Limits::ROWS_TOP_MM,
                        0.02,
                        tr("Rows farther apart than this become a line, not a fill. 0: no limit."),
                    );
                    ui.end_row();
                    ui.label(tr("Row angle"));
                    ui.add(
                        crate::workspace::drag(&mut l.row_angle_deg)
                            .range(Limits::ANGLE_RANGE_DEG.0..=Limits::ANGLE_RANGE_DEG.1)
                            .speed(0.2)
                            .max_decimals(1)
                            .suffix("°"),
                    )
                    .on_hover_text(tr(
                        "How far the rows of a fill can turn from their mean angle. A small value is strict: fewer fills, more satins.",
                    ));
                    if phone {
                        ui.end_row();
                    }
                    ui.label(tr("Shortest line"));
                    or_none(
                        ui,
                        &mut l.run_min_mm,
                        Limits::RUN_TOP_MM,
                        0.1,
                        tr("A shorter line stays stitches. 0: no limit."),
                    );
                    ui.end_row();
                    ui.label(tr("Fewest stitches"));
                    ui.add(
                        crate::workspace::drag(&mut l.min_stitches)
                            .range(0..=Limits::STITCHES_TOP)
                            .speed(0.2),
                    )
                    .on_hover_text(tr("A part of fewer stitches does not become an object: it stays stitches."));
                    ui.end_row();
                });
            if ui
                .add_enabled(*l != standard, egui::Button::new(tr("Standard Values")))
                .on_hover_text(tr("Set all limits back to the values that the program uses."))
                .clicked()
            {
                *l = standard;
            }
        });
}

/// The Recognize Objects window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut d) = st.recognize_dialog.take() else {
        return;
    };
    d.follow(ctx);
    let busy = d.job.is_some();
    let choice = d.choice();
    if d.pictures
        .as_ref()
        .is_none_or(|p| p.choice != choice || p.version != d.version())
    {
        d.pictures = d.pictures(ctx);
    }
    let mut open = true;
    let (mut accept, mut cancel, mut open_outlines) = (false, false, false);
    let mut click: Option<Point> = None;
    let (file_count, object_count) = d.counts();
    crate::dock::docked(
        crate::kit::Window::new(tr("Recognize Objects")).id(egui::Id::new("Recognize Objects")),
        ctx,
        egui::Id::new("Recognize Objects"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .show(ctx, |ui| {
        // The outlines: open, fit, align by two points.
        ui.horizontal_wrapped(|ui| {
            open_outlines = ui
                .button(tr("Outlines…"))
                .on_hover_text(tr(
                    "Open the outlines of the same design (SVG, PDF, AI, EPS, EMF or WMF). Each outline takes the \
                     kind and the settings of the stitches inside it.",
                ))
                .clicked();
            let used = d.used_outlines();
            let (mut fit, mut remove) = (false, false);
            if let Some(o) = &mut d.outlines {
                ui.label(fill(
                    "{}: {} outlines, {} made objects.",
                    &[&o.file, &o.placed.len(), &used],
                ));
                fit = ui
                    .button(tr("Fit by Size"))
                    .on_hover_text(tr("Put the outlines on the stitches by their sizes."))
                    .clicked();
                let mut two = o.aligning.is_some();
                if ui
                    .toggle_value(&mut two, tr("Align by Two Points"))
                    .on_hover_text(tr(
                        "Click a point of the outlines, then the same point of the stitches; then a second pair.",
                    ))
                    .changed()
                {
                    o.aligning = two.then(Vec::new);
                }
                remove = ui.button(tr("Remove Outlines")).clicked();
            }
            if fit && let Some(o) = &d.outlines {
                let (name, raw) = (o.file.clone(), o.raw.clone());
                d.set_outlines(&name, raw);
            } else if remove {
                d.outlines = None;
                d.place_outlines(Transform::IDENTITY);
            }
        });
        if let Some(clicks) = d.outlines.as_ref().and_then(|o| o.aligning.as_ref()) {
            ui.label(match clicks.len() {
                0 => tr("Click a point of the outlines."),
                1 => tr("Click the same point of the stitches."),
                2 => tr("Click a second point of the outlines."),
                _ => tr("Click the same point of the stitches."),
            });
        }
        if let Some(p) = &d.pictures {
            // On a phone the two pictures are one under the other.
            let phone = crate::kit::on_phone(ctx);
            let picture = if phone {
                Vec2::new(ui.available_width().min(PICTURE.x), 150.0)
            } else {
                PICTURE
            };
            crate::workspace::side_by_side(ui, |ui| {
                for (title, tex, objects) in [(tr("File"), &p.file, false), (tr("Objects"), &p.objects, true)] {
                    ui.vertical(|ui| {
                        ui.strong(title);
                        let sense = if objects { Sense::hover() } else { Sense::click() };
                        let (rect, response) = ui.allocate_exact_size(picture, sense);
                        let (inner, to) = fitted(rect, p.bbox);
                        let painter = ui.painter_at(rect);
                        // A click on the file picture aligns by two points.
                        if !objects
                            && response.clicked()
                            && let Some(pos) = response.interact_pointer_pos()
                        {
                            let s = f64::from(inner.width()) / p.bbox.width();
                            click = Some(Point::new(
                                p.bbox.min.x + f64::from(pos.x - inner.min.x) / s,
                                p.bbox.min.y + f64::from(pos.y - inner.min.y) / s,
                            ));
                        }
                        painter.image(
                            tex.id(),
                            inner,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        for c in &p.differ {
                            painter.rect_filled(Rect::from_two_pos(to(c.min), to(c.max)), 0.0, DIFFER);
                        }
                        // The outlines on the stitches of the file.
                        if !objects && let Some(o) = &d.outlines {
                            let used: Vec<usize> = d
                                .targets
                                .iter()
                                .flat_map(|t| t.from.iter().flatten().copied())
                                .collect();
                            for (j, l) in o.placed.iter().enumerate() {
                                let color = if used.contains(&j) { OUTLINE_USED } else { OUTLINE_OTHER };
                                for pl in l.path.flatten(0.2) {
                                    let mut pts: Vec<Pos2> = pl.points.iter().map(|q| to(*q)).collect();
                                    if (pl.closed || l.filled)
                                        && let Some(&f) = pts.first()
                                    {
                                        pts.push(f);
                                    }
                                    painter.add(egui::Shape::line(pts, Stroke::new(1.2, color)));
                                }
                            }
                            for (k, q) in o.aligning.iter().flatten().enumerate() {
                                let c = if k % 2 == 0 { OUTLINE_USED } else { Color32::BLACK };
                                painter.circle_stroke(to(*q), 5.0, Stroke::new(2.0, c));
                            }
                        }
                        // The object of the row under the pointer.
                        if objects && let Some((ti, mi)) = d.hovered {
                            let kind = &d.targets[ti].made[mi].kind;
                            for path in kind.paths() {
                                for pl in path.flatten(0.1) {
                                    let mut pts: Vec<Pos2> = pl.points.iter().map(|q| to(*q)).collect();
                                    if pl.closed
                                        && let Some(&f) = pts.first()
                                    {
                                        pts.push(f);
                                    }
                                    painter.add(egui::Shape::line(pts, Stroke::new(2.0, Color32::BLACK)));
                                }
                            }
                        }
                    });
                }
            });
            let area = p.differ.len() as f64 * p.cell_mm * p.cell_mm;
            ui.label(fill(
                "Stitches: {} in the file, {} as objects. Places that differ (red): {}.",
                &[
                    &file_count,
                    &object_count,
                    &crate::workspace::units().fmt_area_dec(area, 0),
                ],
            ));
        }
        // The kinds, with the number of objects of each.
        let kinds = d.kind_counts();
        ui.horizontal_wrapped(|ui| {
            for ((c, text), n) in [
                (RUN, tr("Running")),
                (SATIN, tr("Satin")),
                (FILL, tr("Fill")),
                (KEPT, tr("Stitches")),
            ]
            .into_iter()
            .zip(kinds)
            {
                let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 10.0), Sense::hover());
                ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c.0, c.1, c.2));
                ui.label(format!("{text}: {n}"));
            }
            if busy {
                ui.spinner();
            }
        });
        let unfold = d.unfold.take();
        limits_part(ui, &mut d.limits, unfold);
        ui.separator();
        let mut hovered = None;
        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
            let grid = egui::Grid::new("recognize objects list")
                .num_columns(3)
                .striped(true)
                .spacing([12.0, 4.0]);
            crate::kit::form(ui, grid, |ui| {
                for (ti, t) in d.targets.iter_mut().enumerate() {
                    for mi in 0..t.made.len() {
                        let m = &t.made[mi];
                        let name = if t.from[mi].is_some() {
                            fill("{} (outline)", &[&tr(m.kind.type_name())])
                        } else {
                            tr(m.kind.type_name()).to_string()
                        };
                        let first = if m.recognized() {
                            ui.checkbox(&mut t.make[mi], name)
                                .on_hover_text(tr("Make this object. Clear the box to keep its stitches as they are."))
                        } else {
                            ui.label(name)
                                .on_hover_text(tr("The program does not recognize these stitches: they stay stitches."))
                        };
                        let about = crate::sequence_panel::kind_detail(&m.kind);
                        let now = if t.make[mi] && m.recognized() {
                            t.sewn[mi].len()
                        } else {
                            m.stitch_count()
                        };
                        let counts = fill("{} → {} stitches", &[&m.stitch_count(), &now]);
                        let (detail, count) = if crate::kit::on_phone(ui.ctx()) {
                            // One line under the name.
                            let line = |ui: &mut egui::Ui| {
                                ui.add_space(24.0);
                                ui.weak(format!("{about} · {counts}"))
                            };
                            let r = ui.horizontal_wrapped(line).inner;
                            (r.clone(), r)
                        } else {
                            (ui.label(about), ui.label(counts))
                        };
                        if first.hovered() || detail.hovered() || count.hovered() {
                            hovered = Some((ti, mi));
                        }
                        ui.end_row();
                    }
                }
            });
        });
        d.hovered = hovered;
        ui.separator();
        crate::kit::row(ui, |ui| {
            accept = crate::kit::main_button(ui, !busy, tr("Make Objects"))
                .on_hover_text(tr("Make the objects (one undo step)."))
                .clicked();
            if ui.button(tr("Recognize All")).clicked() {
                for t in &mut d.targets {
                    t.make = t.made.iter().map(Made::recognized).collect();
                }
            }
            if ui.button(tr("Keep All as Stitches")).clicked() {
                for t in &mut d.targets {
                    t.make.iter_mut().for_each(|m| *m = false);
                }
            }
            cancel = crate::kit::button(ui, tr("Cancel")).clicked();
        });
    });
    if let Some(p) = click {
        d.align_click(p);
    }
    if open_outlines {
        st.open_outlines_dialog(&mut d);
    }
    // A value typed just before the click: its result has not been shown.
    if accept && d.limits == d.shown_limits {
        st.accept_recognized(d);
    } else if !(cancel || !open) {
        st.recognize_dialog = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Harness;

    /// A design with one stitch object: the stitches of the sample design.
    fn stitch_harness() -> (Harness, ObjectId) {
        let mut h = Harness::new();
        let plan = h.st.plan_view().plan.clone();
        let d = emb_model::design_from_stitches(&plan.stitches, "sample");
        h.st.doc = emb_model::Document::new(d);
        let id = h.st.doc.design().objects()[0].id;
        (h, id)
    }

    /// The object menu has Recognize Objects for a stitch object, and not
    /// for an object that it cannot change (the owner's request of
    /// 2026-12-09).
    #[test]
    fn the_object_menu_has_recognize_objects_for_stitch_objects() {
        use egui::PointerButton;
        let (mut h, id) = stitch_harness();
        let path =
            h.st.doc
                .design()
                .object(id)
                .unwrap()
                .kind
                .paths()
                .next()
                .unwrap()
                .clone();
        let pts: Vec<Point> = path.flatten(0.1).into_iter().flat_map(|l| l.points).collect();
        let on = pts[pts.len() / 2];
        h.st.zoom_to = Some(BBox::new(on - Point::new(15.0, 15.0), on + Point::new(15.0, 15.0)));
        h.frame(vec![]);
        assert!(
            h.widget("Recognize Objects").is_none(),
            "not on the ribbon tab that shows"
        );
        let at = h.screen(on);
        h.click(PointerButton::Secondary, at);
        assert_eq!(h.st.selection.single(), Some(id));
        let item = h
            .widget("Recognize Objects")
            .expect("Recognize Objects in the object menu");
        h.click(PointerButton::Primary, item.center());
        assert!(h.st.recognize_dialog.is_some(), "the window opens");
        // An object of a stitch type: no such item.
        let mut h = Harness::new();
        let o = h.st.doc.design().objects()[0].clone();
        let on = h.center_of(o.id);
        h.st.zoom_to = Some(BBox::new(on - Point::new(30.0, 30.0), on + Point::new(30.0, 30.0)));
        h.frame(vec![]);
        let at = h.screen(on);
        h.click(PointerButton::Secondary, at);
        assert_eq!(h.st.selection.single(), Some(o.id), "a {}", o.kind.type_name());
        assert!(h.widget("Rotate and Mirror").is_some(), "the menu is open");
        assert!(
            h.widget("Recognize Objects").is_none(),
            "no Recognize Objects for a {}",
            o.kind.type_name()
        );
    }

    #[test]
    fn recognize_objects_makes_the_objects_in_one_undo_step() {
        let (mut h, id) = stitch_harness();
        h.st.selection.set(id);
        h.st.run(crate::ribbon::Cmd::RecognizeObjects, &egui::Context::default());
        let d = h.st.recognize_dialog.take().expect("the window");
        let (file, objects) = d.counts();
        assert!(file > 0 && objects > 0);
        // The sample design has a fill, a satin and a run in one color: the
        // first color block becomes objects with stitch types.
        let kinds: Vec<&str> = d.targets[0].made.iter().map(|m| m.kind.type_name()).collect();
        assert!(kinds.iter().any(|k| *k != "Stitches"), "{kinds:?}");
        let before = h.st.doc.undo_len();
        let old: Vec<ObjectId> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        h.st.accept_recognized(d);
        assert_eq!(h.st.doc.undo_len(), before + 1);
        assert_eq!(h.st.doc.undo_label(), Some("Recognize Objects"));
        assert!(h.st.doc.design().object(id).is_none());
        assert!(
            h.st.doc
                .design()
                .objects()
                .iter()
                .any(|o| !matches!(o.kind, ObjectKind::Stitches { .. }))
        );
        // The made objects lock their starts and ends (ADR 0172): the lock
        // stitches of the file are not in their stitches.
        assert!(
            h.st.doc
                .design()
                .objects()
                .iter()
                .filter(|o| !old.contains(&o.id))
                .all(|o| o.functions.tie_in && o.functions.tie_off)
        );
    }

    #[test]
    fn kept_objects_stay_stitches_and_the_window_draws() {
        let (mut h, id) = stitch_harness();
        h.st.selection.set(id);
        h.st.open_recognize_objects();
        let mut d = h.st.recognize_dialog.take().expect("the window");
        // The stitches of the file have the color of the kind that they
        // become (P24 Milestone 5), and the gray of stitches where they stay.
        let kinds = |d: &RecognizeDialog| {
            let (file, _) = d.stitches();
            let mut c: Vec<Rgb> = file.iter().map(|(_, c)| *c).collect();
            c.sort_by_key(|c| (c.0, c.1, c.2));
            c.dedup();
            c
        };
        assert!(
            kinds(&d).iter().any(|c| [RUN, SATIN, FILL].contains(c)),
            "{:?}",
            kinds(&d)
        );
        for t in &mut d.targets {
            t.make.iter_mut().for_each(|m| *m = false);
        }
        assert_eq!(kinds(&d), vec![KEPT]);
        // Kept all: the counts are the counts of the file, and nothing
        // differs.
        let (file, objects) = d.counts();
        assert_eq!(file, objects);
        let ctx = egui::Context::default();
        let p = d.pictures(&ctx).expect("pictures");
        assert!(p.differ.is_empty(), "{}", p.differ.len());
        let n = h.st.doc.design().objects().len();
        let functions: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.functions).collect();
        h.st.accept_recognized(d);
        // One stitch object for each stitch object: the same needle points
        // and functions.
        assert_eq!(h.st.doc.design().objects().len(), n);
        let after: Vec<_> = h.st.doc.design().objects().iter().map(|o| o.functions).collect();
        assert_eq!(after, functions);
        // The window draws.
        let (mut h, id) = stitch_harness();
        h.st.selection.set(id);
        h.st.open_recognize_objects();
        h.frame(Vec::new());
        assert!(h.st.recognize_dialog.is_some());
    }

    #[test]
    fn outlines_give_the_objects_their_shapes_and_two_points_align_them() {
        let mut h = Harness::new();
        // The outlines of the sample design, as Export Outlines writes them.
        let svg = emb_render::svg::outlines(h.st.doc.design()).expect("outlines");
        let outlines = outlines_of(&emb_formats::svg::import_svg_vectors(svg.as_bytes()).unwrap());
        assert!(!outlines.is_empty());
        let plan = h.st.plan_view().plan.clone();
        h.st.doc = emb_model::Document::new(emb_model::design_from_stitches(&plan.stitches, "sample"));
        let ids: Vec<ObjectId> = h.st.doc.design().objects().iter().map(|o| o.id).collect();
        h.st.selection.set_all(ids);
        h.st.open_recognize_objects();
        let mut d = h.st.recognize_dialog.take().expect("the window");
        d.set_outlines("sample.svg", outlines);
        let used = d.used_outlines();
        assert!(used > 0, "the outlines become objects");
        assert!(d.targets.iter().any(|t| t.from.iter().any(Option::is_some)));
        // Moved 6 mm off, fewer outlines fit; two points put them back.
        let o = d.outlines.as_ref().unwrap();
        let (t0, placed) = (o.transform, o.placed.clone());
        d.place_outlines(t0.then(Transform::translate(6.0, 4.0)));
        assert!(d.used_outlines() < used, "{} {used}", d.used_outlines());
        let corners = BBox::from_points(placed.iter().flat_map(|l| l.path.points().collect::<Vec<_>>())).unwrap();
        let shifted = |p: Point| p + Point::new(6.0, 4.0);
        // An outline point, then the same point of the stitches, two times.
        let a = placed
            .iter()
            .flat_map(|l| l.path.points().collect::<Vec<_>>())
            .min_by(|x, y| x.distance(corners.min).total_cmp(&y.distance(corners.min)))
            .unwrap();
        let b = placed
            .iter()
            .flat_map(|l| l.path.points().collect::<Vec<_>>())
            .min_by(|x, y| x.distance(corners.max).total_cmp(&y.distance(corners.max)))
            .unwrap();
        d.outlines.as_mut().unwrap().aligning = Some(Vec::new());
        for p in [shifted(a), a, shifted(b), b] {
            d.align_click(p);
        }
        assert!(d.outlines.as_ref().unwrap().aligning.is_none());
        assert!(d.used_outlines() + 1 >= used, "{} {used}", d.used_outlines());
        // The window draws with the outlines, and Accept makes the objects.
        let before = h.st.doc.undo_len();
        h.st.accept_recognized(d);
        assert_eq!(h.st.doc.undo_len(), before + 1);
        assert!(
            h.st.doc
                .design()
                .objects()
                .iter()
                .any(|o| matches!(o.kind, ObjectKind::Fill { .. } | ObjectKind::Satin { .. }))
        );
    }

    #[test]
    fn open_can_recognize_the_objects_at_once() {
        let (h, _) = stitch_harness();
        let mut d = h.st.doc.design().clone();
        let stitches = d.objects().len();
        let (made, recognized) = recognize_all(&mut d, &Limits::default());
        assert!(recognized > 0 && made >= stitches);
        assert_eq!(d.objects().len(), made);
    }

    /// Other limits make the objects again on a thread; the choice stays for
    /// an object of the same stitches, the standard limits give the first
    /// objects, and Make Objects keeps the limits (P33 Milestone 3).
    #[test]
    fn the_limits_make_the_objects_again() {
        let (mut h, _) = stitch_harness();
        h.st.select_all();
        h.st.open_recognize_objects();
        let mut d = h.st.recognize_dialog.take().expect("the window");
        let first: Vec<Vec<Made>> = d.targets.iter().map(|t| t.made.clone()).collect();
        let all: usize = d.kind_counts().iter().sum();
        assert!(d.kind_counts()[..3].iter().sum::<usize>() > 0);
        // The user keeps one object as stitches.
        let (ti, mi) = d
            .targets
            .iter()
            .enumerate()
            .find_map(|(ti, t)| t.made.iter().position(Made::recognized).map(|mi| (ti, mi)))
            .unwrap();
        d.targets[ti].make[mi] = false;
        let ctx = egui::Context::default();
        let wait = |d: &mut RecognizeDialog| {
            d.follow(&ctx);
            for _ in 0..3000 {
                if d.job.is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
                d.follow(&ctx);
            }
            assert_eq!(d.limits, d.shown_limits);
        };
        let version = d.version();
        d.limits.min_stitches = Limits::STITCHES_TOP;
        d.limits.stitch_max_mm = 12.0;
        wait(&mut d);
        assert_ne!(d.version(), version, "new pictures");
        assert!(d.kind_counts()[..3].iter().sum::<usize>() < all);
        d.limits = Limits::default();
        wait(&mut d);
        let again: Vec<Vec<Made>> = d.targets.iter().map(|t| t.made.clone()).collect();
        assert_eq!(again, first);
        // One change that keeps the object keeps the choice.
        d.targets[ti].make[mi] = false;
        d.limits.run_min_mm = 0.1;
        wait(&mut d);
        assert!(!d.targets[ti].make[mi]);
        h.st.recognize_dialog = Some(d);
        h.frame(Vec::new());
        let d = h.st.recognize_dialog.take().expect("the window");
        h.st.accept_recognized(d);
        assert_eq!(h.st.settings.recognize_limits.run_min_mm, 0.1);
        // The settings file has the limits only when they are not standard.
        let text = serde_json::to_string(&h.st.settings).unwrap();
        assert!(text.contains("recognize_limits"));
        let back: crate::workspace::Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.recognize_limits, h.st.settings.recognize_limits);
        assert!(
            !serde_json::to_string(&crate::workspace::Settings::default())
                .unwrap()
                .contains("recognize_limits")
        );
    }
}
