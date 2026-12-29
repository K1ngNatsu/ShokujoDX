//! Picture to design: a wizard that turns a picture into embroidery step
//! by step (P6 Milestones 7 and 8; owner requests of 2026-10-23; ADR 0029,
//! ADR 0030).
//!
//! 1. Picture: the picture (the backdrop), and what to make: color areas
//!    (a logo, a drawing) or a photo stitch (a portrait, a photo).
//! 2. Background: cut out the subject (a box round it, then marks to keep
//!    or remove parts), click colors to remove them, remove the edge color,
//!    paint with the erase and restore brushes, or erase large parts with a
//!    box or a lasso; shrink the edge, clean up small bits. The preview
//!    zooms (scroll) and pans (right or middle drag).
//! 3. Color areas: Simplify (design width, detail as pixels, colors,
//!    specks, noise), Colors (keep, leave out, merge), Stitches (stitch type
//!    and sew order). Photo stitch: Photo (style, size, rows, contrast).
//! 4. Finish: a picture of the stitches; Finish adds the objects in one
//!    undo step.
//!
//! Each step shows its result on the right. The work is in
//! `emb_art::background`, `emb_art::smart` and `emb_art::photo`; the wizard
//! keeps the results of each step, so a change makes only the later steps
//! again.

use crate::workspace::Length;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use eframe::egui::{
    self, Color32, ColorImage, PointerButton, Rect, Sense, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use emb_art::RgbaImage;
use emb_art::background::{self, ShapeAction};
use emb_art::cross::{CrossColor, CrossSpec};
use emb_art::cutout::{self, Mark};
use emb_art::photo::{self, PhotoSpec, PhotoStyle};
use emb_art::reduce::{Reduced, match_threads};
use emb_art::smart::{self, ColorChoice, SimplifySpec, SmartObject, SmartSpec, SmartStitch};
use emb_geom::{Point, Transform};
use emb_model::cross::CrossStitch;
use emb_model::{
    CurrentProperties, Design, Lab, ObjectId, ObjectKind, Rgb, StitchKind, ThreadChart, colorway::chart_look,
};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::background::{Go, Task};
use crate::canvas::color32;
use crate::dock::FitScreen;
use crate::i18n::tr;

/// The stitch picture of the Finish step is about this many pixels wide.
const RESULT_PX: f64 = 700.0;
/// The most pixels of a picture of the stitches.
const RESULT_MAX_PIXELS: f64 = 4.0e6;
/// Undo steps of the Background step (each keeps a copy of the picture).
const HISTORY_MAX: usize = 40;
/// The most colors of the Simplify step.
const MAX_COLORS: usize = 16;
/// Checks of the Finish step (P12 Milestone 2): more trims than this in
/// the design are slow to sew.
const MANY_TRIMS: usize = 30;
/// For many trims, the Finish step offers to remove the small areas (under
/// **Small areas under**) if there are at least this many (ADR 0199).
const SMALL_AREAS: usize = 10;
/// An object smaller than this on each side sews as a knot, mm.
const TINY_MM: f64 = 1.0;
/// A stitch longer than this can catch, mm.
const LONG_MM: f64 = 7.0;
/// Two kept colors nearer than this (ΔE) are almost the same.
const NEAR_DE: f64 = 8.0;
/// The fabric of the checks and of the picture of the result when the
/// design has no fabric color.
const WHITE: Rgb = Rgb(255, 255, 255);

/// A check of the result on the Finish step, with its fix if one exists
/// (P12 Milestone 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub text: String,
    pub fix: Option<Fix>,
}

/// A change of the settings that a check proposes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Fix {
    /// Specks smaller than this go into the color round them, mm².
    Specks(f64),
    /// Less detail: pixels of this size, mm.
    Detail(f64),
    /// The first color goes into the second.
    Merge(u16, u16),
    /// Less overlap: this much, mm.
    Overlap(f64),
    /// Each detail is a hole (no details on top).
    NoLayers,
    /// Auto satin up to this width, mm, and Auto for the satin colors.
    SatinMax(f64),
    /// The color (a palette index) is left out: the fabric shows there.
    LeaveOut(u16),
}

impl Fix {
    /// The text of its button.
    pub fn label(self) -> String {
        match self {
            Fix::Specks(v) => crate::i18n::fill("Remove specks under {}", &[&crate::workspace::units().fmt_area(v)]),
            Fix::Detail(v) => {
                crate::i18n::fill("Less detail ({} a pixel)", &[&crate::workspace::units().fmt_dec(v, 2)])
            }
            Fix::Merge(..) => tr("Merge them").into(),
            Fix::Overlap(v) => crate::i18n::fill("Overlap {}", &[&crate::workspace::units().fmt_dec(v, 2)]),
            Fix::NoLayers => tr("No details on top").into(),
            Fix::SatinMax(v) => crate::i18n::fill("Auto satin up to {}", &[&crate::workspace::units().fmt_dec(v, 0)]),
            Fix::LeaveOut(_) => tr("Leave it out").into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Picture,
    Background,
    Simplify,
    Colors,
    Stitches,
    Photo,
    Cross,
    Finish,
}

/// The steps of each kind of design.
const AREA_STEPS: [Step; 6] = [
    Step::Picture,
    Step::Background,
    Step::Simplify,
    Step::Colors,
    Step::Stitches,
    Step::Finish,
];
const PHOTO_STEPS: [Step; 4] = [Step::Picture, Step::Background, Step::Photo, Step::Finish];
const CROSS_STEPS: [Step; 4] = [Step::Picture, Step::Background, Step::Cross, Step::Finish];

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Picture => tr("Picture"),
            Step::Background => tr("Background"),
            Step::Simplify => tr("Simplify"),
            Step::Colors => tr("Colors"),
            Step::Stitches => tr("Stitches"),
            Step::Photo => tr("Photo stitch"),
            Step::Cross => tr("Cross Stitch"),
            Step::Finish => tr("Finish"),
        }
    }
}

/// What the wizard makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Make {
    /// Fills, satins and outlines of flat color areas (a logo, a drawing).
    Areas,
    /// Rows or scribbles whose density follows the picture (a photo).
    Photo,
    /// Cross-stitch objects on a grid (P9 Milestone 2).
    Cross,
}

/// What a press on the picture does in the Background step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgTool {
    /// A box round the subject: the rest goes (`emb_art::cutout`).
    Subject,
    /// Marks parts of the subject to keep, then cuts again.
    MarkKeep,
    /// Marks parts to remove, then cuts again.
    MarkRemove,
    /// Removes the color under the click.
    Click,
    /// Clears the pixels under the brush.
    Erase,
    /// Brings the pixels under the brush back.
    Restore,
    /// A box: erases (or keeps, or restores) what is in it.
    Box,
    /// A freehand shape: as the box.
    Lasso,
}

/// A mark stroke of the cut-out: points in work pixels, a radius, and keep
/// or remove.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkStroke {
    keep: bool,
    radius: f64,
    points: Vec<(f64, f64)>,
}

/// The cut-out of the subject: the picture before it, the box and the
/// marks. A new box starts a new cut-out.
#[derive(Debug, Clone)]
struct Subject {
    base: Arc<RgbaImage>,
    rect: Option<[f64; 4]>,
    strokes: Vec<MarkStroke>,
    /// `Wizard::rev` after the last cut: another change makes a new base.
    rev: u64,
}

/// The state of the wizard: the state of the window, and the work state
/// (the picture, the settings and the results of the steps), which a
/// background job can copy and make the previews with (P12 Milestone 1).
/// The wizard derefs to its work state, so the step controls read and
/// change the settings as fields of the wizard.
pub struct Wizard {
    pub step: Step,
    /// The state of the design with the picture that Import put in it for
    /// the wizard: Cancel takes the picture out again.
    pub imported: Option<u64>,
    /// The backdrop picture data that the wizard started from.
    data: Arc<Vec<u8>>,
    /// Earlier states of `cut` (and of the cut-out), for Undo.
    history: Vec<(RgbaImage, Option<Subject>)>,
    subject: Option<Subject>,
    /// A mark stroke that goes on.
    mark: Option<MarkStroke>,
    /// What a box or a lasso does.
    pub shape_action: ShapeAction,
    /// The points of a box or a lasso that is dragged (work pixels).
    drag: Vec<(f64, f64)>,
    /// The preview: zoom (1: the picture fits), pan (screen points) and the
    /// step they are for.
    zoom: f32,
    pan: Vec2,
    view_step: Step,
    /// Show the removed parts faintly in the Background step.
    pub show_removed: bool,
    source_tex: Option<TextureHandle>,
    /// Background: the tool, the color tolerance, and only the clicked
    /// area (`true`) or the color everywhere.
    pub tool: BgTool,
    pub tolerance: f64,
    pub connected: bool,
    /// The brush diameter, mm.
    pub brush_mm: f64,
    /// A brush stroke goes on: the last point (work pixels).
    stroke: Option<(f64, f64)>,
    pub group: bool,
    pub hide_backdrop: bool,
    /// The preview picture on the screen and its key.
    texture: Option<(u64, TextureHandle)>,
    /// The background job that makes a preview, if one runs.
    job: Option<Job>,
    /// The key of a preview whose job failed: it is not tried again.
    failed: Option<u64>,
    /// The key of a preview whose job the user stopped: it is not made
    /// again until a setting changes.
    halted: Option<u64>,
    /// The change of the picture that a thread makes, if one runs.
    edit: Option<EditJob>,
    /// Finish was clicked while a job ran: finish when it ends.
    finish: bool,
    /// The user set the fabric color in the Finish step: Finish gives it to
    /// the design. Until then it follows the design (the window does not
    /// stop a change of the background on the ribbon; the audit of
    /// 2026-12-11).
    pub fabric_set: bool,
    pub note: String,
    /// The thin parts of the picture after the background step, for the
    /// detail that follows it (`Work::auto_detail`), with the key of that
    /// picture; `None` in the slot: not flat art.
    thin: Option<(u64, Option<smart::ThinParts>)>,
    work: Work,
}

/// The picture, the settings and the results of the steps (each result
/// with a key of its inputs, so a change makes only the later steps again).
/// A clone is cheap but for `cut` (one copy of the picture).
#[derive(Clone, Serialize, Deserialize)]
pub struct Work {
    pub make: Make,
    #[serde(with = "pixels")]
    source: Arc<RgbaImage>,
    /// The picture with the background removals so far.
    #[serde(with = "pixels")]
    pub cut: RgbaImage,
    /// Changes each time `cut` changes.
    rev: u64,
    /// Clear this many pixels at the edge of the cut-out.
    pub shrink_px: u32,
    /// Remove bits and fill holes smaller than this, mm².
    pub bits_mm2: f64,
    /// Cut the clear edges off.
    pub trim: bool,
    /// The design width in mm; `None`: as on the backdrop.
    pub width_mm: Option<f64>,
    /// The detail: the size of one pixel of the simplified picture, in mm.
    pub pixel_mm: f64,
    /// The detail and the speck size follow the picture (`Wizard::follow_detail`)
    /// until the user sets one of them (ADR 0195).
    pub auto_detail: bool,
    pub colors: usize,
    /// The number of colors follows the picture: the main colors of flat
    /// art (`reduce::main_colors`) after each change of the background,
    /// until the user sets the number (ADR 0193).
    pub auto_colors: bool,
    /// Specks smaller than this take the color round them, in mm².
    pub speck_mm2: f64,
    pub clean_edges: bool,
    /// Noise reduction: the radius of a median, in pixels of the simplified
    /// picture (0: none).
    pub denoise: u32,
    /// Edge-preserving smoothing: passes before the color reduction (0: none).
    pub smooth: u32,
    /// The colors of the thread chart that the color reduction uses (with a
    /// hash of them, for the keys); `None`: the colors of the picture.
    pub chart: Option<(u64, Arc<Vec<Rgb>>)>,
    pub choices: Vec<ColorChoice>,
    /// The sew order of the colors (palette indexes).
    pub order: Vec<u16>,
    pub spec: SmartSpec,
    pub photo: PhotoSpec,
    pub cross: CrossSpec,
    /// The grid of the cross stitch (its cells are not used).
    pub cross_grid: CrossStitch,
    /// Where the backdrop is: its top-left corner and mm per work pixel.
    /// The design rotation is not applied: the backdrop and the objects are
    /// both in design coordinates (ADR 0193).
    origin: Point,
    mm_per_px: f64,
    #[serde(with = "pixels::cleaned")]
    cleaned: Option<(u64, Arc<RgbaImage>)>,
    #[serde(with = "pixels::content")]
    content: Option<(u64, Arc<Content>)>,
    reduced: Option<(u64, Arc<Reduced>)>,
    result: Option<(u64, Arc<Vec<SmartObject>>)>,
    photo_result: Option<(u64, Arc<Vec<photo::PhotoObject>>)>,
    cross_result: Option<(u64, Arc<Vec<CrossColor>>)>,
    /// The checks of the color-area result (key: the key of the objects).
    checks: Option<(u64, Arc<Vec<Check>>)>,
    /// The density limit of the Options (layers of thread), for the checks.
    pub density_limit: f64,
    /// The fabric color of the design (`None`: not set), for the checks
    /// and the picture of the result (ADR 0201).
    pub fabric: Option<Rgb>,
    /// The stop flag of the job that has this work state (`None` in the
    /// window): when it is set, the work stops at the next stop point.
    #[serde(skip)]
    stop: Option<Arc<AtomicBool>>,
}

/// A background job that makes the preview picture of a step.
struct Job {
    /// The step and the preview key when the job started.
    step: Step,
    key: u64,
    rx: mpsc::Receiver<Option<JobDone>>,
    /// Set: the job stops at its next stop point (ADR 0081).
    stop: Arc<AtomicBool>,
}

/// The work of a [`Job`].
#[derive(Serialize, Deserialize)]
pub struct PreviewTask {
    work: Work,
    step: Step,
    current: CurrentProperties,
}

/// What a job gives back: its work state (with the results it made), the
/// preview picture and its key, and whether to show its pixels sharp. A
/// job that stopped has no picture; the results it made are kept.
#[derive(Serialize, Deserialize)]
pub struct JobDone {
    work: Work,
    key: u64,
    #[serde(with = "pixels::preview")]
    picture: Option<(RgbaImage, bool)>,
}

impl Task for PreviewTask {
    const NAME: &'static str = "picture-wizard";
    /// `None`: a page stopped the worker, with all that it made.
    type Out = Option<JobDone>;

    fn run(self, go: &Go) -> Option<JobDone> {
        let PreviewTask {
            mut work,
            step,
            current,
        } = self;
        work.stop = Some(go.stop.clone());
        let picture = work.preview(step, &current);
        let key = work.preview_key(step, &current);
        work.stop = None;
        // The window has these two pictures.
        work.source = Arc::default();
        work.cut = RgbaImage::default();
        Some(JobDone { work, key, picture })
    }

    fn stopped() -> Option<Option<JobDone>> {
        Some(None)
    }
}

/// A change of the picture in the Background step that a thread makes: on
/// a large picture the cut-out and the edge color take up to 0.5 s, and the
/// window must not wait (P12 audit).
struct EditJob {
    /// The state before the change, for Undo.
    before: (RgbaImage, Option<Subject>),
    /// The change cuts out the subject: the cut-out goes on from its result.
    cutout: bool,
    rx: mpsc::Receiver<EditDone>,
}

/// The work of an [`EditJob`].
#[derive(Clone, Serialize, Deserialize)]
pub enum EditTask {
    /// Cuts out the subject: the picture before the cut-out, the first
    /// picture, the box and the marks.
    CutOut {
        #[serde(with = "pixels")]
        base: Arc<RgbaImage>,
        #[serde(with = "pixels")]
        source: Arc<RgbaImage>,
        rect: Option<[f64; 4]>,
        strokes: Vec<MarkStroke>,
    },
    /// Removes the most common color at the edges.
    Edges {
        #[serde(with = "pixels")]
        img: Arc<RgbaImage>,
        tolerance: f64,
    },
}

/// What an edit job gives back: the new picture (`None`: no change) and
/// the note for the user.
#[derive(Serialize, Deserialize)]
pub struct EditDone {
    #[serde(with = "pixels::edited")]
    cut: Option<RgbaImage>,
    note: String,
}

impl Task for EditTask {
    const NAME: &'static str = "picture-wizard-edit";
    type Out = EditDone;

    fn run(self, _: &Go) -> EditDone {
        match self {
            EditTask::CutOut {
                base,
                source,
                rect,
                strokes,
            } => cut_out(&base, &source, rect, &strokes),
            EditTask::Edges { img, tolerance } => remove_edges(&img, tolerance),
        }
    }
}

/// The pictures of a task for the worker of a page (ADR 0391): the size and
/// the bytes.
mod pixels {
    use std::borrow::Borrow;
    use std::sync::Arc;

    use emb_art::RgbaImage;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Raw {
        size: (u32, u32),
        #[serde(with = "emb_geom::packed")]
        bytes: Vec<u8>,
    }

    /// A picture in a list or a pair.
    #[derive(Serialize, Deserialize)]
    struct Pixels(#[serde(with = "self")] RgbaImage);

    pub fn serialize<S: Serializer>(img: &impl Borrow<RgbaImage>, s: S) -> Result<S::Ok, S::Error> {
        let img = img.borrow();
        Raw {
            size: img.dimensions(),
            bytes: img.as_raw().clone(),
        }
        .serialize(s)
    }

    pub fn deserialize<'de, T: From<RgbaImage>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        let Raw { size: (w, h), bytes } = Raw::deserialize(d)?;
        let img = RgbaImage::from_raw(w, h, bytes);
        img.map(T::from)
            .ok_or_else(|| D::Error::custom("the size of a picture"))
    }

    /// Makes a serde module for an option of the type `$t` that goes as
    /// `$kept`.
    macro_rules! option {
        ($name:ident, $t:ty, $kept:ty, $to:expr, $from:expr) => {
            pub mod $name {
                use super::*;

                pub fn serialize<S: Serializer>(v: &Option<$t>, s: S) -> Result<S::Ok, S::Error> {
                    let to: fn(&$t) -> $kept = $to;
                    v.as_ref().map(to).serialize(s)
                }

                pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<$t>, D::Error> {
                    let from: fn($kept) -> $t = $from;
                    Ok(Option::<$kept>::deserialize(d)?.map(from))
                }
            }
        };
    }
    option!(edited, RgbaImage, Pixels, |i| Pixels(i.clone()), |p| p.0);
    option!(
        preview,
        (RgbaImage, bool),
        (Pixels, bool),
        |(i, b)| (Pixels(i.clone()), *b),
        |(p, b)| (p.0, b)
    );
    option!(
        cleaned,
        (u64, Arc<RgbaImage>),
        (u64, Pixels),
        |(k, i)| (*k, Pixels((**i).clone())),
        |(k, p)| (k, Arc::new(p.0))
    );
    option!(
        content,
        (u64, Arc<crate::wizard::Content>),
        (u64, Pixels, (u32, u32)),
        |(k, c)| (*k, Pixels(c.0.clone()), c.1),
        |(k, p, at)| (k, Arc::new((p.0, at)))
    );
}

/// The picture `base` with only its subject.
fn cut_out(base: &RgbaImage, source: &RgbaImage, rect: Option<[f64; 4]>, strokes: &[MarkStroke]) -> EditDone {
    let (w, h) = base.dimensions();
    let mut marks = vec![Mark::None; (w * h) as usize];
    for st in strokes {
        stamp_marks(&mut marks, w, h, st);
    }
    let Some(mask) = cutout::cutout(base, rect, &marks) else {
        return EditDone {
            cut: None,
            note: tr("The cut found no subject: drag a box round it, with some background in the box.").into(),
        };
    };
    let mut out = base.clone();
    let mut kept = 0;
    for (k, p) in out.pixels_mut().enumerate() {
        if mask[k] {
            kept += 1;
            if p[3] < 128 {
                // A keep mark on a removed pixel brings it back.
                let (x, y) = (k as u32 % w, k as u32 / w);
                *p = *source.get_pixel(x, y);
            }
        } else {
            p[3] = 0;
        }
    }
    EditDone {
        cut: Some(out),
        note: crate::i18n::fill(
            "Subject cut out ({}% of the picture). Mark parts to keep or remove if the edge is wrong.",
            &[&format!("{:.0}", 100.0 * kept as f64 / f64::from(w * h))],
        ),
    }
}

/// The picture `img` with no pixels of its edge color.
fn remove_edges(img: &RgbaImage, tolerance: f64) -> EditDone {
    let mut img = img.clone();
    let clear = background::edges_are_clear(&img);
    let n = background::remove_edges(&mut img, tolerance);
    if n == 0 {
        EditDone {
            cut: None,
            note: if clear {
                tr("The edges of the picture are clear already: it has no background color to remove.")
            } else {
                tr("No background found at the edges.")
            }
            .into(),
        }
    } else {
        EditDone {
            cut: Some(img),
            note: crate::i18n::fill("{} pixels of the edge color removed.", &[&n]),
        }
    }
}

impl std::ops::Deref for Wizard {
    type Target = Work;
    fn deref(&self) -> &Work {
        &self.work
    }
}

impl std::ops::DerefMut for Wizard {
    fn deref_mut(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// The picture after the background step, and the work pixel of its
/// top-left corner.
type Content = (RgbaImage, (u32, u32));
/// Makes the picture that a step before Simplify shows.
type MakePicture = Box<dyn FnOnce(&mut Work) -> RgbaImage>;

fn hash(v: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// The colors of the thread chart `c` and their key (a hash of them), for
/// "Colors from the thread chart".
fn chart_colors(c: &ThreadChart) -> (u64, Arc<Vec<Rgb>>) {
    let colors: Vec<Rgb> = c.threads.iter().map(|t| t.color).collect();
    (hash(&colors), Arc::new(colors))
}

impl Wizard {
    /// A wizard for the backdrop of `d`; an error if there is no backdrop
    /// or it cannot be read. The picture is decoded to the work size with
    /// the memory budget of a decode (ADR 0077).
    pub fn new(d: &Design) -> Result<Wizard, String> {
        let Some(b) = d.backdrop.as_ref() else {
            return Err(tr("Load a backdrop picture first (File > Load Backdrop Picture).").into());
        };
        let source = smart::decode_work(&b.data, crate::resources::decode_budget()).map_err(|e| {
            crate::i18n::fill(
                "Cannot read the backdrop picture: {}",
                &[&crate::resources::decode_error(&e)],
            )
        })?;
        let mm_per_px = b.width_mm / f64::from(source.width().max(1));
        let mut w = Wizard {
            step: Step::Picture,
            imported: None,
            data: b.data.clone(),
            history: Vec::new(),
            subject: None,
            mark: None,
            shape_action: ShapeAction::EraseInside,
            drag: Vec::new(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            view_step: Step::Picture,
            show_removed: true,
            source_tex: None,
            tool: BgTool::Subject,
            tolerance: background::DEFAULT_TOLERANCE,
            connected: true,
            brush_mm: 4.0,
            stroke: None,
            group: true,
            hide_backdrop: true,
            texture: None,
            job: None,
            failed: None,
            halted: None,
            edit: None,
            fabric_set: false,
            finish: false,
            note: String::new(),
            thin: None,
            work: Work {
                make: Make::Areas,
                cut: source.clone(),
                source: Arc::new(source),
                rev: 0,
                shrink_px: 0,
                bits_mm2: 0.0,
                trim: true,
                width_mm: None,
                pixel_mm: smart::AUTO_DETAIL_MAX_MM,
                auto_detail: true,
                colors: 4,
                auto_colors: true,
                speck_mm2: smart::SPECK_PX * smart::AUTO_DETAIL_MAX_MM * smart::AUTO_DETAIL_MAX_MM,
                clean_edges: true,
                denoise: 0,
                smooth: 1,
                chart: None,
                choices: Vec::new(),
                order: Vec::new(),
                spec: SmartSpec::default(),
                photo: PhotoSpec::default(),
                cross: CrossSpec::default(),
                cross_grid: CrossStitch::new(d.hoop.center, emb_model::cross::DEFAULT_CELL_MM),
                origin: b.origin,
                mm_per_px,
                cleaned: None,
                content: None,
                reduced: None,
                result: None,
                photo_result: None,
                cross_result: None,
                checks: None,
                density_limit: emb_render::density::DEFAULT_LIMIT,
                fabric: d.background,
                stop: None,
            },
        };
        w.follow_colors();
        w.follow_detail();
        Ok(w)
    }

    /// With `auto_colors`: the number of colors is the number of main
    /// colors of the picture as it is now (flat art), at most
    /// [`MAX_COLORS`]; a photo keeps the number.
    fn follow_colors(&mut self) {
        if self.work.auto_colors
            && let Some(m) = emb_art::reduce::main_colors(&self.work.cut, MAX_COLORS)
        {
            self.work.colors = m.len().max(1);
        }
    }

    /// The steps for what the wizard makes.
    pub fn steps(&self) -> &'static [Step] {
        match self.work.make {
            Make::Areas => &AREA_STEPS,
            Make::Photo => &PHOTO_STEPS,
            Make::Cross => &CROSS_STEPS,
        }
    }

    fn index(&self) -> usize {
        self.steps().iter().position(|s| *s == self.step).unwrap_or(0)
    }

    fn changed(&mut self, before: RgbaImage) {
        self.remember((before, self.subject.clone()));
        self.work.rev += 1;
        self.follow_picture();
    }

    /// The automatic number of colors and detail follow the picture as it
    /// is now (after each change of it, also at the end of a brush stroke
    /// and after an edit job: the audit of 2026-12-11).
    fn follow_picture(&mut self) {
        self.follow_colors();
        self.follow_detail();
    }

    /// With `auto_detail`: the detail and the speck size follow the picture
    /// after the background step at the design width: for flat art, as fine
    /// as its thin parts need (`smart::ThinParts::detail`, ADR 0195); for a
    /// photo, [`smart::AUTO_DETAIL_MAX_MM`]. Quick when only the width
    /// changes: the thin parts of the picture are kept.
    pub fn follow_detail(&mut self) {
        if !self.work.auto_detail {
            return;
        }
        let key = self.work.content_key();
        if self.thin.as_ref().is_none_or(|(k, _)| *k != key) {
            let content = self.work.content();
            let parts = emb_art::reduce::main_colors(&content.0, MAX_COLORS)
                .map(|colors| smart::ThinParts::of(&content.0, &colors));
            self.thin = Some((key, parts));
        }
        let cw = self.work.content().0.width().max(1);
        let mm_per_px = self.work.design_width_mm() / f64::from(cw);
        let (d, speck) = match self.thin.as_mut().and_then(|(_, p)| p.as_mut()) {
            Some(parts) => parts.detail(mm_per_px),
            None => (
                smart::AUTO_DETAIL_MAX_MM,
                smart::SPECK_PX * smart::AUTO_DETAIL_MAX_MM * smart::AUTO_DETAIL_MAX_MM,
            ),
        };
        self.work.pixel_mm = d;
        self.work.speck_mm2 = speck;
    }

    /// Adds an undo step; the oldest go when there are too many.
    fn remember(&mut self, state: (RgbaImage, Option<Subject>)) {
        self.history.push(state);
        if self.history.len() > HISTORY_MAX {
            self.history.remove(0);
        }
    }

    /// Cut out the subject in the box `[x0, y0, x1, y1]` (work pixels): a
    /// new cut-out of the picture as it is now.
    pub fn cut_out(&mut self, rect: [f64; 4]) {
        if self.editing() {
            return;
        }
        let r = [
            rect[0].min(rect[2]),
            rect[1].min(rect[3]),
            rect[0].max(rect[2]),
            rect[1].max(rect[3]),
        ];
        if r[2] - r[0] < 4.0 || r[3] - r[1] < 4.0 {
            self.note = tr("Drag a box round the subject.").into();
            return;
        }
        let before = (self.work.cut.clone(), self.subject.clone());
        self.subject = Some(Subject {
            base: Arc::new(self.work.cut.clone()),
            rect: Some(r),
            strokes: Vec::new(),
            rev: self.work.rev,
        });
        self.run_cutout(before);
    }

    /// Cuts again with the box and the marks of the cut-out (on a thread);
    /// `before` is the state for Undo.
    fn run_cutout(&mut self, before: (RgbaImage, Option<Subject>)) {
        let Some(s) = self.subject.as_mut() else { return };
        // Another change since the last cut: it is the new base.
        if s.rev != self.work.rev {
            s.base = Arc::new(self.work.cut.clone());
        }
        let (base, rect, strokes) = (s.base.clone(), s.rect, s.strokes.clone());
        let source = self.work.source.clone();
        self.start_edit(
            before,
            true,
            EditTask::CutOut {
                base,
                source,
                rect,
                strokes,
            },
        );
    }

    /// Starts the change `task` of the picture on a thread (here if no
    /// thread starts). The window shows the picture before the change until
    /// it is done, and takes no other change of the picture meanwhile.
    fn start_edit(&mut self, before: (RgbaImage, Option<Subject>), cutout: bool, task: EditTask) {
        match crate::background::start(task.clone(), &Go::default(), || ()) {
            Ok(rx) => self.edit = Some(EditJob { before, cutout, rx }),
            Err(_) => {
                let done = task.run(&Go::default());
                self.apply_edit(before, cutout, done);
            }
        }
    }

    /// Takes the change of the edit job if it is done.
    fn poll_edit(&mut self) {
        let Some(got) = self.edit.as_ref().map(|j| j.rx.try_recv()) else {
            return;
        };
        match got {
            Ok(done) => {
                if let Some(job) = self.edit.take() {
                    self.apply_edit(job.before, job.cutout, done);
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.edit = None;
                self.note = tr("The change of the picture failed.").into();
            }
        }
    }

    /// Waits for the edit job and takes its change.
    pub fn wait_for_edit(&mut self) {
        if let Some(job) = self.edit.take() {
            match job.rx.recv() {
                Ok(done) => self.apply_edit(job.before, job.cutout, done),
                Err(_) => self.note = tr("The change of the picture failed.").into(),
            }
        }
    }

    /// A change of the picture is made now.
    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }

    fn apply_edit(&mut self, before: (RgbaImage, Option<Subject>), cutout: bool, done: EditDone) {
        self.note = done.note;
        let Some(cut) = done.cut else { return };
        self.remember(before);
        self.work.cut = cut;
        self.work.rev += 1;
        self.follow_picture();
        if cutout && let Some(s) = self.subject.as_mut() {
            s.rev = self.work.rev;
        }
    }

    /// A mark stroke to the work pixel `(x, y)`.
    pub fn mark_to(&mut self, x: f64, y: f64) {
        let keep = self.tool == BgTool::MarkKeep;
        let radius = self.brush_radius_px();
        self.mark
            .get_or_insert_with(|| MarkStroke {
                keep,
                radius,
                points: Vec::new(),
            })
            .points
            .push((x, y));
    }

    /// Ends a mark stroke and cuts again with it.
    pub fn end_mark(&mut self) {
        let Some(stroke) = self.mark.take() else { return };
        if self.editing() {
            return;
        }
        let before = (self.work.cut.clone(), self.subject.clone());
        let rev = self.work.rev;
        let base = Arc::new(self.work.cut.clone());
        let s = self.subject.get_or_insert_with(|| Subject {
            base,
            rect: None,
            strokes: Vec::new(),
            rev,
        });
        s.strokes.push(stroke);
        self.run_cutout(before);
    }

    /// A point of a box or a lasso that is dragged (work pixels).
    pub fn shape_to(&mut self, x: f64, y: f64) {
        if self.tool == BgTool::Box && self.drag.len() == 2 {
            self.drag[1] = (x, y);
        } else {
            self.drag.push((x, y));
        }
    }

    /// Ends a box or a lasso: erases, keeps or restores as `shape_action`
    /// says; a box of the Subject tool cuts out the subject.
    pub fn end_shape(&mut self) {
        let pts = std::mem::take(&mut self.drag);
        if self.editing() {
            return;
        }
        if self.tool == BgTool::Subject {
            if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
                self.cut_out([a.0, a.1, b.0, b.1]);
            }
            return;
        }
        let polygon: Vec<(f64, f64)> = match (self.tool, pts.first(), pts.last()) {
            (BgTool::Box, Some(&a), Some(&b)) => vec![a, (b.0, a.1), b, (a.0, b.1)],
            _ => pts,
        };
        let before = self.work.cut.clone();
        let n = background::erase_shape(&mut self.work.cut, &self.work.source, &polygon, self.shape_action);
        self.note = if n == 0 {
            tr("Nothing changed (draw a larger shape).").into()
        } else {
            self.changed(before);
            crate::i18n::fill("{} pixels changed.", &[&n])
        };
    }

    /// Background: removes the color at the work pixel `(x, y)`.
    pub fn remove_at(&mut self, x: u32, y: u32) {
        if self.editing() {
            return;
        }
        let before = self.work.cut.clone();
        let n = background::remove_at(&mut self.work.cut, x, y, self.tolerance, self.connected);
        self.note = if n == 0 {
            tr("Nothing removed there (clear already, or off the picture).").into()
        } else {
            self.changed(before);
            crate::i18n::fill("{} pixels removed.", &[&n])
        };
    }

    /// Background: removes the most common color at the edges (on a thread).
    pub fn remove_edges(&mut self) {
        if self.editing() {
            return;
        }
        let img = Arc::new(self.work.cut.clone());
        let before = (self.work.cut.clone(), self.subject.clone());
        let tolerance = self.tolerance;
        self.start_edit(before, false, EditTask::Edges { img, tolerance });
    }

    /// The brush radius in work pixels.
    fn brush_radius_px(&self) -> f64 {
        (self.brush_mm / 2.0 / self.work.mm_per_px.max(1e-6)).max(0.5)
    }

    /// Background: a brush stroke to the work pixel `(x, y)` (the first
    /// point starts the stroke, one undo step for each stroke).
    pub fn brush_to(&mut self, x: f64, y: f64) {
        if self.editing() {
            return;
        }
        let restore = self.tool == BgTool::Restore;
        let r = self.brush_radius_px();
        let from = match self.stroke {
            Some(p) => p,
            None => {
                let before = self.work.cut.clone();
                self.changed(before);
                (x, y)
            }
        };
        // Stamps along the line from the last point, half a radius apart.
        let d = ((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt();
        let n = (d / (r / 2.0)).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            let (px, py) = (from.0 + (x - from.0) * t, from.1 + (y - from.1) * t);
            background::brush(&mut self.work.cut, &self.work.source, px, py, r, restore);
        }
        self.stroke = Some((x, y));
        self.work.rev += 1;
    }

    /// Ends a brush stroke.
    pub fn end_stroke(&mut self) {
        if self.stroke.take().is_some() {
            self.follow_picture();
            self.note = tr("Brush stroke done (Undo takes it back).").into();
        }
    }

    pub fn undo(&mut self) {
        if self.editing() {
            return;
        }
        if let Some((img, subject)) = self.history.pop() {
            self.work.cut = img;
            self.work.rev += 1;
            self.subject = subject;
            // The cut-out goes on from the state that comes back.
            if let Some(s) = self.subject.as_mut() {
                s.rev = self.work.rev;
            }
            self.follow_picture();
            self.note = tr("Last change undone.").into();
        }
    }

    pub fn start_again(&mut self) {
        if self.history.is_empty() || self.editing() {
            return;
        }
        self.history.clear();
        self.subject = None;
        self.work.cut = (*self.work.source).clone();
        self.work.rev += 1;
        self.follow_picture();
        self.note = tr("Back to the full picture.").into();
    }

    /// Makes the texture of a preview picture.
    fn set_texture(&mut self, ctx: &egui::Context, key: u64, img: &RgbaImage, sharp: bool) -> TextureHandle {
        let color = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        let opts = if sharp {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        let t = crate::resources::load_texture(ctx, "picture-wizard", color, opts);
        self.texture = Some((key, t.clone()));
        t
    }

    /// The preview of the current step. The steps up to Background are
    /// quick and are made here; the later steps are made by a background
    /// job, and the last picture stays on the screen until it is done.
    fn texture(&mut self, ctx: &egui::Context, current: &CurrentProperties) -> TextureHandle {
        self.poll_edit();
        self.poll_job(ctx);
        if self.editing() {
            ctx.request_repaint_after(crate::clock::Duration::from_millis(30));
        }
        // A job whose result is old (a setting of its step changed) stops:
        // when it ends, a job for the newest settings starts.
        if let Some(j) = &self.job
            && self.work.preview_key(j.step, current) != j.key
        {
            j.stop.store(true, Ordering::Relaxed);
        }
        let quick: Option<(u64, MakePicture)> = match self.step {
            Step::Picture => Some((
                hash(("source", Arc::as_ptr(&self.data) as usize)),
                Box::new(|w| (*w.source).clone()),
            )),
            // While a brush stroke goes on, the cut picture (no clean-up), so it is quick.
            Step::Background if self.stroke.is_some() => {
                Some((hash(("cut", self.work.rev)), Box::new(|w| w.cut.clone())))
            }
            Step::Background => Some((
                hash(("cleaned", self.work.content_key())),
                Box::new(|w| (*w.cleaned()).clone()),
            )),
            _ => None,
        };
        let key = match &quick {
            Some((k, _)) => *k,
            None => self.work.preview_key(self.step, current),
        };
        if let Some((k, t)) = &self.texture
            && *k == key
        {
            return t.clone();
        }
        if let Some((_, make)) = quick {
            let img = make(&mut self.work);
            return self.set_texture(ctx, key, &img, false);
        }
        // One job at a time: when it ends, a job for the newest settings starts.
        if self.job.is_none() && self.failed != Some(key) && self.halted != Some(key) {
            self.start_job(ctx, key, current);
        }
        if self.job.is_some() {
            ctx.request_repaint_after(crate::clock::Duration::from_millis(30));
        }
        match &self.texture {
            Some((_, t)) => t.clone(),
            None => {
                let img = self.work.cut.clone();
                self.set_texture(ctx, 0, &img, false)
            }
        }
    }

    /// Starts a background job for the preview of the current step.
    fn start_job(&mut self, ctx: &egui::Context, key: u64, current: &CurrentProperties) {
        let step = self.step;
        let task = PreviewTask {
            work: self.work.clone(),
            step,
            current: current.clone(),
        };
        let go = Go::default();
        match crate::background::start(task, &go, || ()) {
            Ok(rx) => {
                let stop = go.stop;
                self.job = Some(Job { step, key, rx, stop });
            }
            Err(_) => {
                // No thread: make it here.
                if let Some((img, sharp)) = self.work.preview(self.step, current) {
                    let key = self.work.preview_key(self.step, current);
                    let _ = self.set_texture(ctx, key, &img, sharp);
                }
            }
        }
    }

    /// Takes the result of the job if it is done.
    fn poll_job(&mut self, ctx: &egui::Context) {
        #[cfg(test)]
        if self.job.is_some() && slow::holds() {
            return;
        }
        let Some(got) = self.job.as_ref().map(|j| j.rx.try_recv()) else {
            return;
        };
        match got {
            Ok(None) => self.job = None,
            Ok(Some(done)) => {
                // A stopped job can bring new colors (new choices): its
                // preview has a new key, and that one is not made either.
                if self.job.take().is_some_and(|j| self.halted == Some(j.key)) {
                    self.halted = Some(done.key);
                }
                self.work.adopt(done.work);
                if let Some((picture, sharp)) = &done.picture {
                    let _ = self.set_texture(ctx, done.key, picture, *sharp);
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.failed = self.job.take().map(|j| j.key);
                self.note = tr("The preview failed with these settings. Change a setting to try again.").into();
            }
        }
    }

    /// Takes the place and the width of the backdrop `b`.
    fn follow_place(&mut self, b: &emb_model::Backdrop) {
        let w = &mut self.work;
        let mm_per_px = b.width_mm / f64::from(w.source.width().max(1));
        if w.origin != b.origin || w.mm_per_px != mm_per_px {
            w.origin = b.origin;
            w.mm_per_px = mm_per_px;
            w.rev += 1;
        }
    }

    /// "Colors from the thread chart" follows the chart of the Threads panel
    /// (`chart`): another chart or a change of the chart (the thread stock)
    /// gives its colors; with no chart, the colors of the picture.
    pub fn follow_chart(&mut self, chart: Option<&ThreadChart>) {
        let Some((key, _)) = &self.work.chart else { return };
        match chart {
            None => {
                self.work.chart = None;
                self.note = tr("No thread chart: the colors come from the picture.").into();
            }
            Some(c) => {
                // A hash of the colors, made with no copy of them (as `chart_colors`).
                let mut h = DefaultHasher::new();
                c.threads.len().hash(&mut h);
                for t in &c.threads {
                    t.color.hash(&mut h);
                }
                if h.finish() != *key {
                    self.work.chart = Some(chart_colors(c));
                }
            }
        }
    }

    /// The next step, or Finish.
    pub fn go_on(&mut self) {
        let (i, steps) = (self.index(), self.steps());
        match steps.get(i + 1) {
            Some(s) => self.step = *s,
            None => self.finish = true,
        }
    }

    /// A background job makes a preview now.
    pub fn working(&self) -> bool {
        self.job.is_some()
    }

    /// Stops the job that makes the preview: it is not made again until a
    /// setting changes. Finish waits no more.
    pub fn stop_job(&mut self) {
        if let Some(j) = &self.job {
            j.stop.store(true, Ordering::Relaxed);
            self.halted = Some(j.key);
            self.finish = false;
            self.note = tr("Stopped. Change a setting to make the preview again.").into();
        }
    }

    /// Waits for the job and takes its results (Finish uses them).
    pub fn wait_for_job(&mut self) {
        if let Some(job) = self.job.take()
            && let Ok(Some(done)) = job.rx.recv()
        {
            self.work.adopt(done.work);
        }
    }
}

/// A slow computer for the tests: each preview comes only after some frames.
#[cfg(test)]
pub mod slow {
    use std::cell::Cell;

    thread_local! {
        /// The frames that each preview takes, and those of the preview of now.
        static FRAMES: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    }

    /// Each preview of this test takes at least `frames` frames.
    pub fn set(frames: u32) {
        FRAMES.set((frames, 0));
    }

    /// The preview of now does not come yet.
    pub(super) fn holds() -> bool {
        let (all, now) = FRAMES.get();
        let holds = now < all;
        FRAMES.set((all, if holds { now + 1 } else { 0 }));
        holds
    }
}

/// The result in `slot` if it has the key `key`.
fn ready<T>(slot: &Option<(u64, Arc<T>)>, key: u64) -> Option<Arc<T>> {
    slot.as_ref().filter(|(k, _)| *k == key).map(|(_, v)| v.clone())
}

impl Work {
    /// The job that has this work state is stopped: the work stops at the
    /// next stop point.
    fn stopped(&self) -> bool {
        self.stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed))
    }

    /// The cut picture with the edge shrunk and small bits cleaned up.
    fn cleaned(&mut self) -> Arc<RgbaImage> {
        let key = hash((self.rev, self.shrink_px, self.bits_mm2.to_bits()));
        if let Some((k, c)) = &self.cleaned
            && *k == key
        {
            return c.clone();
        }
        let mut img = self.cut.clone();
        background::shrink_edge(&mut img, self.shrink_px);
        let min_px = (self.bits_mm2 / (self.mm_per_px * self.mm_per_px)).round() as usize;
        background::clean(&mut img, &self.source, min_px);
        let c = Arc::new(img);
        self.cleaned = Some((key, c.clone()));
        c
    }

    fn content_key(&self) -> u64 {
        hash((self.rev, self.shrink_px, self.bits_mm2.to_bits(), self.trim))
    }

    /// The picture after the background step (trimmed if asked), and the
    /// work pixel of its top-left corner.
    fn content(&mut self) -> Arc<Content> {
        let key = self.content_key();
        if let Some((k, c)) = &self.content
            && *k == key
        {
            return c.clone();
        }
        let img = self.cleaned();
        let c = if self.trim {
            background::trim(&img).unwrap_or_else(|| ((*img).clone(), (0, 0)))
        } else {
            ((*img).clone(), (0, 0))
        };
        let c = Arc::new(c);
        self.content = Some((key, c.clone()));
        c
    }

    /// The width of the picture after the background step, as on the backdrop.
    pub fn natural_width_mm(&mut self) -> f64 {
        f64::from(self.content().0.width()) * self.mm_per_px
    }

    /// The design width: as set or as on the backdrop, with the long side
    /// at most `smart::MAX_SIDE_MM`.
    pub fn design_width_mm(&mut self) -> f64 {
        let w = match self.width_mm {
            Some(w) => w,
            None => self.natural_width_mm(),
        };
        let (cw, ch) = self.content().0.dimensions();
        smart::fit_width(w, cw, ch)
    }

    /// The size of the simplified picture in pixels.
    pub fn detail_px(&mut self) -> (u32, u32) {
        let c = self.content();
        let (w, h) = c.0.dimensions();
        smart::detail_px(w, h, self.design_width_mm(), self.pixel_mm)
    }

    fn reduce_key(&self) -> u64 {
        hash((
            self.content_key(),
            self.width_mm.map(f64::to_bits),
            self.pixel_mm.to_bits(),
            self.colors,
            self.speck_mm2.to_bits(),
            self.clean_edges,
            self.denoise,
            self.smooth,
            self.chart.as_ref().map(|c| c.0),
        ))
    }

    /// The simplified picture (resampled, smoothed and color-reduced). New
    /// choices and order when its colors change.
    pub fn reduced(&mut self) -> Arc<Reduced> {
        let key = self.reduce_key();
        if let Some((k, r)) = &self.reduced
            && *k == key
        {
            return r.clone();
        }
        let spec = SimplifySpec {
            pixel_mm: self.pixel_mm,
            colors: self.colors,
            speck_mm2: self.speck_mm2,
            clean_edges: self.clean_edges,
            denoise: self.denoise,
            smooth: self.smooth,
        };
        let width_mm = self.design_width_mm();
        let chart = self.chart.as_ref().map(|c| c.1.clone());
        let r = smart::simplify(&self.content().0, width_mm, &spec, chart.as_deref().map(Vec::as_slice));
        let same = self.reduced.as_ref().is_some_and(|(_, old)| old.palette == r.palette);
        if !same {
            self.choices = vec![ColorChoice::default(); r.palette.len()];
            self.order = (0..r.palette.len() as u16).collect();
        }
        let r = Arc::new(r);
        self.reduced = Some((key, r.clone()));
        r
    }

    /// The colors that sew, in sew order: kept and not merged into another
    /// (the choices are for the last simplified picture).
    pub fn final_order(&self) -> Vec<u16> {
        let to = smart::final_colors(&self.choices);
        self.order
            .iter()
            .copied()
            .filter(|&c| to.get(c as usize) == Some(&Some(c)))
            .collect()
    }

    /// From pixels of the picture after the background step to design mm.
    fn content_to_mm(&mut self) -> Transform {
        let c = self.content();
        let (cw, ch) = c.0.dimensions();
        let (ox, oy) = (f64::from(c.1.0), f64::from(c.1.1));
        let m = self.mm_per_px;
        let f = self.design_width_mm() / (f64::from(cw.max(1)) * m);
        let center = self.origin + Point::new(ox + f64::from(cw) / 2.0, oy + f64::from(ch) / 2.0) * m;
        Transform::translate(ox, oy)
            .then(Transform::scale(m, m))
            .then(Transform::translate(self.origin.x - center.x, self.origin.y - center.y))
            .then(Transform::scale(f, f))
            .then(Transform::translate(center.x, center.y))
    }

    /// From pixels of the simplified picture to design mm.
    pub fn pixels_to_mm(&mut self) -> Transform {
        let r = self.reduced();
        let cw = self.content().0.width();
        let k = f64::from(cw) / f64::from(r.width.max(1));
        Transform::scale(k, k).then(self.content_to_mm())
    }

    fn objects_key(&self, current: &CurrentProperties) -> u64 {
        hash((
            self.reduce_key(),
            format!("{:?}", self.choices),
            self.order.clone(),
            format!("{:?}", self.spec),
            format!("{current:?}"),
        ))
    }

    /// The key of the checks: the objects, the fabric color and the units
    /// of the program (the texts of the checks are in them).
    fn checks_key(&self, current: &CurrentProperties) -> u64 {
        hash((self.objects_key(current), self.fabric, crate::workspace::units()))
    }

    /// The color-area objects (made again when a setting changes).
    pub fn objects(&mut self, current: &CurrentProperties) -> Arc<Vec<SmartObject>> {
        // New colors reset the choices first.
        let r = self.reduced();
        let key = self.objects_key(current);
        if let Some((k, o)) = &self.result
            && *k == key
        {
            return o.clone();
        }
        let order = self.final_order();
        let t = self.pixels_to_mm();
        // The edges of flat art from the picture, not from the pixels of
        // the detail (ADR 0197).
        let content = self.content();
        let (r, t, spec) = smart::with_edges(&content.0, &r, &t, &self.spec);
        let stop = self.stop.clone();
        let stopped = move || stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed));
        let Some(objs) = smart::digitize_until(&r, &t, &self.choices, &order, &spec, current, &stopped) else {
            // The job stopped: no result is kept.
            return Arc::new(Vec::new());
        };
        let objs = Arc::new(objs);
        self.result = Some((key, objs.clone()));
        objs
    }

    fn photo_key(&self) -> u64 {
        hash((
            self.content_key(),
            format!("{:?}", self.photo),
            self.width_mm.map(f64::to_bits),
            self.denoise,
        ))
    }

    /// The photo stitch objects (made again when a setting changes).
    pub fn photo_objects(&mut self) -> Arc<Vec<photo::PhotoObject>> {
        let key = self.photo_key();
        if let Some((k, o)) = &self.photo_result
            && *k == key
        {
            return o.clone();
        }
        let img = emb_art::adjust::median(&self.content().0, self.denoise);
        let t = self.content_to_mm();
        let objs = Arc::new(photo::photo(&img, &t, &self.photo));
        self.photo_result = Some((key, objs.clone()));
        objs
    }

    fn cross_key(&self) -> u64 {
        let g = &self.cross_grid;
        hash((
            self.content_key(),
            format!("{:?} {:?} {:?} {:?}", self.cross, g.origin, g.u, g.v),
            self.width_mm.map(f64::to_bits),
            self.denoise,
        ))
    }

    /// The cross-stitch objects (made again when a setting changes).
    pub fn cross_objects(&mut self) -> Arc<Vec<CrossColor>> {
        let key = self.cross_key();
        if let Some((k, o)) = &self.cross_result
            && *k == key
        {
            return o.clone();
        }
        let img = emb_art::adjust::median(&self.content().0, self.denoise);
        let t = self.content_to_mm();
        let objs = Arc::new(emb_art::cross::cross_stitch(&img, &t, &self.cross_grid, &self.cross));
        self.cross_result = Some((key, objs.clone()));
        objs
    }

    /// The objects that Finish adds, with their thread colors.
    pub fn result(&mut self, current: &CurrentProperties) -> Vec<(Rgb, ObjectKind)> {
        match self.make {
            Make::Areas => {
                let palette = self.reduced().palette.clone();
                self.objects(current)
                    .iter()
                    .map(|o| (palette[o.color as usize], o.kind.clone()))
                    .collect()
            }
            Make::Photo => self.photo_objects().iter().map(|o| (o.color, o.kind.clone())).collect(),
            Make::Cross => self
                .cross_objects()
                .iter()
                .map(|o| (o.color, ObjectKind::CrossStitch(Box::new(o.cross.clone()))))
                .collect(),
        }
    }

    /// The key of the preview picture of `step` (a step after Background):
    /// it changes when the picture changes. Quick: it makes nothing.
    fn preview_key(&self, step: Step, current: &CurrentProperties) -> u64 {
        match step {
            Step::Simplify => hash(("reduced", self.reduce_key())),
            Step::Colors | Step::Stitches => hash(("merged", self.reduce_key(), format!("{:?}", self.choices))),
            // The stitches show on the fabric color.
            _ => match self.make {
                Make::Areas => hash(("result", self.objects_key(current), self.fabric)),
                Make::Photo => hash(("result", self.photo_key(), self.fabric)),
                Make::Cross => hash(("result", self.cross_key(), self.fabric)),
            },
        }
    }

    /// The preview picture of `step` (a step after Background), and whether
    /// to show its pixels sharp. `None` if the job stopped: there are stop
    /// points between the parts of the work and before each object of the
    /// stitch plan.
    fn preview(&mut self, step: Step, current: &CurrentProperties) -> Option<(RgbaImage, bool)> {
        match step {
            Step::Simplify => Some((self.reduced().to_image(), true)),
            Step::Colors | Step::Stitches => {
                let r = self.reduced();
                Some((smart::merge_colors(&r, &self.choices).to_image(), true))
            }
            _ => {
                if self.make == Make::Areas {
                    self.reduced();
                }
                if self.stopped() {
                    return None;
                }
                let objs = self.result(current);
                if self.stopped() {
                    return None;
                }
                let (picture, stitches) = self.stitch_picture(&objs)?;
                if self.make == Make::Areas {
                    let key = self.checks_key(current);
                    let checks = self.checks_of(&objs, &stitches);
                    self.checks = Some((key, Arc::new(checks)));
                }
                Some((picture, false))
            }
        }
    }

    /// The simplified picture, if it is made for the settings as they are
    /// (else a job makes it).
    pub fn ready_reduced(&self) -> Option<Arc<Reduced>> {
        ready(&self.reduced, self.reduce_key())
    }

    /// The photo stitch objects, if they are made for the settings as they are.
    pub fn ready_photo(&self) -> Option<Arc<Vec<photo::PhotoObject>>> {
        ready(&self.photo_result, self.photo_key())
    }

    /// The cross-stitch objects, if they are made for the settings as they are.
    pub fn ready_cross(&self) -> Option<Arc<Vec<CrossColor>>> {
        ready(&self.cross_result, self.cross_key())
    }

    /// The number of objects and of colors that Finish adds, if they are
    /// made for the settings as they are.
    pub fn ready_count(&self, current: &CurrentProperties) -> Option<(usize, usize)> {
        fn count(mut c: Vec<Rgb>) -> usize {
            c.sort_by_key(|c| (c.0, c.1, c.2));
            c.dedup();
            c.len()
        }
        match self.make {
            Make::Areas => {
                let palette = &self.reduced.as_ref()?.1.palette;
                ready(&self.result, self.objects_key(current)).map(|o| {
                    let colors = o
                        .iter()
                        .filter_map(|o| palette.get(o.color as usize).copied())
                        .collect();
                    (o.len(), count(colors))
                })
            }
            Make::Photo => self
                .ready_photo()
                .map(|o| (o.len(), count(o.iter().map(|o| o.color).collect()))),
            Make::Cross => self
                .ready_cross()
                .map(|o| (o.len(), count(o.iter().map(|o| o.color).collect()))),
        }
    }

    /// Takes the results that a job made (`done` is the work state of the
    /// job). The settings stay as they are now: they can have changed while
    /// the job ran. New colors in the simplified picture reset the color
    /// choices and the order, as [`Work::reduced`] does.
    fn adopt(&mut self, done: Work) {
        fn take<T>(slot: &mut Option<(u64, T)>, new: Option<(u64, T)>) {
            if new.is_some() {
                *slot = new;
            }
        }
        let new_colors = done
            .reduced
            .as_ref()
            .is_some_and(|(_, r)| self.reduced.as_ref().is_none_or(|(_, o)| o.palette != r.palette));
        if new_colors {
            self.choices = done.choices;
            self.order = done.order;
        }
        take(&mut self.cleaned, done.cleaned);
        take(&mut self.content, done.content);
        take(&mut self.reduced, done.reduced);
        take(&mut self.result, done.result);
        take(&mut self.photo_result, done.photo_result);
        take(&mut self.cross_result, done.cross_result);
        take(&mut self.checks, done.checks);
    }

    /// The checks of the color-area result, if they are made for the
    /// settings as they are.
    pub fn ready_checks(&self, current: &CurrentProperties) -> Option<Arc<Vec<Check>>> {
        match self.make {
            Make::Areas => ready(&self.checks, self.checks_key(current)),
            Make::Photo | Make::Cross => None,
        }
    }

    /// Changes the settings as `fix` says.
    pub fn apply(&mut self, fix: Fix) {
        match fix {
            Fix::Specks(v) => {
                self.speck_mm2 = v;
                self.auto_detail = false;
            }
            Fix::Detail(v) => {
                // Specks grow with the pixels: with the specks of before, a
                // coarser picture has more small areas and more trims (ADR
                // 0199).
                self.pixel_mm = v;
                self.speck_mm2 = self.speck_mm2.max(smart::SPECK_PX * v * v);
                self.auto_detail = false;
            }
            Fix::Merge(a, b) => {
                if let Some(c) = self.choices.get_mut(a as usize) {
                    c.merge_into = Some(b);
                }
            }
            Fix::LeaveOut(a) => {
                if let Some(c) = self.choices.get_mut(a as usize) {
                    c.keep = false;
                }
            }
            Fix::Overlap(v) => self.spec.overlap_mm = v,
            Fix::NoLayers => self.spec.layer_max_mm2 = 0.0,
            Fix::SatinMax(v) => {
                self.spec.satin_max_mm = v;
                for c in &mut self.choices {
                    if c.stitch == SmartStitch::Satin {
                        c.stitch = SmartStitch::Auto;
                    }
                }
            }
        }
    }

    /// The checks of the color-area result: build-up of thread, trims,
    /// very small objects, long stitches and colors that are almost the
    /// same, each with a fix where one exists.
    fn checks_of(&mut self, objs: &[(Rgb, ObjectKind)], s: &emb_model::StitchDesign) -> Vec<Check> {
        let mut out = Vec::new();
        if let Some(m) = emb_render::density::DensityMap::of(s) {
            let spots = m.hot_spots(self.density_limit);
            if !spots.is_empty() {
                let fix = if self.spec.overlap_mm > 0.1 {
                    Some(Fix::Overlap(0.1))
                } else if self.spec.layer_max_mm2 > 0.0 {
                    Some(Fix::NoLayers)
                } else {
                    None
                };
                out.push(Check {
                    text: crate::i18n::fill(
                        "Thread builds up in {} places (more than {} layers).",
                        &[&spots.len(), &format!("{:.0}", self.density_limit)],
                    ),
                    fix,
                });
            }
        }
        let trims = s.trim_count();
        if trims > MANY_TRIMS {
            // Small areas sew apart, each with its trims: the fix removes
            // them, and keeps the detail of the thin parts. Less detail is
            // for a picture with no small areas and no text, whose small
            // letters it would lose (ADR 0199).
            let specks = self.spec.small_mm2;
            let small = objs
                .iter()
                .filter(|(_, k)| area_mm2(k).is_some_and(|a| a < specks))
                .count();
            let text = objs.iter().any(|(_, k)| matches!(k, ObjectKind::Lettering(_)));
            let coarser = self.pixel_mm * 1.5;
            out.push(if specks > self.speck_mm2 && small >= SMALL_AREAS {
                Check {
                    text: crate::i18n::fill(
                        "{} trims: slow to sew. {} small areas sew apart; without them there are fewer trims.",
                        &[&trims, &small],
                    ),
                    fix: Some(Fix::Specks(specks)),
                }
            } else if !text && coarser <= 3.0 {
                Check {
                    text: crate::i18n::fill("{} trims: slow to sew. Less detail makes fewer areas.", &[&trims]),
                    fix: Some(Fix::Detail(coarser)),
                }
            } else {
                Check {
                    text: crate::i18n::fill("{} trims: slow to sew.", &[&trims]),
                    fix: None,
                }
            });
        }
        let mut d = Design::new("");
        let t = d.add_thread("t", Rgb(0, 0, 0));
        let tiny = objs
            .iter()
            .filter(|(_, k)| {
                let id = d.add_object(t, k.clone());
                d.bbox_of(&[id])
                    .is_some_and(|b| b.width() < TINY_MM && b.height() < TINY_MM)
            })
            .count();
        if tiny > 0 {
            out.push(Check {
                text: crate::i18n::fill(
                    "{} objects smaller than {}: they sew as knots.",
                    &[&tiny, &crate::workspace::units().fmt_dec(TINY_MM, 0)],
                ),
                fix: Some(Fix::Specks((self.speck_mm2 * 2.0).max(2.0))),
            });
        }
        let long = s
            .records
            .windows(2)
            .filter(|w| w[0].kind == StitchKind::Stitch && w[1].kind == StitchKind::Stitch)
            .filter(|w| w[0].pos.distance(w[1].pos) > LONG_MM)
            .count();
        if long > 0 {
            let satins = self.choices.iter().any(|c| c.stitch == SmartStitch::Satin);
            out.push(Check {
                text: crate::i18n::fill(
                    "{} stitches longer than {}: they can catch.",
                    &[&long, &crate::workspace::units().fmt_dec(LONG_MM, 0)],
                ),
                fix: (satins || self.spec.satin_max_mm > 5.0).then_some(Fix::SatinMax(5.0)),
            });
        }
        let r = self.reduced();
        let counts = r.counts();
        let kept = self.final_order();
        for (i, &a) in kept.iter().enumerate() {
            for &b in &kept[i + 1..] {
                let (ca, cb) = (r.palette[a as usize], r.palette[b as usize]);
                if Lab::of(ca).distance(Lab::of(cb)) < NEAR_DE {
                    // The less common color goes into the more common one.
                    let (from, to) = if counts[a as usize] < counts[b as usize] {
                        (a, b)
                    } else {
                        (b, a)
                    };
                    out.push(Check {
                        text: crate::i18n::fill(
                            "Two colors are almost the same ({} and {}).",
                            &[&ca.to_hex(), &cb.to_hex()],
                        ),
                        fix: Some(Fix::Merge(from, to)),
                    });
                }
            }
        }
        // A thread of almost the color of the fabric shows little: the
        // fabric can show there (ADR 0201). With no fabric color, white
        // (most garments, and the picture of the result).
        let fabric = self.fabric.unwrap_or(WHITE);
        for &a in kept.iter().filter(|_| kept.len() > 1) {
            let c = r.palette[a as usize];
            if Lab::of(c).distance(Lab::of(fabric)) < NEAR_DE {
                let hex = c.to_hex();
                let text = if self.fabric.is_some() {
                    crate::i18n::fill(
                        "The thread {} is almost the color of the fabric: it shows little.",
                        &[&hex],
                    )
                } else {
                    crate::i18n::fill(
                        "The thread {} is almost white: on a white fabric it shows little.",
                        &[&hex],
                    )
                };
                out.push(Check {
                    text,
                    fix: Some(Fix::LeaveOut(a)),
                });
            }
        }
        out
    }

    /// A picture of the stitches of `objs`.
    /// Also gives the stitches. `None` if the job stopped.
    fn stitch_picture(&mut self, objs: &[(Rgb, ObjectKind)]) -> Option<(RgbaImage, emb_model::StitchDesign)> {
        let mut d = Design::new("");
        let starts = emb_letter::satin_columns::route_starts(objs.iter().map(|(_, k)| k));
        for ((color, kind), start) in objs.iter().zip(starts) {
            let t = d.thread_for_color(*color);
            let id = d.add_object(t, kind.clone());
            if self.make == Make::Areas
                && let Some(o) = d.object_mut(id)
            {
                o.functions = smart::functions();
                o.start = start;
            }
        }
        let stop = self.stop.clone();
        let stopped = move || stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed));
        let plan = emb_stitch::build_plan_until(&d, &Default::default(), &mut Default::default(), &stopped)?;
        let segs = emb_render::segments(&plan.stitches);
        let width = self.design_width_mm().max(1.0);
        let px_per_mm = (RESULT_PX / width).clamp(2.0, 20.0);
        // The stitches with the surface of the 3D look (ADR 0130).
        let e = emb_render::picture::Embroidery::of_design(
            &d,
            &plan.stitches,
            plan.spans.iter().map(|s| (s.object, s.records.clone())),
            None,
        );
        // No stitch: a small white picture (not `None`: that is a job that
        // stopped).
        let b = emb_render::picture::area_of(&segs, &[], 1.0)
            .unwrap_or_else(|| emb_geom::BBox::new(Point::new(-1.0, -1.0), Point::new(1.0, 1.0)));
        // At most a picture of RESULT_MAX_PIXELS (a very thin or tall picture).
        let px_per_mm = px_per_mm.min((RESULT_MAX_PIXELS / (b.width() * b.height()).max(1e-6)).sqrt());
        let p = e.picture(
            b,
            px_per_mm,
            &emb_render::raster::Look::three_d(None),
            Some(self.fabric.unwrap_or(WHITE)),
            emb_render::picture::FULL_DETAIL,
            &|_| true,
        );
        let img = RgbaImage::from_raw(p.width, p.height, p.rgba).unwrap_or_else(|| RgbaImage::new(1, 1));
        Some((img, plan.stitches))
    }
}

impl AppState {
    /// Picture to design: asks for a picture if the design has no backdrop
    /// yet (it becomes the backdrop), then opens the wizard on it. In the
    /// browser the picture comes in a later frame (an upload), and the
    /// wizard opens then.
    pub fn picture_to_design(&mut self) {
        if self.doc.design().backdrop.is_some() {
            self.open_wizard();
            return;
        }
        crate::dialog::open_then(self.picture_dialog(), self, |st, p| {
            st.load_bitmap(&p, false);
            if st.doc.design().backdrop.is_some() {
                st.open_wizard();
            }
        });
    }

    /// Opens the Picture to design wizard on the backdrop picture.
    pub fn open_wizard(&mut self) {
        match Wizard::new(self.doc.design()) {
            Ok(mut w) => {
                // Cross stitch goes on the grid of the cross-stitch tools.
                w.cross_grid = self.cross_grid();
                w.density_limit = self.settings.density_limit;
                self.wizard = Some(Box::new(w));
            }
            Err(e) => self.message = e,
        }
    }

    /// Adds the objects of the wizard to the design in one undo step, with
    /// threads for their colors (the nearest chart threads when the Threads
    /// panel has a chart).
    pub fn finish_wizard(&mut self, w: &mut Wizard) -> usize {
        w.wait_for_edit();
        w.wait_for_job();
        let current = self.doc.design().current.clone();
        let objs = w.result(&current);
        if objs.is_empty() {
            self.message = tr("Nothing to add: no color is kept, or the picture is all clear.").into();
            return 0;
        }
        let chart: Option<ThreadChart> = self.charts.get(self.chart_index).cloned();
        let (group, hide, areas) = (w.group, w.hide_backdrop, w.make == Make::Areas);
        let fabric = w.fabric_set.then_some(w.fabric);
        // The areas take the threads that the Colors step shows: two
        // different colors get two threads (ADR 0193).
        let picked: std::collections::HashMap<Rgb, usize> = match (&chart, areas) {
            (Some(c), true) => {
                let palette = w.reduced().palette.clone();
                let m = match_threads(&palette, c);
                palette.into_iter().zip(m).filter_map(|(p, k)| Some((p, k?))).collect()
            }
            _ => Default::default(),
        };
        // New lettering suits the fabric of the design, as Lettering from
        // Shapes makes it (ADR 0163, 0195).
        let change = self.doc.design().fabric_change(&self.fabrics);
        let objs: Vec<(Rgb, ObjectKind)> = objs
            .into_iter()
            .map(|(color, kind)| match kind {
                ObjectKind::Lettering(mut l) => {
                    change.satin(&mut l.satin);
                    change.fill(&mut l.fill);
                    emb_letter::relayout_shapes(&mut l);
                    (color, ObjectKind::Lettering(l))
                }
                k => (color, k),
            })
            .collect();
        let ids: Vec<ObjectId> = self.doc.edit(tr("Picture to Design"), |d| {
            let mut threads = std::collections::HashMap::new();
            let mut ids = Vec::new();
            // The columns of a shape keep the direction of their route
            // (ADR 0194).
            let starts = emb_letter::satin_columns::route_starts(objs.iter().map(|(_, k)| k));
            for ((color, kind), start) in objs.into_iter().zip(starts) {
                let t = *threads.entry(color).or_insert_with(|| {
                    let look = chart.as_ref().and_then(|c| {
                        picked
                            .get(&color)
                            .copied()
                            .or_else(|| c.nearest(color))
                            .map(|k| chart_look(c, k))
                    });
                    match look {
                        Some(look) => match d.threads.iter().find(|t| t.color == look.color && !t.borer) {
                            Some(t) => t.id,
                            None => {
                                let id = d.add_thread(look.name.clone(), look.color);
                                if let Some(t) = d.threads.iter_mut().find(|t| t.id == id) {
                                    t.brand = look.brand;
                                    t.code = look.code;
                                    t.kind = look.kind;
                                    t.weight = look.weight;
                                }
                                id
                            }
                        },
                        None => crate::vectors::nearest_thread(d, color),
                    }
                });
                let id = d.add_object(t, kind);
                if areas && let Some(o) = d.object_mut(id) {
                    o.functions = smart::functions();
                    o.start = start;
                }
                ids.push(id);
            }
            if group && ids.len() > 1 {
                let g = d.new_group_id();
                for id in &ids {
                    if let Some(o) = d.object_mut(*id) {
                        o.group = Some(g);
                    }
                }
            }
            if hide && let Some(b) = d.backdrop.as_mut() {
                b.visible = false;
            }
            // The fabric color of the Finish step, if the user set it (ADR
            // 0204).
            if let Some(f) = fabric {
                d.set_background_color(f);
            }
            ids
        });
        self.show_vectors = true;
        let n_ids = ids.len();
        self.message = crate::i18n::fill(
            "Picture to design: {} objects added{}{}. Undo takes them back.",
            &[
                &(ids.len()),
                &(if group && n_ids > 1 {
                    tr(" as a group (Break apart or Ungroup to edit them one by one)")
                } else {
                    ""
                }),
                &(if hide {
                    tr("; the backdrop is hidden (Backdrop panel: Show)")
                } else {
                    ""
                }),
            ],
        );
        let n = ids.len();
        self.selection.set_all(ids);
        n
    }
}

/// Sets the marks under a mark stroke (round stamps along it).
fn stamp_marks(marks: &mut [Mark], w: u32, h: u32, st: &MarkStroke) {
    let m = if st.keep { Mark::Keep } else { Mark::Remove };
    let r = st.radius.max(0.5);
    let mut stamp = |x: f64, y: f64| {
        let (x0, y0) = ((x - r).floor().max(0.0) as u32, (y - r).floor().max(0.0) as u32);
        let (x1, y1) = (
            ((x + r).ceil().max(0.0) as u32).min(w),
            ((y + r).ceil().max(0.0) as u32).min(h),
        );
        for py in y0..y1 {
            for px in x0..x1 {
                let (dx, dy) = (f64::from(px) + 0.5 - x, f64::from(py) + 0.5 - y);
                if dx * dx + dy * dy <= r * r {
                    marks[(py * w + px) as usize] = m;
                }
            }
        }
    };
    let pts = &st.points;
    if let Some(&(x, y)) = pts.first() {
        stamp(x, y);
    }
    for seg in pts.windows(2) {
        let ((ax, ay), (bx, by)) = (seg[0], seg[1]);
        let n = ((bx - ax).hypot(by - ay) / (r / 2.0)).ceil().max(1.0) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            stamp(ax + (bx - ax) * t, ay + (by - ay) * t);
        }
    }
}

/// The area of a fill or a satin column, mm² (`None` for other objects).
fn area_mm2(kind: &ObjectKind) -> Option<f64> {
    let ring_area = |pts: &[Point]| emb_geom::region::ring_signed_area(pts).abs();
    let rings = |p: &emb_geom::Path| -> f64 { p.flatten(0.05).iter().map(|l| ring_area(&l.points)).sum() };
    match kind {
        ObjectKind::Fill { outer, holes, .. } => Some(rings(outer) - holes.iter().map(rings).sum::<f64>()),
        ObjectKind::Satin { geometry, .. } => {
            let a: Vec<Point> = geometry
                .rail_a
                .flatten(0.05)
                .into_iter()
                .flat_map(|l| l.points)
                .collect();
            let b: Vec<Point> = geometry
                .rail_b
                .flatten(0.05)
                .into_iter()
                .flat_map(|l| l.points)
                .collect();
            let ring: Vec<Point> = a.into_iter().chain(b.into_iter().rev()).collect();
            Some(ring_area(&ring))
        }
        _ => None,
    }
}

/// A light and dark checker under a picture with clear parts (only the
/// part of `rect` in `clip` is drawn).
fn checker(painter: &egui::Painter, rect: Rect, clip: Rect) {
    let s = 10.0;
    let shown = rect.intersect(clip);
    if !shown.is_positive() {
        return;
    }
    painter.rect_filled(shown, 0.0, Color32::from_gray(235));
    let (i0, j0) = (
        ((shown.min.x - rect.min.x) / s).floor() as i32,
        ((shown.min.y - rect.min.y) / s).floor() as i32,
    );
    let (i1, j1) = (
        ((shown.max.x - rect.min.x) / s).ceil() as i32,
        ((shown.max.y - rect.min.y) / s).ceil() as i32,
    );
    for j in j0..j1 {
        for i in i0..i1 {
            if (i + j) % 2 == 1 {
                let r = Rect::from_min_size(rect.min + vec2(i as f32 * s, j as f32 * s), vec2(s, s)).intersect(shown);
                painter.rect_filled(r, 0.0, Color32::from_gray(200));
            }
        }
    }
}

fn swatch(ui: &mut egui::Ui, c: Rgb) {
    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color32(c));
    ui.painter().rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, Color32::GRAY),
        egui::StrokeKind::Inside,
    );
}

/// What the buttons of the wizard did.
enum Done {
    No,
    Cancel,
    Finish,
}

/// Shows the wizard window while it is open. An error in the wizard
/// closes it with a message; the program goes on (ADR 0077).
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if st.wizard.is_none() {
        return;
    }
    guarded(st, |st| show_window(ctx, st));
}

/// Runs `f`; if it panics, the wizard closes with a message.
fn guarded(st: &mut AppState, f: impl FnOnce(&mut AppState)) {
    let shown = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut *st)));
    if shown.is_err() {
        st.wizard = None;
        st.message =
            tr("The Picture to Design wizard stopped because of an error. Try less detail or a smaller picture.")
                .into();
    }
}

fn show_window(ctx: &egui::Context, st: &mut AppState) {
    let Some(mut w) = st.wizard.take() else { return };
    // Another picture was loaded: start again with it.
    let data = st.doc.design().backdrop.as_ref().map(|b| b.data.clone());
    if data.is_some_and(|d| !Arc::ptr_eq(&d, &w.data)) {
        match Wizard::new(st.doc.design()) {
            Ok(n) => w = Box::new(n),
            Err(e) => {
                st.message = e;
                return;
            }
        }
    }
    // The picture can move or get another width while the window is open.
    if let Some(b) = st.doc.design().backdrop.as_ref() {
        w.follow_place(b);
    }
    w.follow_chart(st.charts.get(st.chart_index));
    // The fabric color follows the design until the user sets it here.
    if !w.fabric_set {
        w.fabric = st.doc.design().background;
    }
    let current = st.doc.design().current.clone();
    let mut open = true;
    let mut done = Done::No;
    // At least 860 x 560 points, but not more than a small screen has.
    let screen = ctx.content_rect().size();
    crate::kit::Window::new(tr("Picture to Design"))
        .id(egui::Id::new("Picture to Design"))
        .open(&mut open)
        .default_size([1000.0, 660.0])
        .min_size([860.0f32.min(screen.x - 40.0), 560.0f32.min(screen.y - 40.0)])
        .resizable(true)
        .fit_screen(ctx)
        .show(ctx, |ui| {
            // The steps (on more than one line in a narrow window).
            ui.horizontal_wrapped(|ui| {
                let steps = w.steps();
                for (i, &s) in steps.iter().enumerate() {
                    let label = format!("{} {}", i + 1, s.name());
                    if ui.selectable_label(w.step == s, label).clicked() {
                        w.step = s;
                    }
                    if i + 1 < steps.len() {
                        ui.weak("›");
                    }
                }
            });
            ui.separator();
            let avail = ui.available_size();
            let bottom = 36.0;
            let height = (avail.y - bottom).max(200.0);
            if avail.x < TWO_COLUMNS {
                // A narrow window (a tablet held upright): the controls
                // over the result, in one column that scrolls (ADR 0186).
                egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    controls(ui, st, &mut w, &current, true);
                    ui.separator();
                    let side = ui.available_width();
                    preview(ui, &mut w, vec2(side, side.min(height)), &current);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(290.0, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.set_width(280.0);
                            controls(ui, st, &mut w, &current, false);
                        });
                    });
                    ui.separator();
                    let size = vec2(ui.available_width(), height);
                    preview(ui, &mut w, size, &current);
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                if crate::kit::button(ui, tr("Cancel")).clicked() {
                    done = Done::Cancel;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (i, steps) = (w.index(), w.steps());
                    if w.step == Step::Finish {
                        if crate::kit::main_button(ui, !w.finish, tr("Finish")).clicked() {
                            w.finish = true;
                        }
                    } else if ui.button(tr("Next ›")).clicked() {
                        w.go_on();
                    }
                    if i > 0 && ui.button(tr("‹ Back")).clicked() {
                        w.step = steps[i - 1];
                    }
                    if w.working()
                        && ui
                            .button(tr("Stop"))
                            .on_hover_text(tr(
                                "Stops the preview that is made now. Change a setting to make it again.",
                            ))
                            .clicked()
                    {
                        w.stop_job();
                    }
                    ui.weak(&w.note);
                });
            });
        });
    // Finish waits for the job in the background: the window stays usable.
    if w.finish && w.step == Step::Finish {
        if w.working() || w.editing() {
            ctx.request_repaint_after(crate::clock::Duration::from_millis(30));
        } else {
            w.finish = false;
            done = Done::Finish;
        }
    } else {
        w.finish = false;
    }
    match done {
        Done::Cancel => {
            take_back_picture(st, &w);
            return;
        }
        Done::Finish => {
            if st.finish_wizard(&mut w) > 0 {
                return;
            }
        }
        Done::No => {}
    }
    if open {
        st.wizard = Some(w);
    } else {
        take_back_picture(st, &w);
    }
}

/// Cancel: the picture that Import put in the design for the wizard goes,
/// if nothing changed since.
fn take_back_picture(st: &mut AppState, w: &Wizard) {
    if w.imported == Some(st.doc.state_id()) {
        st.undo();
    }
}

/// A window narrower than this (points) has the controls over the result,
/// not at its side: the controls take 290 points, and a result narrower
/// than 300 is too small to see.
const TWO_COLUMNS: f32 = 590.0;

/// A slider for a design value, as the other windows have them.
fn slider<'a>(
    v: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    text: &str,
) -> crate::number_field::SliderField<'a> {
    crate::workspace::slider(v, range)
        .clamping(egui::SliderClamping::Edits)
        .text(text)
}

/// The design width (shared by the color-area and photo steps).
fn width_row(ui: &mut egui::Ui, w: &mut Wizard) {
    let natural = w.natural_width_mm();
    let mut width = w.design_width_mm();
    ui.horizontal(|ui| {
        ui.label(tr("Design width"));
        if ui
            .add(
                crate::workspace::drag(&mut width)
                    .range(5.0..=1000.0)
                    .clamp_existing_to_range(false)
                    .speed(0.5)
                    .fixed_decimals(1)
                    .length(),
            )
            .changed()
        {
            w.width_mm = Some(width);
        }
    });
    let (cw, ch) = w.content().0.dimensions();
    ui.weak(crate::i18n::fill(
        "Height {}. As on the backdrop: {}.",
        &[
            &crate::workspace::units().fmt_dec(width * f64::from(ch) / f64::from(cw.max(1)), 1),
            &crate::workspace::units().fmt_dec(natural, 1),
        ],
    ));
}

/// The controls of the step of `w`; `below`: the result is under them (a
/// narrow window), not at their right.
fn controls(ui: &mut egui::Ui, st: &mut AppState, w: &mut Wizard, current: &CurrentProperties, below: bool) {
    match w.step {
        Step::Picture => {
            ui.label(if below {
                tr("This wizard turns the picture into embroidery, step by step. Each step shows its result below.")
            } else {
                tr("This wizard turns the picture into embroidery, step by step. Each step shows its result on the right.")
            });
            ui.add_space(6.0);
            let (pw, ph) = w.source.dimensions();
            let width = w.mm_per_px * f64::from(pw);
            ui.label(crate::i18n::fill(
                "Picture: {} × {} px, {} wide.",
                &[&pw, &ph, &crate::workspace::units().fmt_dec(width, 0)],
            ));
            if ui.button(tr("Choose another picture…")).clicked() {
                st.replace_bitmap_dialog();
            }
            ui.add_space(8.0);
            ui.strong(tr("Make"));
            ui.radio_value(&mut w.make, Make::Areas, tr("Color areas (a logo, a drawing)"))
                .on_hover_text(tr("Flat areas of a few colors: fills, satins and outlines."));
            ui.radio_value(&mut w.make, Make::Photo, tr("Photo stitch (a portrait, a photo)"))
                .on_hover_text(tr(
                    "Rows or scribbles whose density follows the light and dark of the picture.",
                ));
            ui.radio_value(&mut w.make, Make::Cross, tr("Cross stitch (a chart of crosses)"))
                .on_hover_text(tr(
                    "A cross in each cell of a grid, in a few thread colors. Print the chart with Specialty > Chart.",
                ));
            ui.add_space(6.0);
            ui.weak(tr("Then remove the background. Crop the picture first (Artwork > Picture) if only a part of it is wanted."));
        }
        Step::Background => {
            ui.strong(tr("Smart"));
            ui.horizontal_wrapped(|ui| {
                crate::kit::choice(
                    ui,
                    &mut w.tool,
                    &[
                        (
                            BgTool::Subject,
                            tr("Cut out subject"),
                            tr("Drag a box round the subject: the background goes."),
                        ),
                        (
                            BgTool::MarkKeep,
                            tr("Mark keep"),
                            tr("Paint over parts of the subject that went: they come back."),
                        ),
                        (
                            BgTool::MarkRemove,
                            tr("Mark remove"),
                            tr("Paint over background that stayed: it goes, and so do colors like it next to it."),
                        ),
                    ],
                );
            });
            ui.strong(tr("By Color"));
            crate::kit::choice(ui, &mut w.tool, &[(BgTool::Click, tr("Click a color"), "")]);
            ui.strong(tr("By hand"));
            crate::kit::choice(
                ui,
                &mut w.tool,
                &[
                    (BgTool::Erase, tr("Erase brush"), ""),
                    (BgTool::Restore, tr("Restore brush"), ""),
                    (BgTool::Box, tr("Box"), ""),
                    (BgTool::Lasso, tr("Lasso"), ""),
                ],
            );
            ui.separator();
            match w.tool {
                BgTool::Subject => {
                    ui.label(tr(
                        "Drag a box round the subject, with a little background all round it.",
                    ));
                    ui.weak(tr(
                        "Then use Mark keep and Mark remove where the edge is wrong: each mark cuts again.",
                    ));
                }
                BgTool::MarkKeep | BgTool::MarkRemove => {
                    ui.label(if w.tool == BgTool::MarkKeep {
                        tr("Paint a line over parts of the subject that went. Keep marks stay.")
                    } else {
                        tr("Paint a line over background that stayed. Remove marks go.")
                    });
                    ui.add(
                        slider(&mut w.brush_mm, 0.5..=40.0, tr("Brush"))
                            .logarithmic(true)
                            .length(),
                    );
                }
                BgTool::Box | BgTool::Lasso => {
                    ui.label(if w.tool == BgTool::Box {
                        tr("Drag a box over the picture.")
                    } else {
                        tr("Drag round a part of the picture.")
                    });
                    crate::kit::choice(
                        ui,
                        &mut w.shape_action,
                        &[
                            (ShapeAction::EraseInside, tr("Erase inside"), ""),
                            (ShapeAction::EraseOutside, tr("Keep only inside"), ""),
                            (ShapeAction::RestoreInside, tr("Restore inside"), ""),
                        ],
                    );
                }
                BgTool::Click => {
                    ui.label(tr("Click the picture to remove a color (it shows as a checker)."));
                    crate::kit::choice(
                        ui,
                        &mut w.connected,
                        &[
                            (true, tr("Only the area I click"), ""),
                            (false, tr("This color everywhere"), ""),
                        ],
                    );
                    ui.add(slider(&mut w.tolerance, 1.0..=60.0, tr("Tolerance")))
                        .on_hover_text(tr(
                            "How different a color can be and still go. More: also the shades of the color.",
                        ));
                }
                BgTool::Erase | BgTool::Restore => {
                    ui.label(if w.tool == BgTool::Erase {
                        tr("Paint over the parts to remove (hair edges, noise round a person).")
                    } else {
                        tr("Paint over the parts to bring back from the picture.")
                    });
                    ui.add(
                        slider(&mut w.brush_mm, 0.5..=40.0, tr("Brush"))
                            .logarithmic(true)
                            .length(),
                    );
                }
            }
            if ui
                .add_enabled(!w.editing(), egui::Button::new(tr("Remove the edge color")))
                .on_hover_text(tr(
                    "Removes the most common color at the edges of the picture, where it touches the edges. \
                     A wall that shades slowly goes too.",
                ))
                .clicked()
            {
                w.remove_edges();
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!w.history.is_empty() && !w.editing(), egui::Button::new(tr("Undo")))
                    .clicked()
                {
                    w.undo();
                }
                if ui
                    .add_enabled(
                        !w.history.is_empty() && !w.editing(),
                        egui::Button::new(tr("Start again")),
                    )
                    .clicked()
                {
                    w.start_again();
                }
            });
            ui.separator();
            ui.strong(tr("Clean up"));
            ui.horizontal(|ui| {
                ui.label(tr("Shrink the edge by"));
                ui.add(
                    crate::workspace::drag(&mut w.shrink_px)
                        .range(0..=10)
                        .clamp_existing_to_range(false)
                        .suffix(" px"),
                )
                .on_hover_text(tr(
                    "Clears a band at the edge of the cut-out: the mixed colors of the old background.",
                ));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Remove bits under"));
                ui.add(
                    crate::workspace::drag(&mut w.bits_mm2)
                        .range(0.0..=500.0)
                        .clamp_existing_to_range(false)
                        .speed(0.2)
                        .fixed_decimals(1)
                        .area(),
                )
                .on_hover_text(tr(
                    "Removes small bits of background that stay, and fills small holes in the subject.",
                ));
            });
            ui.checkbox(&mut w.trim, tr("Cut off clear edges"));
            ui.separator();
            ui.checkbox(&mut w.show_removed, tr("Show removed parts faintly"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Fit")).clicked() {
                    w.zoom = 1.0;
                    w.pan = Vec2::ZERO;
                }
                ui.weak(crate::i18n::fill(
                    "Scroll: zoom. Right or middle drag: pan. {}: undo.",
                    &[&crate::shortcuts::said(crate::ribbon::Cmd::Undo)],
                ));
            });
        }
        Step::Simplify => {
            width_row(ui, w);
            w.follow_detail();
            if ui
                .add(
                    slider(&mut w.pixel_mm, 0.1..=3.0, tr("Detail (the size of a pixel)"))
                        .logarithmic(true)
                        .length_decimals(2),
                )
                .on_hover_text(tr("Smaller: more detail. Larger: simpler shapes, fewer small areas."))
                .changed()
            {
                w.auto_detail = false;
            }
            if w.auto_detail {
                ui.weak(tr(
                    "Auto: the detail of the thin parts of the picture (small letters and the gaps between them).",
                ));
            }
            let (px, py) = w.detail_px();
            ui.weak(crate::i18n::fill(
                "The picture is {} × {} pixels at this detail.",
                &[&px, &py],
            ));
            ui.horizontal(|ui| {
                ui.label(tr("Colors"));
                if ui
                    .add(
                        crate::workspace::drag(&mut w.colors)
                            .range(1..=MAX_COLORS)
                            .clamp_existing_to_range(false),
                    )
                    .changed()
                {
                    w.auto_colors = false;
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Remove specks under"));
                if ui
                    .add(
                        crate::workspace::drag(&mut w.speck_mm2)
                            .range(0.0..=100.0)
                            .clamp_existing_to_range(false)
                            .speed(0.1)
                            .fixed_decimals(1)
                            .area(),
                    )
                    .changed()
                {
                    w.auto_detail = false;
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Smooth noise"));
                ui.add(
                    crate::workspace::drag(&mut w.denoise)
                        .range(0..=3)
                        .clamp_existing_to_range(false),
                )
                .on_hover_text(tr(
                    "A median of the pixels round each pixel: removes grain and keeps edges. 0: off.",
                ));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Even out"));
                ui.add(
                    crate::workspace::drag(&mut w.smooth)
                        .range(0..=3)
                        .clamp_existing_to_range(false),
                )
                .on_hover_text(tr(
                    "Edge-preserving smoothing before the colors are found: flat areas get even (JPEG blocks, the grain of a scan) and the edges stay sharp. 0: off.",
                ));
            });
            ui.checkbox(&mut w.clean_edges, tr("Clean edges"));
            let chart = st.charts.get(st.chart_index);
            let mut use_chart = w.chart.is_some();
            let label = match chart {
                Some(c) => crate::i18n::fill("Colors from the thread chart ({})", &[&c.name]),
                None => tr("Colors from the thread chart").into(),
            };
            if ui
                .add_enabled(chart.is_some(), egui::Checkbox::new(&mut use_chart, label))
                .on_hover_text(tr(
                    "The colors are threads of the chart of the Threads panel. Two colors that go to one thread are one color.",
                ))
                .changed()
            {
                w.chart = chart.filter(|_| use_chart).map(chart_colors);
            }
        }
        Step::Colors => {
            ui.label(tr(
                "Untick a color to leave it out (no stitches), or merge it into another color.",
            ));
            let Some(r) = w.ready_reduced() else {
                ui.weak(tr("Working…"));
                return;
            };
            let counts = r.counts();
            let total = counts.iter().sum::<usize>().max(1);
            let chart = st.charts.get(st.chart_index);
            let matched = chart.map(|c| match_threads(&r.palette, c));
            let n = r.palette.len().min(w.choices.len());
            // The name of each color: the nearest chart thread, or its hex code.
            let names: Vec<String> = (0..n)
                .map(|i| {
                    matched
                        .as_ref()
                        .and_then(|m| m[i])
                        .zip(chart)
                        .map_or(r.palette[i].to_hex(), |(k, ch)| chart_look(ch, k).name)
                })
                .collect();
            for i in 0..n {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut w.choices[i].keep, "");
                    swatch(ui, r.palette[i]);
                    ui.label(format!("{:.0}%", 100.0 * counts[i] as f64 / total as f64));
                    ui.label(&names[i]);
                });
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.label(tr("Merge into"));
                    let sel = w.choices[i].merge_into;
                    egui::ComboBox::from_id_salt(("wizard_merge", i))
                        .selected_text(sel.map_or("—".to_string(), |t| names[t as usize].clone()))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut w.choices[i].merge_into, None, "—");
                            for t in (0..n as u16).filter(|t| *t as usize != i) {
                                ui.horizontal(|ui| {
                                    swatch(ui, r.palette[t as usize]);
                                    ui.selectable_value(&mut w.choices[i].merge_into, Some(t), &names[t as usize]);
                                });
                            }
                        });
                });
            }
        }
        Step::Stitches => {
            ui.label(tr(
                "The stitch of each color, in sew order (the first sews first, under the others).",
            ));
            let Some(r) = w.ready_reduced() else {
                ui.weak(tr("Working…"));
                return;
            };
            let order = w.final_order();
            for (k, &c) in order.iter().enumerate() {
                ui.horizontal(|ui| {
                    swatch(ui, r.palette[c as usize]);
                    let choice = &mut w.choices[c as usize];
                    egui::ComboBox::from_id_salt(("wizard_stitch", c))
                        .selected_text(tr(choice.stitch.name()))
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for s in SmartStitch::ALL {
                                ui.selectable_value(&mut choice.stitch, s, tr(s.name()));
                            }
                        });
                    let up = egui::Button::new(egui_phosphor::regular::ARROW_UP).small();
                    if ui.add_enabled(k > 0, up).on_hover_text(tr("Sew earlier")).clicked() {
                        move_color(&mut w.order, c, order[k - 1]);
                    }
                    let down = egui::Button::new(egui_phosphor::regular::ARROW_DOWN).small();
                    if ui
                        .add_enabled(k + 1 < order.len(), down)
                        .on_hover_text(tr("Sew later"))
                        .clicked()
                    {
                        move_color(&mut w.order, c, order[k + 1]);
                    }
                });
            }
            ui.separator();
            let s = &mut w.spec;
            ui.add(slider(&mut s.overlap_mm, 0.0..=1.5, tr("Overlap")).length_decimals(2))
                .on_hover_text(tr(
                    "Fills grow by half of this, so colors that touch overlap and no fabric shows between them.",
                ));
            ui.add(slider(&mut s.satin_max_mm, 1.0..=10.0, tr("Auto satin up to")).length_decimals(1))
                .on_hover_text(tr(
                    "Auto makes a satin of a long area narrower than this; other areas get a fill.",
                ));
            ui.add(slider(&mut s.layer_max_mm2, 0.0..=200.0, tr("Details on top up to")).fixed_decimals(0).area())
                .on_hover_text(tr(
                    "A detail inside an area up to this size sews on top of the area, and the area has no hole there. 0: each detail is a hole.",
                ));
            ui.add(slider(&mut s.small_mm2, 0.0..=20.0, tr("Small areas under")).fixed_decimals(1).area())
                .on_hover_text(tr(
                    "Auto makes an area smaller than this a satin, or a run if it is very narrow; a fill this small has no underlay.",
                ));
            ui.checkbox(&mut s.fill_angles, tr("Fill along each area"))
                .on_hover_text(tr(
                    "Each fill sews along the long side of its area, and fills that touch get angles 30° or more apart. Off: the fill angle of the current settings.",
                ));
            ui.checkbox(&mut s.text, tr("Text as lettering")).on_hover_text(tr(
                "A line of letters of a color with Auto becomes lettering from shapes: satin columns along the strokes of each letter, with few trims. Off: each letter is an area.",
            ));
            ui.add(slider(&mut s.trace.tolerance_px, 0.2..=3.0, tr("Smoothing (px)")));
            ui.add(slider(&mut s.trace.corner_deg, 20.0..=150.0, tr("Corners (°)")));
        }
        Step::Photo => {
            width_row(ui, w);
            let p = &mut w.photo;
            egui::ComboBox::from_label(tr("Style"))
                .selected_text(tr(p.style.name()))
                .show_ui(ui, |ui| {
                    for s in PhotoStyle::ALL {
                        ui.selectable_value(&mut p.style, s, tr(s.name()));
                    }
                });
            let spacing = if p.style == PhotoStyle::Scribble {
                tr("Point spacing")
            } else {
                tr("Row spacing")
            };
            ui.add(slider(&mut p.row_mm, 0.5..=4.0, spacing).length_decimals(2))
                .on_hover_text(tr("Smaller: more detail and more stitches."));
            if p.style != PhotoStyle::Scribble {
                ui.add(slider(&mut p.angle_deg, -90.0..=90.0, tr("Row angle (°)")).fixed_decimals(0));
            }
            ui.add(slider(&mut p.contrast, 0.5..=3.0, tr("Contrast")).fixed_decimals(2));
            ui.add(slider(&mut p.brightness, -0.5..=0.5, tr("Brightness")).fixed_decimals(2));
            match p.style {
                PhotoStyle::ColorRows => {
                    ui.horizontal(|ui| {
                        ui.label(tr("Thread colors"));
                        ui.add(
                            crate::workspace::drag(&mut p.colors)
                                .range(2..=8)
                                .clamp_existing_to_range(false),
                        );
                    });
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.label(tr("Thread"));
                        crate::color_pick::button(ui, &mut p.thread);
                    });
                }
            }
            ui.horizontal(|ui| {
                ui.label(tr("Smooth noise"));
                ui.add(
                    crate::workspace::drag(&mut w.denoise)
                        .range(0..=3)
                        .clamp_existing_to_range(false),
                );
            });
            let Some(objs) = w.ready_photo() else {
                ui.weak(tr("Working…"));
                return;
            };
            let n: usize = objs
                .iter()
                .map(|o| match &o.kind {
                    ObjectKind::Stitches { path, .. } => path.points().count(),
                    _ => 0,
                })
                .sum();
            let k = objs.len();
            ui.weak(crate::i18n::fill(
                "About {} stitches in {} color{}.",
                &[&n, &k, &(if k == 1 { "" } else { "s" })],
            ));
        }
        Step::Cross => {
            width_row(ui, w);
            let mut mm = w.cross_grid.cell_mm();
            ui.horizontal(|ui| {
                ui.label(tr("Cell size"));
                let changed = ui
                    .add(
                        crate::workspace::drag(&mut mm)
                            .range(emb_model::cross::MIN_CELL_MM..=emb_model::cross::MAX_CELL_MM)
                            .speed(0.05)
                            .max_decimals(2)
                            .clamp_existing_to_range(false)
                            .length(),
                    )
                    .changed();
                if (changed | crate::cross::cell_menu(ui, &mut mm)) && (mm - w.cross_grid.cell_mm()).abs() > 1e-9 {
                    w.cross_grid.set_cell_mm(mm);
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Thread colors"));
                ui.add(
                    crate::workspace::drag(&mut w.cross.colors)
                        .range(2..=32)
                        .clamp_existing_to_range(false),
                );
            });
            ui.checkbox(&mut w.cross.partial, tr("Three-quarter crosses at the edges"))
                .on_hover_text(tr(
                    "Cells at a slanted edge get a three-quarter cross, so the edge is smoother.",
                ));
            ui.horizontal(|ui| {
                ui.label(tr("Smooth noise"));
                ui.add(
                    crate::workspace::drag(&mut w.denoise)
                        .range(0..=3)
                        .clamp_existing_to_range(false),
                );
            });
            let Some(objs) = w.ready_cross() else {
                ui.weak(tr("Working…"));
                return;
            };
            let cells: usize = objs.iter().map(|o| o.cross.cells.len()).sum();
            let (cw, ch) = objs
                .iter()
                .filter_map(|o| o.cross.bbox())
                .reduce(emb_geom::BBox::union)
                .map_or((0.0, 0.0), |b| (b.width() / mm, b.height() / mm));
            ui.weak(crate::i18n::fill(
                "{} × {} cells: {} crosses in {} color{}.",
                &[
                    &format!("{:.0}", cw),
                    &format!("{:.0}", ch),
                    &cells,
                    &(objs.len()),
                    &(if objs.len() == 1 { "" } else { "s" }),
                ],
            ));
        }
        Step::Finish => {
            match w.ready_count(current) {
                Some((objects, colors)) => {
                    ui.label(crate::i18n::fill("{} objects in {} colors.", &[&objects, &colors]));
                }
                None => {
                    ui.weak(tr("Working…"));
                }
            }
            ui.weak(tr("The picture shows the stitches. Go back to change a step."));
            // The fabric color of the design (ADR 0204): the picture shows
            // the stitches on it, the checks use it, and Finish gives it to
            // the design.
            ui.horizontal(|ui| {
                ui.label(tr("Fabric color"));
                let mut c = w.fabric.unwrap_or(WHITE);
                let resp = crate::color_pick::button(ui, &mut c).on_hover_text(tr(
                    "The color of the garment: the picture shows the stitches on it, and the checks find threads of almost this color. Finish gives it to the design.",
                ));
                if crate::a11y::named(resp, tr("Fabric color")).changed() {
                    w.fabric = Some(c);
                    w.fabric_set = true;
                }
                if w.fabric.is_none() {
                    ui.weak(tr("Not set: white"));
                } else if ui
                    .small_button(tr("Not set"))
                    .on_hover_text(tr("The design has no fabric color, as before."))
                    .clicked()
                {
                    w.fabric = None;
                    w.fabric_set = true;
                }
            });
            if let Some(checks) = w.ready_checks(current) {
                ui.add_space(6.0);
                if checks.is_empty() {
                    ui.label(tr("The checks found no problem."));
                } else {
                    ui.strong(tr("Checks"));
                }
                let mut fix = None;
                for (i, c) in checks.iter().enumerate() {
                    ui.label(format!("{} {}", egui_phosphor::regular::WARNING, c.text));
                    if let Some(f) = c.fix
                        && ui
                            .push_id(("wizard_fix", i), |ui| ui.small_button(f.label()))
                            .inner
                            .clicked()
                    {
                        fix = Some(f);
                    }
                }
                if let Some(f) = fix {
                    w.apply(f);
                    w.note = tr("Settings changed: the stitches are made again.").into();
                }
                ui.add_space(6.0);
            }
            ui.checkbox(&mut w.group, tr("Group the objects"));
            ui.checkbox(&mut w.hide_backdrop, tr("Hide the backdrop picture"));
        }
    }
}

/// Moves color `c` to the place of color `other` in `order` (they swap).
fn move_color(order: &mut [u16], c: u16, other: u16) {
    let (Some(i), Some(j)) = (
        order.iter().position(|&x| x == c),
        order.iter().position(|&x| x == other),
    ) else {
        return;
    };
    order.swap(i, j);
}

/// The picture of the current step, fitted in `size`, with zoom and pan.
/// In the Background step a press on the picture uses the tool.
fn preview(ui: &mut egui::Ui, w: &mut Wizard, size: egui::Vec2, current: &CurrentProperties) {
    let tex = w.texture(ui.ctx(), current);
    let [tw, th] = tex.size();
    let img = vec2(tw as f32, th as f32);
    let (outer, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    if w.view_step != w.step {
        (w.zoom, w.pan, w.view_step) = (1.0, Vec2::ZERO, w.step);
    }
    // Scroll zooms about the pointer; a right or middle drag pans.
    if let Some(p) = resp.hover_pos() {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 {
            let old = w.zoom;
            w.zoom = (w.zoom * (s * 0.003).exp()).clamp(1.0, 40.0);
            let c = outer.center() + w.pan;
            w.pan += (p - c) * (1.0 - w.zoom / old);
        }
    }
    if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
        w.pan += resp.drag_delta();
    }
    let fit = (outer.width() / img.x).min(outer.height() / img.y).min(8.0);
    let rect = Rect::from_center_size(outer.center() + w.pan, img * fit * w.zoom);
    let painter = ui.painter_at(outer);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    checker(&painter, rect, outer);
    if w.step == Step::Background && w.show_removed {
        let s = w.work.source.clone();
        let src = w
            .source_tex
            .get_or_insert_with(|| {
                let c = ColorImage::from_rgba_unmultiplied([s.width() as usize, s.height() as usize], s.as_raw());
                crate::resources::load_texture(ui.ctx(), "picture-wizard-source", c, TextureOptions::LINEAR)
            })
            .clone();
        painter.image(src.id(), rect, uv, Color32::from_white_alpha(70));
    }
    painter.image(tex.id(), rect, uv, Color32::WHITE);
    if w.working() || w.editing() {
        let at = outer.left_top() + vec2(8.0, 8.0);
        let text = painter.layout_no_wrap(tr("Working…").into(), egui::FontId::proportional(14.0), Color32::WHITE);
        let back = Rect::from_min_size(at, text.size()).expand(4.0);
        painter.rect_filled(back, 4.0, Color32::from_black_alpha(160));
        painter.galley(at, text, Color32::WHITE);
    }
    if w.step != Step::Background {
        return;
    }
    if w.editing() {
        // No other change of the picture until this one is done.
        w.drag.clear();
        return;
    }
    let (cw, ch) = w.cut.dimensions();
    let to_px = |p: egui::Pos2| {
        (
            f64::from((p.x - rect.min.x) / rect.width()) * f64::from(cw),
            f64::from((p.y - rect.min.y) / rect.height()) * f64::from(ch),
        )
    };
    let to_screen = |(x, y): (f64, f64)| {
        pos2(
            rect.min.x + (x / f64::from(cw)) as f32 * rect.width(),
            rect.min.y + (y / f64::from(ch)) as f32 * rect.height(),
        )
    };
    let px_to_screen = rect.width() / cw as f32;
    // The marks of the cut-out.
    let strokes = w.subject.iter().flat_map(|s| s.strokes.iter()).chain(w.mark.iter());
    for st in strokes {
        let color = if st.keep {
            Color32::from_rgba_unmultiplied(40, 200, 60, 140)
        } else {
            Color32::from_rgba_unmultiplied(230, 40, 40, 140)
        };
        let pts: Vec<egui::Pos2> = st.points.iter().map(|p| to_screen(*p)).collect();
        let width = (2.0 * st.radius) as f32 * px_to_screen;
        if pts.len() == 1 {
            painter.circle_filled(pts[0], width / 2.0, color);
        } else {
            painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
        }
    }
    // The box of the cut-out.
    if let Some(r) = w.subject.as_ref().and_then(|s| s.rect) {
        let b = Rect::from_two_pos(to_screen((r[0], r[1])), to_screen((r[2], r[3])));
        painter.rect_stroke(
            b,
            0.0,
            egui::Stroke::new(1.0, Color32::from_rgb(80, 160, 255)),
            egui::StrokeKind::Middle,
        );
    }
    let primary = |r: &egui::Response| r.dragged_by(PointerButton::Primary);
    // A drag starts after the pointer moves a little: its first point is
    // where the button went down.
    let origin = resp
        .drag_started_by(PointerButton::Primary)
        .then(|| ui.input(|i| i.pointer.press_origin()))
        .flatten();
    match w.tool {
        BgTool::Click => {
            let resp = resp.on_hover_cursor(egui::CursorIcon::Crosshair);
            if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
                && rect.contains(p)
            {
                let (x, y) = to_px(p);
                w.remove_at((x as u32).min(cw - 1), (y as u32).min(ch - 1));
            }
        }
        BgTool::Erase | BgTool::Restore | BgTool::MarkKeep | BgTool::MarkRemove => {
            let mark = matches!(w.tool, BgTool::MarkKeep | BgTool::MarkRemove);
            // The brush outline under the pointer.
            if let Some(p) = resp.hover_pos() {
                let r = w.brush_radius_px() as f32 * px_to_screen;
                let c = match w.tool {
                    BgTool::MarkKeep => Color32::from_rgb(40, 200, 60),
                    BgTool::Restore => Color32::from_rgb(80, 160, 255),
                    _ => Color32::from_rgb(255, 80, 80),
                };
                painter.circle_stroke(p, r, egui::Stroke::new(1.5, c));
            }
            if let Some(o) = origin {
                let (x, y) = to_px(o);
                if mark { w.mark_to(x, y) } else { w.brush_to(x, y) }
            }
            if (primary(&resp) || resp.clicked())
                && let Some(p) = resp.interact_pointer_pos()
            {
                let (x, y) = to_px(p);
                if mark { w.mark_to(x, y) } else { w.brush_to(x, y) }
            }
            if resp.drag_stopped_by(PointerButton::Primary) || resp.clicked() {
                if mark { w.end_mark() } else { w.end_stroke() }
            }
        }
        BgTool::Subject | BgTool::Box | BgTool::Lasso => {
            let resp = resp.on_hover_cursor(egui::CursorIcon::Crosshair);
            if let Some(o) = origin {
                w.drag.clear();
                w.drag.push(to_px(o));
            }
            if primary(&resp)
                && let Some(p) = resp.interact_pointer_pos()
            {
                let (x, y) = to_px(p);
                if w.tool == BgTool::Subject && w.drag.len() == 2 {
                    w.drag[1] = (x, y);
                } else if w.tool == BgTool::Subject {
                    w.drag.push((x, y));
                } else {
                    w.shape_to(x, y);
                }
            }
            let line = egui::Stroke::new(1.5, Color32::from_rgb(255, 200, 0));
            match (w.tool, w.drag.first(), w.drag.last()) {
                (BgTool::Lasso, Some(_), _) => {
                    let mut pts: Vec<egui::Pos2> = w.drag.iter().map(|p| to_screen(*p)).collect();
                    pts.push(pts[0]);
                    painter.add(egui::Shape::line(pts, line));
                }
                (_, Some(&a), Some(&b)) => {
                    painter.rect_stroke(
                        Rect::from_two_pos(to_screen(a), to_screen(b)),
                        0.0,
                        line,
                        egui::StrokeKind::Middle,
                    );
                }
                _ => {}
            }
            if resp.drag_stopped_by(PointerButton::Primary) {
                w.end_shape();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_art::RgbaImage;
    use image::Rgba;

    use super::*;
    use crate::test_util::Harness;

    /// A 200 × 100 px backdrop, 100 mm wide, at (0, 0): a gray wall, a
    /// red disk and a blue bar.
    fn with_photo() -> Harness {
        let mut h = Harness::empty();
        let img = RgbaImage::from_fn(200, 100, |x, y| {
            let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let noise = ((x * 7 + y * 13) % 6) as u8;
            if (fx - 50.0).hypot(fy - 50.0) < 35.0 {
                Rgba([200, 20 + noise, 30, 255])
            } else if (110..190).contains(&x) && (46..54).contains(&y) {
                Rgba([20, 40, 200 - noise, 255])
            } else {
                Rgba([180 + noise, 180, 175, 255])
            }
        });
        let png = emb_art::encode_png(&img).unwrap();
        h.st.doc.edit("Add backdrop", |d| {
            let mut b = emb_model::Backdrop::new("photo.png", png, (200, 100), Point::new(50.0, 25.0), 100.0);
            b.origin = Point::ZERO;
            d.backdrop = Some(b);
            d.rotation = Default::default();
        });
        h
    }

    #[test]
    fn the_steps_make_a_design_in_one_undo_step() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        // Background: the gray wall goes; the content is cut to the shapes.
        w.remove_edges();
        w.wait_for_edit();
        let (img, at) = &*w.content();
        assert_eq!(at.0, 15, "the disk starts at x = 15 px");
        assert!(img.width() < 200);
        // Simplify: 0.5 mm a pixel, the colors of the picture.
        w.pixel_mm = 0.5;
        w.colors = 3;
        let r = w.reduced();
        assert!(r.width < 200 && r.palette.len() >= 2, "{} {:?}", r.width, r.palette);
        // Every color kept: a fill for the disk, a satin for the bar.
        let steps = h.st.doc.undo_len();
        assert!(h.st.finish_wizard(&mut w) >= 2);
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        let d = h.st.doc.design();
        assert!(
            d.objects()
                .iter()
                .any(|o| matches!(o.kind, emb_model::ObjectKind::Fill { .. }))
        );
        assert!(
            d.objects()
                .iter()
                .any(|o| matches!(o.kind, emb_model::ObjectKind::Satin { .. }))
        );
        // Grouped, with hidden travel, the backdrop hidden, and the disk
        // where it was on the backdrop.
        assert!(d.objects().iter().all(|o| o.group.is_some()));
        assert!(
            d.objects()
                .iter()
                .all(|o| o.functions.trim == emb_model::TrimMode::Hidden)
        );
        assert!(!d.backdrop.as_ref().unwrap().visible);
        let fill = d
            .objects()
            .iter()
            .find(|o| matches!(o.kind, emb_model::ObjectKind::Fill { .. }))
            .unwrap();
        let c = d.bbox_of(&[fill.id]).unwrap().center();
        assert!(c.distance(Point::new(25.0, 25.0)) < 1.0, "{c:?}");
    }

    #[test]
    fn left_out_and_merged_colors_and_a_new_width() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.remove_edges();
        w.wait_for_edit();
        w.colors = 2;
        let r = w.reduced();
        assert_eq!(r.palette.len(), 2);
        // Leave out the first color: one color sews.
        w.choices[0].keep = false;
        assert_eq!(w.final_order().len(), 1);
        // Merge it into the second: one color, which has all areas.
        w.choices[0].keep = true;
        w.choices[0].merge_into = Some(1);
        assert_eq!(w.final_order(), vec![1]);
        // Twice as wide: the objects are twice as wide.
        let natural = w.natural_width_mm();
        let current = CurrentProperties::default();
        let one = w.objects(&current);
        let bb = |objs: &[SmartObject]| {
            let mut d = Design::new("");
            let t = d.add_thread("t", Rgb(0, 0, 0));
            let ids: Vec<_> = objs.iter().map(|o| d.add_object(t, o.kind.clone())).collect();
            d.bbox_of(&ids).unwrap()
        };
        let b1 = bb(&one);
        w.width_mm = Some(2.0 * natural);
        let two = w.objects(&current);
        let b2 = bb(&two);
        assert!(
            (b2.width() / b1.width() - 2.0).abs() < 0.1,
            "{} {}",
            b1.width(),
            b2.width()
        );
        assert!(b1.center().distance(b2.center()) < 1.0);
    }

    #[test]
    fn each_step_draws_and_the_buttons_go_through_them() {
        let mut h = with_photo();
        h.st.open_wizard();
        let ctx = egui::Context::default();
        let frame = |st: &mut AppState, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| window(ui.ctx(), st));
            out.textures_delta.clear();
        };
        for make in [Make::Areas, Make::Photo, Make::Cross] {
            h.st.wizard.as_mut().unwrap().make = make;
            let steps = h.st.wizard.as_ref().unwrap().steps();
            for &s in steps {
                h.st.wizard.as_mut().unwrap().step = s;
                frame(&mut h.st, vec![]);
                frame(&mut h.st, vec![]);
                assert_eq!(h.st.wizard.as_ref().map(|w| w.step), Some(s));
            }
        }
        // Drawing changed nothing in the design.
        assert_eq!(h.st.doc.undo_len(), 1);
    }

    /// Draws one frame of the wizard window.
    fn draw(ctx: &egui::Context, st: &mut AppState) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| window(ui.ctx(), st));
        out.textures_delta.clear();
    }

    /// Draws frames until the background job is done. The limit is a time,
    /// not a number of frames: a slow computer (a CI runner with two cores
    /// and all the other tests) needs more frames.
    fn draw_until_done(ctx: &egui::Context, st: &mut AppState) {
        let end = crate::clock::Instant::now() + crate::clock::Duration::from_secs(120);
        while crate::clock::Instant::now() < end {
            draw(ctx, st);
            if !st.wizard.as_ref().unwrap().working() {
                return;
            }
            std::thread::sleep(crate::clock::Duration::from_millis(5));
        }
        panic!("the job did not end");
    }

    #[test]
    fn the_previews_are_made_in_the_background() {
        let mut h = with_photo();
        h.st.open_wizard();
        let ctx = egui::Context::default();
        let w = h.st.wizard.as_mut().unwrap();
        w.remove_edges();
        w.wait_for_edit();
        w.colors = 3;
        w.step = Step::Colors;
        // The first frame starts a job and does not wait for it.
        draw(&ctx, &mut h.st);
        let w = h.st.wizard.as_ref().unwrap();
        assert!(w.working() && w.ready_reduced().is_none());
        draw_until_done(&ctx, &mut h.st);
        let w = h.st.wizard.as_mut().unwrap();
        let n = w
            .ready_reduced()
            .expect("the job made the simplified picture")
            .palette
            .len();
        assert_eq!(w.choices.len(), n);
        // A new setting starts a new job; its new colors reset the choices.
        w.colors = 2;
        w.choices[0].keep = false;
        draw(&ctx, &mut h.st);
        assert!(h.st.wizard.as_ref().unwrap().working());
        draw_until_done(&ctx, &mut h.st);
        let w = h.st.wizard.as_mut().unwrap();
        assert_eq!(w.ready_reduced().unwrap().palette.len(), 2);
        assert_eq!(w.choices.len(), 2);
        assert!(w.choices.iter().all(|c| c.keep));
        // A choice that changes no colors stays when the job ends.
        w.choices[1].stitch = SmartStitch::Fill;
        w.step = Step::Finish;
        draw(&ctx, &mut h.st);
        assert!(h.st.wizard.as_ref().unwrap().working());
        // Finish waits for the job.
        let mut w = h.st.wizard.take().unwrap();
        assert!(h.st.finish_wizard(&mut w) >= 1);
        assert_eq!(w.choices[1].stitch, SmartStitch::Fill);
        assert!(!w.working());
    }

    #[test]
    fn a_job_stops_when_its_settings_change_or_on_stop() {
        let mut h = with_photo();
        h.st.open_wizard();
        let ctx = egui::Context::default();
        let current = h.st.doc.design().current.clone();
        let w = h.st.wizard.as_mut().unwrap();
        w.remove_edges();
        w.wait_for_edit();
        // A stopped job makes no picture.
        let mut work = w.work.clone();
        work.stop = Some(Arc::new(AtomicBool::new(true)));
        assert!(work.preview(Step::Finish, &current).is_none());
        // A setting changes while the job runs: the old job stops (or it
        // ended and the job for the new setting runs).
        w.step = Step::Finish;
        draw(&ctx, &mut h.st);
        let w = h.st.wizard.as_mut().unwrap();
        assert!(w.working());
        w.spec.overlap_mm += 0.1;
        draw(&ctx, &mut h.st);
        let w = h.st.wizard.as_ref().unwrap();
        if let Some(j) = &w.job {
            assert!(j.stop.load(Ordering::Relaxed) || j.key == w.work.preview_key(Step::Finish, &current));
        }
        draw_until_done(&ctx, &mut h.st);
        // Stop: no new job until a setting changes.
        let w = h.st.wizard.as_mut().unwrap();
        w.spec.overlap_mm += 0.1;
        draw(&ctx, &mut h.st);
        let w = h.st.wizard.as_mut().unwrap();
        assert!(w.working());
        w.finish = true;
        w.stop_job();
        assert!(!w.finish, "Finish waits no more");
        draw_until_done(&ctx, &mut h.st);
        draw(&ctx, &mut h.st);
        let w = h.st.wizard.as_mut().unwrap();
        assert!(!w.working(), "the stopped preview is not made again");
        w.spec.overlap_mm += 0.1;
        draw(&ctx, &mut h.st);
        assert!(h.st.wizard.as_ref().unwrap().working(), "a new setting makes it again");
        draw_until_done(&ctx, &mut h.st);
    }

    /// The worker of a page makes the same preview (ADR 0391).
    #[test]
    fn the_preview_of_the_worker_is_the_same() {
        use crate::background::{pack, run_packed, unpack};
        let mut h = with_photo();
        h.st.open_wizard();
        let current = h.st.doc.design().current.clone();
        let w = h.st.wizard.as_mut().unwrap();
        let edges = EditTask::Edges {
            img: Arc::new(w.work.cut.clone()),
            tolerance: w.tolerance,
        };
        let out = run_packed(EditTask::NAME, &pack(&edges).unwrap(), &Go::default()).unwrap();
        let cut = unpack::<EditDone>(&out).unwrap().cut.unwrap();
        w.remove_edges();
        w.wait_for_edit();
        assert!(cut == w.work.cut);
        for step in [Step::Simplify, Step::Finish] {
            let task = PreviewTask {
                work: w.work.clone(),
                step,
                current: current.clone(),
            };
            let out = run_packed(PreviewTask::NAME, &pack(&task).unwrap(), &Go::default()).unwrap();
            let there = unpack::<Option<JobDone>>(&out).unwrap().unwrap();
            let here = task.run(&Go::default()).unwrap();
            assert_eq!(there.key, here.key);
            assert!(there.picture.is_some() && there.picture == here.picture);
            let objects = |j: &JobDone| format!("{:?}", j.work.result);
            assert_eq!(objects(&there), objects(&here));
        }
    }

    #[test]
    fn the_edge_color_goes_on_a_thread() {
        let mut h = with_photo();
        h.st.open_wizard();
        let w = h.st.wizard.as_mut().unwrap();
        w.remove_edges();
        assert!(w.editing());
        // No other change of the picture until it is done.
        w.undo();
        w.remove_at(5, 5);
        assert!(w.history.is_empty());
        w.wait_for_edit();
        assert!(!w.editing());
        assert_eq!(w.history.len(), 1, "{}", w.note);
        w.undo();
        assert!(w.history.is_empty());
    }

    #[test]
    fn a_thread_of_the_color_of_the_fabric_can_be_left_out() {
        // ADR 0201: a white face in a navy ring, and a navy block, on a
        // clear picture (0.1 mm a pixel).
        let navy = Rgba([20, 30, 90, 255]);
        let img = RgbaImage::from_fn(400, 200, |x, y| {
            let r = (f64::from(x) - 100.0).hypot(f64::from(y) - 100.0);
            if r < 60.0 {
                Rgba([255, 255, 255, 255])
            } else if r < 80.0 || ((240..360).contains(&x) && (40..160).contains(&y)) {
                navy
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let mut h = with_backdrop(emb_art::encode_png(&img).unwrap(), (400, 200), 40.0);
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        assert_eq!(w.fabric, None);
        let current = CurrentProperties::default();
        w.step = Step::Finish;
        let fabric_check = |w: &mut Wizard| {
            w.work.preview(Step::Finish, &current);
            let checks = w.ready_checks(&current).expect("made with the stitch picture");
            let found: Vec<(String, Fix)> = checks
                .iter()
                .filter_map(|c| match c.fix {
                    Some(Fix::LeaveOut(a)) => Some((c.text.clone(), Fix::LeaveOut(a))),
                    _ => None,
                })
                .collect();
            found
        };
        // No fabric color: the white thread is almost white.
        let found = fabric_check(&mut w);
        assert_eq!(found.len(), 1, "{found:?}");
        let (text, fix) = found[0].clone();
        let Fix::LeaveOut(white) = fix else { unreachable!() };
        let wc = w.reduced().palette[white as usize];
        assert!(Lab::of(wc).distance(Lab::of(WHITE)) < NEAR_DE, "{wc:?}");
        assert!(text.contains(&wc.to_hex()) && text.contains("almost white"), "{text}");
        // The fix leaves it out: the result has no white, and no check.
        w.apply(fix);
        assert!(fabric_check(&mut w).is_empty());
        assert!(w.result(&current).iter().all(|(c, _)| *c != wc));
        // On a navy fabric, the navy thread shows little, and the white
        // shows well.
        w.choices[white as usize].keep = true;
        w.fabric = Some(Rgb(20, 30, 90));
        let found = fabric_check(&mut w);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].0.contains("color of the fabric"), "{}", found[0].0);
        let Fix::LeaveOut(a) = found[0].1 else { unreachable!() };
        assert_ne!(a, white);
        // A fabric color of the Finish step alone makes the checks again
        // (ADR 0204), and Finish gives it to the design.
        w.fabric = Some(Rgb(250, 250, 250));
        w.fabric_set = true;
        let found = fabric_check(&mut w);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, Fix::LeaveOut(white));
        assert!(found[0].0.contains("color of the fabric"), "{}", found[0].0);
        assert!(h.st.finish_wizard(&mut w) > 0);
        assert_eq!(h.st.doc.design().background, Some(Rgb(250, 250, 250)));
        // A fabric color that the user did not set in the wizard: Finish
        // keeps the fabric of the design, also one set on the ribbon while
        // the wizard was open (the audit of 2026-12-11).
        h.st.doc.edit("Background", |d| d.background = Some(Rgb(10, 20, 30)));
        w.fabric_set = false;
        assert!(h.st.finish_wizard(&mut w) > 0);
        assert_eq!(h.st.doc.design().background, Some(Rgb(10, 20, 30)));
    }

    #[test]
    fn many_small_areas_that_sew_apart_get_the_fix_of_fewer_specks() {
        // 48 dots of 3.1 mm², 8 mm apart, on a clear picture: each sews
        // apart, with a trim (ADR 0199).
        let img = RgbaImage::from_fn(640, 480, |x, y| {
            let (fx, fy) = ((f64::from(x) + 0.5) * 0.1, (f64::from(y) + 0.5) * 0.1);
            let (cx, cy) = ((fx / 8.0).floor() * 8.0 + 4.0, (fy / 8.0).floor() * 8.0 + 4.0);
            if (fx - cx).hypot(fy - cy) < 1.0 {
                Rgba([30, 30, 160, 255])
            } else {
                Rgba([0, 0, 0, 0])
            }
        });
        let mut h = with_backdrop(emb_art::encode_png(&img).unwrap(), (640, 480), 64.0);
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        let current = CurrentProperties::default();
        w.step = Step::Finish;
        w.work.preview(Step::Finish, &current);
        let checks = w.ready_checks(&current).expect("made with the stitch picture");
        let trims = checks
            .iter()
            .find(|c| c.text.contains("trims: slow to sew"))
            .unwrap_or_else(|| panic!("{checks:?}"));
        // Larger specks, not less detail: the dots are larger than the
        // specks of now and smaller than the specks of the fix.
        let Some(Fix::Specks(v)) = trims.fix else {
            panic!("{trims:?}");
        };
        assert!(
            w.speck_mm2 < 3.1 && v == w.spec.small_mm2 && v > 3.2,
            "{} {v}",
            w.speck_mm2
        );
        assert!(trims.text.contains("48 small areas"), "{}", trims.text);
    }

    #[test]
    fn the_finish_step_checks_the_result_and_fixes_it() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        let current = CurrentProperties::default();
        // The wall goes; four colors for a red disk and a blue bar: the
        // grain gives reds or blues that are almost the same.
        w.remove_edges();
        w.wait_for_edit();
        w.colors = 4;
        w.step = Step::Finish;
        assert!(w.ready_checks(&current).is_none());
        w.work.preview(Step::Finish, &current);
        let checks = w.ready_checks(&current).expect("made with the stitch picture");
        let near = checks
            .iter()
            .find_map(|c| match c.fix {
                Some(Fix::Merge(a, b)) => Some((a, b)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{checks:?}"));
        // The fix merges the less common color into the other; the checks are
        // made again for the new settings.
        w.apply(Fix::Merge(near.0, near.1));
        assert_eq!(w.choices[near.0 as usize].merge_into, Some(near.1));
        assert!(w.ready_checks(&current).is_none());
        w.work.preview(Step::Finish, &current);
        let again = w.ready_checks(&current).unwrap();
        assert!(
            !again.iter().any(|c| c.fix == Some(Fix::Merge(near.0, near.1))),
            "{again:?}"
        );
        // The other fixes change their settings.
        w.apply(Fix::Specks(3.0));
        assert_eq!(w.speck_mm2, 3.0);
        // Less detail makes the specks larger with the pixels (ADR 0199).
        w.apply(Fix::Detail(0.6));
        w.apply(Fix::Overlap(0.1));
        w.apply(Fix::NoLayers);
        w.choices[0].stitch = SmartStitch::Satin;
        w.apply(Fix::SatinMax(5.0));
        assert_eq!(
            (w.speck_mm2, w.pixel_mm, w.spec.overlap_mm),
            (smart::SPECK_PX * 0.36, 0.6, 0.1)
        );
        assert_eq!(w.spec.layer_max_mm2, 0.0);
        assert_eq!(w.choices[0].stitch, SmartStitch::Auto);
        // Photo stitch has no checks.
        w.make = Make::Photo;
        assert!(w.ready_checks(&current).is_none());
    }

    #[test]
    fn the_colors_can_come_from_the_thread_chart() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.remove_edges();
        w.wait_for_edit();
        w.colors = 4;
        let own = w.reduced().palette.clone();
        let chart = h.st.charts.first().expect("a built-in chart").clone();
        let colors: Vec<Rgb> = chart.threads.iter().map(|t| t.color).collect();
        w.chart = Some((hash(&colors), Arc::new(colors.clone())));
        let r = w.reduced();
        assert!(r.palette.iter().all(|c| colors.contains(c)), "{:?}", r.palette);
        assert!(r.palette.len() <= own.len());
        // New colors: new choices for them.
        assert_eq!(w.choices.len(), r.palette.len());
        assert_eq!(w.chart.as_ref().unwrap().0, chart_colors(&chart).0);
        // The same chart: no change.
        let key = w.chart.as_ref().unwrap().0;
        w.follow_chart(Some(&chart));
        assert_eq!(w.chart.as_ref().unwrap().0, key);
        // A change of the chart (a thread less) gives the new colors.
        let mut smaller = chart.clone();
        smaller.threads.pop();
        w.follow_chart(Some(&smaller));
        assert_eq!(w.chart.as_ref().unwrap().1.len(), colors.len() - 1);
        assert_ne!(w.chart.as_ref().unwrap().0, key);
        // No chart: the colors of the picture.
        w.follow_chart(None);
        assert!(w.chart.is_none());
        w.follow_chart(Some(&chart));
        assert!(w.chart.is_none(), "unticked stays unticked");
    }

    #[test]
    fn cross_stitch_adds_cross_stitch_objects_on_the_grid() {
        let mut h = with_photo();
        h.st.settings.defaults.cross_cell_mm = 2.0;
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.make = Make::Cross;
        w.remove_edges();
        w.wait_for_edit();
        w.cross.colors = 3;
        let objs = w.cross_objects();
        assert!(!objs.is_empty() && objs.len() <= 3);
        let grid = h.st.cross_grid();
        assert!(objs.iter().all(|o| o.cross.same_grid(&grid)));
        // A larger cell: fewer cells.
        let before: usize = objs.iter().map(|o| o.cross.cells.len()).sum();
        w.cross_grid.set_cell_mm(4.0);
        let after: usize = w.cross_objects().iter().map(|o| o.cross.cells.len()).sum();
        assert!(after * 3 < before, "{before} then {after}");
        let n = h.st.finish_wizard(&mut w);
        assert_eq!(n, h.st.doc.design().objects().len());
        assert!(
            h.st.doc
                .design()
                .objects()
                .iter()
                .all(|o| matches!(o.kind, ObjectKind::CrossStitch(_)))
        );
    }

    #[test]
    fn a_photo_stitch_adds_stitch_objects() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.make = Make::Photo;
        w.remove_edges();
        w.wait_for_edit();
        // Rows: one stitch object in the thread color.
        let objs = w.photo_objects();
        assert_eq!(objs.len(), 1);
        assert!(matches!(objs[0].kind, ObjectKind::Stitches { .. }));
        // Color rows: one object for each thread color.
        w.photo.style = PhotoStyle::ColorRows;
        w.photo.colors = 2;
        assert_eq!(w.photo_objects().len(), 2);
        assert_eq!(h.st.finish_wizard(&mut w), 2);
        let d = h.st.doc.design();
        assert!(
            d.objects()
                .iter()
                .all(|o| matches!(o.kind, ObjectKind::Stitches { .. }))
        );
        // The stitches are over the shapes of the picture (the disk starts at 7.5 mm).
        let b = d
            .bbox_of(&d.objects().iter().map(|o| o.id).collect::<Vec<_>>())
            .unwrap();
        assert!(
            b.min.x > 7.0 && b.max.x < 98.0 && b.min.y > 7.0 && b.max.y < 43.0,
            "{b:?}"
        );
    }

    #[test]
    fn recognize_outlines_makes_a_fill_of_a_stitch_object() {
        let mut h = Harness::empty();
        // Rows of stitches over a 20 x 10 mm block.
        let mut path = emb_geom::Path::new().move_to(Point::new(0.0, 0.0));
        for k in 0..=25 {
            let y = f64::from(k) * 0.4;
            let (a, b) = if k % 2 == 0 { (0.0, 20.0) } else { (20.0, 0.0) };
            path = path.line_to(Point::new(a, y)).line_to(Point::new(b, y));
        }
        let id = h.st.doc.edit("Add", |d| {
            let t = d.add_thread("Black", Rgb(0, 0, 0));
            d.add_object(
                t,
                ObjectKind::Stitches {
                    path,
                    trims: Vec::new(),
                },
            )
        });
        h.st.selection.set(id);
        let steps = h.st.doc.undo_len();
        h.st.run(crate::ribbon::Cmd::RecognizeOutlines, &egui::Context::default());
        assert_eq!(h.st.doc.undo_len(), steps + 1);
        let d = h.st.doc.design();
        assert_eq!(d.objects().len(), 1);
        let o = &d.objects()[0];
        assert!(matches!(o.kind, ObjectKind::Fill { .. }), "{:?}", o.kind);
        let b = d.bbox_of(&[o.id]).unwrap();
        assert!(
            (b.width() - 20.4).abs() < 0.6 && (b.height() - 10.4).abs() < 0.6,
            "{b:?}"
        );
    }

    #[test]
    fn cut_out_marks_box_lasso_and_undo() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        // A box round the disk (center 50, 50, r 35): the wall and the bar go.
        w.tool = BgTool::Subject;
        w.shape_to(10.0, 10.0);
        w.shape_to(90.0, 90.0);
        w.end_shape();
        w.wait_for_edit();
        assert_eq!(w.cut.get_pixel(50, 50)[3], 255, "{}", w.note);
        assert_eq!(w.cut.get_pixel(150, 50)[3], 0);
        assert_eq!(w.cut.get_pixel(12, 12)[3], 0);
        // A remove mark on the middle of the disk cuts it away there.
        w.tool = BgTool::MarkRemove;
        w.brush_mm = 6.0;
        w.mark_to(50.0, 50.0);
        w.mark_to(52.0, 50.0);
        w.end_mark();
        w.wait_for_edit();
        assert_eq!(w.cut.get_pixel(51, 50)[3], 0);
        // Undo brings the disk back and the mark goes.
        w.undo();
        assert_eq!(w.cut.get_pixel(51, 50)[3], 255);
        assert!(w.subject.as_ref().unwrap().strokes.is_empty());
        // A box erase clears the left half of the disk.
        w.tool = BgTool::Box;
        w.shape_action = ShapeAction::EraseInside;
        w.shape_to(0.0, 0.0);
        w.shape_to(50.0, 100.0);
        w.end_shape();
        w.wait_for_edit();
        assert_eq!(w.cut.get_pixel(30, 50)[3], 0);
        assert_eq!(w.cut.get_pixel(70, 50)[3], 255);
        // A lasso "keep only inside" round the right part keeps only it.
        w.start_again();
        w.tool = BgTool::Lasso;
        w.shape_action = ShapeAction::EraseOutside;
        for (x, y) in [(60.0, 20.0), (95.0, 20.0), (95.0, 80.0), (60.0, 80.0)] {
            w.shape_to(x, y);
        }
        w.end_shape();
        w.wait_for_edit();
        assert_eq!(w.cut.get_pixel(70, 50)[3], 255);
        assert_eq!(w.cut.get_pixel(30, 50)[3], 0);
        assert_eq!(w.cut.get_pixel(150, 50)[3], 0);
    }

    #[test]
    fn picture_to_design_opens_the_wizard_on_the_backdrop() {
        let mut h = with_photo();
        h.st.run(crate::ribbon::Cmd::PictureWizard, &egui::Context::default());
        assert!(h.st.wizard.is_some());
    }

    #[test]
    fn picture_to_cross_stitch_opens_the_wizard_for_cross_stitch() {
        let mut h = with_photo();
        h.st.run(crate::ribbon::Cmd::PictureToCross, &egui::Context::default());
        assert_eq!(h.st.wizard.as_ref().map(|w| w.make), Some(Make::Cross));
    }

    #[test]
    fn brushes_and_clean_up() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.remove_edges();
        w.wait_for_edit();
        let before = w.cut.clone();
        // An erase stroke through the disk, one undo step.
        w.tool = BgTool::Erase;
        w.brush_mm = 4.0;
        w.brush_to(30.0, 50.0);
        w.brush_to(70.0, 50.0);
        w.end_stroke();
        assert_eq!(w.cut.get_pixel(50, 50)[3], 0);
        w.undo();
        assert_eq!(w.cut, before);
        // Restore brings the wall back where it paints.
        w.tool = BgTool::Restore;
        w.brush_to(5.0, 5.0);
        w.end_stroke();
        assert_eq!(w.cut.get_pixel(5, 5)[3], 255);
        // Clean up removes that bit of wall again (under 20 mm²).
        w.bits_mm2 = 20.0;
        assert_eq!(w.cleaned().get_pixel(5, 5)[3], 0);
        // Shrink: the disk loses a pixel at its edge.
        let wide = w.content().0.width();
        w.shrink_px = 1;
        assert_eq!(w.content().0.width(), wide - 2);
    }

    #[test]
    fn a_click_removes_a_color_and_undo_brings_it_back() {
        let mut h = with_photo();
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        w.connected = false;
        w.remove_at(5, 5);
        assert_eq!(w.cut.get_pixel(5, 5)[3], 0);
        assert_eq!(w.cut.get_pixel(50, 50)[3], 255);
        w.undo();
        assert_eq!(w.cut.get_pixel(5, 5)[3], 255);
        // No backdrop: the wizard does not open.
        let mut e = Harness::empty();
        e.st.open_wizard();
        assert!(e.st.wizard.is_none());
    }

    /// A harness with `data` (a picture file of `pixels`) as the backdrop,
    /// `width_mm` wide.
    fn with_backdrop(data: Vec<u8>, pixels: (u32, u32), width_mm: f64) -> Harness {
        let mut h = Harness::empty();
        h.st.doc.edit("Add backdrop", |d| {
            let mut b = emb_model::Backdrop::new("picture", data, pixels, Point::ZERO, width_mm);
            b.origin = Point::ZERO;
            d.backdrop = Some(b);
            d.rotation = Default::default();
        });
        h
    }

    /// Goes through each step of each kind of design with frames of the
    /// window. The wizard stays open (an error would close it), and each
    /// preview texture is as large as the graphics card takes, or smaller.
    fn through_the_steps(h: &mut Harness) {
        let ctx = egui::Context::default();
        let side = crate::resources::max_texture_side(&ctx);
        for make in [Make::Areas, Make::Photo, Make::Cross] {
            h.st.wizard.as_mut().unwrap().make = make;
            let steps = h.st.wizard.as_ref().unwrap().steps();
            for &s in steps {
                h.st.wizard.as_mut().unwrap().step = s;
                draw_until_done(&ctx, &mut h.st);
                draw(&ctx, &mut h.st);
                let w = h.st.wizard.as_ref().expect("the wizard is open");
                assert_eq!(w.step, s);
                let [tw, th] = w.texture.as_ref().unwrap().1.size();
                assert!(tw <= side && th <= side, "{make:?} {s:?}: {tw} x {th}");
            }
        }
    }

    #[test]
    fn a_very_large_photo_opens_at_the_work_size_and_makes_a_design() {
        use image::ImageEncoder;
        // A 6000 x 4000 photo (as a 24 MP camera makes): a red disk on a light wall.
        let (w, h) = (6000, 4000);
        let rgb = image::RgbImage::from_fn(w, h, |x, y| {
            let (fx, fy) = (f64::from(x) - 3000.0, f64::from(y) - 2000.0);
            if fx.hypot(fy) < 1500.0 {
                image::Rgb([200, 30, 40])
            } else {
                image::Rgb([235, 235, 228])
            }
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
            .write_image(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .unwrap();
        drop(rgb);
        let mut hs = with_backdrop(jpeg, (w, h), 100.0);
        hs.st.open_wizard();
        let wz = hs.st.wizard.as_mut().expect("the wizard opens");
        assert_eq!(wz.source.dimensions(), (smart::WORK_PX, 800));
        wz.remove_edges();
        wz.wait_for_edit();
        through_the_steps(&mut hs);
        hs.st.wizard.as_mut().unwrap().make = Make::Areas;
        let mut wz = hs.st.wizard.take().unwrap();
        assert!(hs.st.finish_wizard(&mut wz) >= 1);
    }

    #[test]
    fn odd_pictures_do_not_stop_the_program() {
        let png = |w: u32, h: u32, f: &dyn Fn(u32, u32) -> Rgba<u8>| {
            (emb_art::encode_png(&RgbaImage::from_fn(w, h, f)).unwrap(), (w, h))
        };
        let dot = |x: u32, y: u32| {
            if (x + y) % 7 < 3 {
                Rgba([20, 30, 200, 255])
            } else {
                Rgba([240, 240, 240, 255])
            }
        };
        let pictures = [
            png(1, 1, &|_, _| Rgba([200, 0, 0, 255])),
            // Very thin: as wide as 1 pixel, or 1 pixel high.
            png(1, 3000, &dot),
            png(3000, 1, &dot),
            // All clear.
            png(40, 30, &|_, _| Rgba([0, 0, 0, 0])),
            // Tall: the stitch picture of Finish is higher than a texture can be.
            png(50, 1200, &dot),
        ];
        for (data, pixels) in pictures {
            // 10 mm wide: the tall picture is 240 mm high, 4800 px in the stitch picture.
            let mut h = with_backdrop(data, pixels, 10.0);
            h.st.open_wizard();
            assert!(h.st.wizard.is_some(), "{pixels:?}: {}", h.st.message);
            through_the_steps(&mut h);
        }
        // Data that is not a picture, or only part of one: a message.
        let (full, pixels) = png(300, 200, &dot);
        for data in [b"not a picture".to_vec(), full[..full.len() / 2].to_vec()] {
            let mut h = with_backdrop(data, pixels, 40.0);
            h.st.open_wizard();
            assert!(h.st.wizard.is_none());
            assert!(
                h.st.message.contains("Cannot read the backdrop picture"),
                "{}",
                h.st.message
            );
        }
    }

    #[test]
    fn an_error_in_the_wizard_closes_it_and_the_program_goes_on() {
        let mut h = with_photo();
        h.st.open_wizard();
        guarded(&mut h.st, |st| {
            assert!(st.wizard.is_some());
            panic!("an error in a step (this test makes it)");
        });
        assert!(h.st.wizard.is_none());
        assert!(h.st.message.contains("stopped because of an error"));
        // No error: the wizard stays.
        h.st.open_wizard();
        guarded(&mut h.st, |_| {});
        assert!(h.st.wizard.is_some());
    }

    /// The opaque pixels of a picture.
    fn opaque(img: &RgbaImage) -> usize {
        img.pixels().filter(|p| p[3] >= 128).count()
    }

    #[test]
    fn a_logo_with_a_clear_background_goes_through_the_wizard() {
        use crate::test_util::logos;
        // The owner's report of 2026-12-10: the box of Cut out subject kept
        // nothing of a black logo on a clear background (the color under
        // the clear is black too), and the wizard made no design.
        let img = logos::black();
        let mut h = logos::harness(&img);
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        assert_eq!(
            w.colors, 1,
            "one main color: the shades of the soft edges are no colors"
        );
        // The edges are clear: Remove the edge color keeps the art.
        let art = opaque(&w.cut);
        w.remove_edges();
        w.wait_for_edit();
        assert_eq!(opaque(&w.cut), art);
        assert!(w.note.contains("clear already"), "{}", w.note);
        // A box round the logo keeps all of the art in it.
        w.cut_out([2.0, 2.0, 198.0, 98.0]);
        w.wait_for_edit();
        let in_box = (2..198u32)
            .flat_map(|x| (2..98u32).map(move |y| (x, y)))
            .filter(|&(x, y)| img.get_pixel(x, y)[3] >= 128)
            .count();
        assert_eq!(opaque(&w.cut), in_box, "{}", w.note);
        assert_eq!(w.reduced().palette.len(), 1);
        assert!(h.st.finish_wizard(&mut w) >= 2, "{}", h.st.message);
        // The ring and the bar sew where the picture has them (0.5 mm a pixel).
        let d = h.st.doc.design();
        let plan = emb_stitch::build_plan(d, &Default::default(), &mut Default::default());
        let b = emb_geom::BBox::from_points(plan.stitches.records.iter().map(|r| r.pos)).unwrap();
        assert!(
            (b.min.x - 5.0).abs() < 1.0
                && (b.min.y - 5.0).abs() < 1.0
                && b.max.x > 97.0
                && (b.max.y - 45.0).abs() < 1.0,
            "{b:?}"
        );
    }

    #[test]
    fn a_box_round_a_badge_keeps_its_inner_ring() {
        use crate::test_util::logos;
        // The owner's report of 2026-12-10: the inner ring of a badge (the
        // color of the outer ring, which touches the edges) was left out.
        let mut h = logos::harness(&logos::badge());
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        assert_eq!(w.colors, 3);
        w.cut_out([3.0, 3.0, 197.0, 197.0]);
        w.wait_for_edit();
        assert_eq!(w.cut.get_pixel(166, 100)[3], 255, "the inner ring");
        assert_eq!(w.cut.get_pixel(194, 100)[3], 255, "the outer ring");
        assert!(h.st.finish_wizard(&mut w) >= 4, "{}", h.st.message);
        // A yellow-green object round the inner ring: 70 mm wide (the
        // badge is 100 mm wide), and one round the outer ring. The threads
        // are the nearest threads of the chart.
        let d = h.st.doc.design();
        let nearest = |c: emb_model::Rgb| {
            [logos::YELLOW, logos::GREEN, emb_model::Rgb(255, 255, 255)]
                .into_iter()
                .min_by(|a, b| {
                    let (l, la, lb) = (emb_model::Lab::of(c), emb_model::Lab::of(*a), emb_model::Lab::of(*b));
                    l.distance(la).total_cmp(&l.distance(lb))
                })
                .unwrap()
        };
        let yellow: Vec<emb_geom::BBox> = d
            .objects()
            .iter()
            .filter(|o| d.thread(o.thread).is_some_and(|t| nearest(t.color) == logos::YELLOW))
            .filter_map(|o| o.control_bbox())
            .collect();
        assert!(yellow.iter().any(|b| (b.width() - 70.0).abs() < 3.0), "{yellow:?}");
        assert!(yellow.iter().any(|b| b.width() > 94.0), "{yellow:?}");
    }

    #[test]
    fn two_colors_near_one_thread_get_two_threads() {
        use crate::test_util::logos;
        // The owner's badge of 2026-12-10: the orange sky and the brown
        // hills took one brown thread of the Brother chart (ADR 0193). Here
        // the center of the badge is orange at the top and brown at the
        // bottom.
        let (orange, brown) = (emb_model::Rgb(199, 110, 58), emb_model::Rgb(153, 84, 44));
        let mut img = logos::badge();
        for (_, y, p) in img.enumerate_pixels_mut() {
            if p.0 == [255, 255, 255, 255] {
                let c = if y < 100 { orange } else { brown };
                *p = image::Rgba([c.0, c.1, c.2, 255]);
            }
        }
        let mut h = logos::harness(&img);
        h.st.chart_index = h.st.charts.iter().position(|c| c.name == "Brother PEC").unwrap();
        let chart = h.st.charts[h.st.chart_index].clone();
        assert_eq!(chart.nearest(orange), chart.nearest(brown));
        h.st.open_wizard();
        let mut w = h.st.wizard.take().unwrap();
        assert_eq!(w.colors, 4);
        assert!(h.st.finish_wizard(&mut w) >= 4, "{}", h.st.message);
        // The two halves of the center (31 mm high, the badge is 100 mm
        // wide) have two threads.
        let d = h.st.doc.design();
        let halves: Vec<(f64, emb_model::Rgb)> = d
            .objects()
            .iter()
            .filter_map(|o| Some((o.control_bbox()?, d.thread(o.thread)?.color)))
            .filter(|(b, _)| b.width() < 65.0 && (b.height() - 31.0).abs() < 3.0)
            .map(|(b, c)| (b.center().y, c))
            .collect();
        let top = halves.iter().find(|(y, _)| *y < 50.0).expect("the top half");
        let bottom = halves.iter().find(|(y, _)| *y > 50.0).expect("the bottom half");
        assert_ne!(top.1, bottom.1, "{halves:?}");
        // The threads that the Colors step shows (`reduce::match_threads`).
        let palette = w.reduced().palette.clone();
        let shown = match_threads(&palette, &chart);
        let thread_of = |c: emb_model::Rgb| {
            let i = palette
                .iter()
                .position(|p| emb_model::Lab::of(*p).distance(emb_model::Lab::of(c)) < 6.0)?;
            shown[i].map(|k| chart.threads[k].color)
        };
        assert_eq!((Some(top.1), Some(bottom.1)), (thread_of(orange), thread_of(brown)));
    }

    #[test]
    fn the_detail_follows_small_text_and_the_design_width() {
        use crate::test_util::logos;
        // ADR 0195: bars 1 mm wide with gaps of 0.4 mm (the letters of
        // small text) on a backdrop 100 mm wide. The detail follows the
        // picture until the user sets it.
        let img = image::RgbaImage::from_fn(500, 150, |x, y| {
            if (50..100).contains(&y) && (20..480).contains(&x) && x % 7 < 5 {
                image::Rgba([10, 10, 10, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            }
        });
        let mut h = logos::harness(&img);
        h.st.open_wizard();
        let w = h.st.wizard.as_mut().unwrap();
        assert!(w.auto_detail);
        assert!(w.pixel_mm < smart::AUTO_DETAIL_MAX_MM, "{}", w.pixel_mm);
        assert_eq!(w.speck_mm2, smart::SPECK_PX * w.pixel_mm * w.pixel_mm);
        // Three times as wide: the gaps are 1.2 mm, the detail of before
        // keeps them.
        w.width_mm = Some(3.0 * w.design_width_mm());
        w.follow_detail();
        assert_eq!((w.pixel_mm, w.speck_mm2), (smart::AUTO_DETAIL_MAX_MM, 2.0));
        // The user sets the detail: it stays.
        w.apply(Fix::Detail(0.6));
        w.width_mm = None;
        w.follow_detail();
        assert_eq!((w.pixel_mm, w.auto_detail), (0.6, false));
        // A logo of large shapes keeps the detail of before.
        let mut h = logos::harness(&logos::badge());
        h.st.open_wizard();
        let w = h.st.wizard.as_ref().unwrap();
        assert_eq!((w.pixel_mm, w.speck_mm2), (smart::AUTO_DETAIL_MAX_MM, 2.0));
    }

    #[test]
    fn the_colors_field_takes_one_color_and_the_number_follows_the_picture() {
        use crate::test_util::logos;
        let mut h = logos::harness(&logos::badge());
        h.st.open_wizard();
        // The number of colors follows the picture until the user sets it:
        // the badge has three colors, and two when the white goes.
        let w = h.st.wizard.as_mut().unwrap();
        assert_eq!((w.colors, w.auto_colors), (3, true));
        w.connected = false;
        w.remove_at(100, 100);
        assert_eq!(w.colors, 2);
        w.undo();
        assert_eq!(w.colors, 3);
        // A brush stroke: the number follows the picture at the end of the
        // stroke (the audit of 2026-12-11: it took the picture of before
        // the stroke).
        w.remove_at(100, 100);
        assert_eq!(w.colors, 2);
        w.tool = BgTool::Restore;
        w.brush_mm = 1000.0;
        w.brush_to(100.0, 100.0);
        w.end_stroke();
        assert_eq!(w.colors, 3);
        w.colors = 7;
        w.step = Step::Simplify;
        // The owner's report of 2026-12-10: the field did not take 1.
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let frame = |st: &mut AppState, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| window(ui.ctx(), st));
            out.textures_delta.clear();
            out
        };
        frame(&mut h.st, vec![]);
        let out = frame(&mut h.st, vec![]);
        let update = out.platform_output.accesskit_update.expect("the screen reader tree");
        let field = update
            .nodes
            .iter()
            .find(|(_, n)| n.numeric_value() == Some(7.0))
            .map(|(_, n)| n)
            .expect("the Colors field");
        assert_eq!(field.min_numeric_value(), Some(1.0));
        let b = field.bounds().unwrap();
        let at = pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut h.st, vec![egui::Event::PointerMoved(at), button(true)]);
        frame(&mut h.st, vec![button(false)]);
        frame(&mut h.st, vec![egui::Event::Text("1".into())]);
        frame(
            &mut h.st,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        frame(&mut h.st, vec![]);
        let w = h.st.wizard.as_mut().unwrap();
        assert_eq!((w.colors, w.auto_colors), (1, false));
        assert_eq!(w.reduced().palette.len(), 1);
        // A number that the user set stays when the picture changes.
        w.remove_at(100, 100);
        assert_eq!(w.colors, 1);
    }
}
