//! Stitches for one object, and the cache keyed by `(ObjectId, revision)`.
//!
//! Fill and satin objects start where the needle is (or at the start point
//! that the user set). For them the cache key also has the needle position,
//! rounded to [`ENTRY_GRID_MM`]. The object is stitched from the rounded
//! position, so the result is a function of the key only.

use std::collections::HashMap;
use std::sync::Arc;

use emb_geom::{Point, Polyline, text};
use emb_model::letter_colors::{letter_box, nearest_in};
use emb_model::{
    DesignObject, FillParams, FillPattern, LineBorder, ObjectId, ObjectKind, RunPass, RunStyle, SatinGeometry,
    Underlay, UnderlayLayer,
};

use crate::fill::{BeforeSection, Tatami, sew_tatami, sew_tatami_with};
use crate::network;
use crate::running;
use crate::satin;
use crate::travel::{Sewer, Shape, Travel};

/// Tolerance to flatten object geometry for stitching, in mm.
pub const FLATTEN_TOL_MM: f64 = 0.05;
/// The needle position for fill and satin objects is rounded to this grid.
pub const ENTRY_GRID_MM: f64 = 1.0;
/// Rows until the tatami needle point pattern repeats.
pub const FILL_STAGGERS: u32 = 4;
/// Stitch length of travel inside a fill.
pub const TRAVEL_LEN_MM: f64 = 3.0;
/// `Auto` fill underlay: tatami at 90° to the top rows, this far inside the edge.
const AUTO_FILL_INSET_MM: f64 = 0.5;
const AUTO_FILL_SPACING_MM: f64 = 2.0;
/// `Heavy` fill underlay: row spacing of the second tatami layer.
const HEAVY_FILL_SPACING_MM: f64 = 3.0;
/// `Auto` fill underlay is only for shapes larger than this, in mm².
const AUTO_FILL_MIN_AREA: f64 = 20.0;
/// Stitch length of fill underlay and edge walk.
pub const UNDERLAY_LEN_MM: f64 = 3.0;

/// One continuous line of needle points, before routing.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub points: Vec<Point>,
    /// The first point is also the last point. The plan can start it at any of its points.
    pub closed: bool,
    /// Bean-stitch repeats, applied after the plan chose the direction.
    pub repeats: u32,
    /// The order is fixed (fill, satin, network): the plan does not reverse
    /// the run or start it at another point.
    pub fixed: bool,
    /// Backstitch and stem stitch: `points` are at half the stitch length,
    /// and the plan makes the pattern after it chose the direction.
    pub style: RunStyle,
    /// Backtrack or repeat, applied after the direction is chosen.
    pub pass: RunPass,
    /// How the run joins the run before it in the same object.
    pub link: RunLink,
    /// Keep every needle point, also stitches shorter than the machine
    /// minimum (manual stitches, stitches from a machine file).
    pub exact: bool,
    /// The machine stops before the run (appliqué, cording).
    pub stop: Option<StopReason>,
    /// Auto jump: stitches longer than the machine allows are sewn as
    /// jumps, not split with needle points.
    pub long_jumps: bool,
    /// The stitches of the run that are travel: the needle goes from one
    /// part of the object to the next, and the stitches are not a part of
    /// its look. Ranges of segments: segment `k` goes from `points[k]` to
    /// `points[k + 1]`. Empty for most runs. The plan keeps them in
    /// `StitchPlan::travel` (P22 Milestone 1).
    pub travel: Vec<std::ops::Range<usize>>,
    /// How many times each segment sews (a sculpture run with a pattern of
    /// its own, ADR 0257). Empty: `style` and `repeats` say it. The plan
    /// applies it after it chose the direction.
    pub times: Vec<u32>,
    /// The needle points of the underlay (ranges of indices in `points`),
    /// where the engine knows them. The plan uses them to find the needle
    /// point of a function (ADR 0280).
    pub under: Vec<std::ops::Range<usize>>,
    /// The thread of the run, if it is not the thread of its object
    /// (ADR 0280). The next run with `None` has the thread of the object
    /// again.
    pub thread: Option<emb_model::ThreadId>,
}

/// Why the machine stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StopReason {
    /// The stop function of an object.
    Function,
    /// Put the appliqué fabric on.
    PlaceFabric,
    /// Cut away the appliqué fabric outside the tack-down.
    TrimFabric,
    /// Cut the appliqué fabric along its cut line (P29 Milestone 3).
    CutFabric,
    /// Lay the cord along the line (cording).
    PlaceCord,
    /// Put the foam on for puff columns (P11 Milestone 7).
    PlaceFoam,
}

impl StopReason {
    /// What the operator does at the stop.
    pub fn text(self) -> &'static str {
        match self {
            StopReason::Function => text::tr("Stop"),
            StopReason::PlaceFabric => text::tr("Put the appliqué fabric on"),
            StopReason::TrimFabric => text::tr("Cut away the appliqué fabric outside the tack-down"),
            StopReason::CutFabric => text::tr("Cut the appliqué fabric along the cut line, and take the rest away"),
            StopReason::PlaceCord => text::tr("Lay the cord along the sewn line"),
            StopReason::PlaceFoam => text::tr("Put the foam on (puff); tear the foam away after the puff objects"),
        }
    }
}

/// How a run joins the run before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunLink {
    /// A travel stitch when the gap is short, else a trim.
    #[default]
    Auto,
    /// A jump: the thread is not cut and the needle does not go in between.
    Jump,
    /// A trim.
    Trim,
    /// A stitch, also over a long gap (the stitches after it cover it).
    Travel,
}

impl Run {
    /// A run with a fixed order (fill, satin) and the default settings.
    pub fn new(points: Vec<Point>) -> Run {
        Run {
            points,
            closed: false,
            repeats: 1,
            fixed: true,
            style: RunStyle::Run,
            pass: RunPass::Once,
            link: RunLink::Auto,
            exact: false,
            stop: None,
            long_jumps: false,
            travel: Vec::new(),
            times: Vec::new(),
            under: Vec::new(),
            thread: None,
        }
    }
}

/// The subpaths of a stitch object as needle points (one function for the
/// stitch engine and for the records of stitch objects).
pub use emb_model::stitch_subpaths;

/// The stitches of one object: one or more runs in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectStitches {
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StitchError {
    #[error("{}", text::tr("the object has no stitchable geometry"))]
    Empty,
    #[error(
        "{}",
        text::tr("the object is too large to sew (more than 3 m, or a setting that makes it so large)")
    )]
    TooLarge,
}

/// The largest object that the program sews: larger than any hoop and any
/// layout of hoopings. A larger object comes from a damaged file or a wrong
/// value, and its stitches would fill all the memory.
pub const MAX_OBJECT_MM: f64 = 3000.0;

/// The largest percent setting (pull compensation as a percent of the width).
const MAX_PERCENT: f64 = 1000.0;

/// True if the object, with its settings, is larger than [`MAX_OBJECT_MM`].
/// The settings are each distance (a field that ends in `_mm`: pull
/// compensation, the cover of appliqué, the size of a motif, the hand
/// effect, …), each percent, and the points in the settings (guide lines,
/// direction lines). So a new setting is in the check too.
pub fn too_large(obj: &DesignObject) -> bool {
    let Some(b) = obj.control_bbox() else {
        return false;
    };
    let params = match &obj.kind {
        ObjectKind::Running { params, .. } => serde_json::to_value(params),
        ObjectKind::Satin { params, .. } => serde_json::to_value(params),
        ObjectKind::Fill { params, .. } => serde_json::to_value(params),
        ObjectKind::Applique { params, .. } => serde_json::to_value(params),
        // The settings of the lettering and of each letter, but not the
        // sizes that the letters have already: the height, the spacing, the
        // kerning and the underline are in the outline of the letters, and
        // the trim length is not a size. With them, lettering 1 m high was
        // refused when it was wider than 1 m (the audit of P20). The shapes
        // of lettering from shapes are also in the outline of the letters
        // (their capital height is a size, and the settings of their
        // columns are the settings of the lettering).
        ObjectKind::Lettering(l) => serde_json::to_value(l).map(|mut v| {
            if let Some(m) = v.as_object_mut() {
                const IN_THE_OUTLINE: [&str; 8] = [
                    "height_mm",
                    "letter_spacing_mm",
                    "trim_over_mm",
                    "underline",
                    "shapes",
                    "fit",
                    "lines",
                    "spacing_table",
                ];
                for key in IN_THE_OUTLINE {
                    m.remove(key);
                }
                for edit in m.get_mut("edits").and_then(|e| e.as_array_mut()).into_iter().flatten() {
                    if let Some(e) = edit.as_object_mut() {
                        e.remove("kern_mm");
                        if let Some(shape) = e.get_mut("shape").and_then(|s| s.as_object_mut()) {
                            shape.remove("height_mm");
                        }
                    }
                }
            }
            v
        }),
        _ => Ok(serde_json::Value::Null),
    };
    let mut l = Largest::default();
    if let Ok(v) = params {
        l.add(&v, None);
    }
    let size = b.width().max(b.height()) + 2.0 * l.mm;
    // A NaN setting is `null` in JSON; a NaN size is a wrong coordinate.
    size.is_nan() || size > MAX_OBJECT_MM || l.percent > MAX_PERCENT || l.point > emb_model::project::MAX_COORD_MM
}

/// The largest absolute values in the settings: of a distance (`…_mm`), of
/// a percent (`…_percent`) and of a number in a list (the coordinates of
/// points).
#[derive(Default)]
struct Largest {
    mm: f64,
    percent: f64,
    point: f64,
}

impl Largest {
    fn add(&mut self, v: &serde_json::Value, key: Option<&str>) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, x) in m {
                    self.add(x, Some(k));
                }
            }
            serde_json::Value::Array(a) => {
                for x in a {
                    self.add(x, None);
                }
            }
            serde_json::Value::Number(n) => {
                let n = n.as_f64().unwrap_or(0.0).abs();
                match key {
                    Some(k) if k.ends_with("_mm") => self.mm = self.mm.max(n),
                    Some(k) if k.ends_with("_percent") => self.percent = self.percent.max(n),
                    Some(_) => {}
                    None => self.point = self.point.max(n),
                }
            }
            _ => {}
        }
    }
}

/// The needle position that a fill or satin object starts from: the start
/// point that the user set, else `needle` rounded to [`ENTRY_GRID_MM`].
/// `None` for objects whose stitches do not depend on it.
pub fn entry_for(obj: &DesignObject, needle: Point) -> Option<Point> {
    match &obj.kind {
        ObjectKind::Running { params, .. }
            if params.border.is_none() && !matches!(params.pass, RunPass::Redwork | RunPass::Branch) =>
        {
            None
        }
        ObjectKind::Stitches { .. } | ObjectKind::Vector { .. } | ObjectKind::Bling(_) => None,
        _ => Some(obj.start.unwrap_or_else(|| {
            let g = ENTRY_GRID_MM;
            Point::new((needle.x / g).round() * g, (needle.y / g).round() * g)
        })),
    }
}

/// Stitches one object. A pure, deterministic function of the object and
/// `entry` (see [`entry_for`]; running objects do not use it).
pub fn stitch_object(obj: &DesignObject, entry: Point) -> Result<ObjectStitches, StitchError> {
    if too_large(obj) {
        return Err(StitchError::TooLarge);
    }
    let mut s = match &obj.kind {
        ObjectKind::Lettering(l) if l.named_threads().any(|t| t != obj.thread) => {
            colored_letters(l, obj.thread, entry, obj.end)?
        }
        kind => stitch_kind(kind, entry, obj.end)?,
    };
    use crate::effects::Hand;
    let hand = match &obj.kind {
        ObjectKind::Running { params, .. } => Hand::new(params.hand_mm, &params.hand_look),
        ObjectKind::Satin { params, .. } => Hand::new(params.hand_mm, &params.hand_look),
        ObjectKind::Fill { params, .. } => Hand::new(params.hand_mm, &params.hand_look),
        _ => Hand::default(),
    };
    // The stitches of a column that repeat are in its needle points (those
    // of a line are not yet: the plan makes them).
    let repeats = match &obj.kind {
        ObjectKind::Satin { params, .. } => params.repeats,
        ObjectKind::Running { params, .. } => params.border.as_ref().map_or(1, |b| b.column.repeats),
        _ => 1,
    };
    for (i, r) in s.runs.iter_mut().enumerate() {
        hand.apply(&mut r.points, i, repeats > 1);
        // Not the stitches that repeat already, in a pattern or at all.
        if repeats <= 1 && r.repeats <= 1 && r.times.is_empty() && r.style == RunStyle::Run {
            r.times = hand.times(&r.points, i, &r.travel);
        }
    }
    Ok(s)
}

/// The object sews over foam (puff, ADR 0050): a puff satin column, a line
/// with a puff border, or lettering with puff satin.
pub fn is_puff(kind: &ObjectKind) -> bool {
    match kind {
        ObjectKind::Satin { params, .. } => params.puff,
        ObjectKind::Running { params, .. } => params.border.as_ref().is_some_and(|b| b.column.puff),
        ObjectKind::Lettering(l) => l.satin.puff,
        _ => false,
    }
}

/// Stitches one object kind from `entry`, ending near `exit` if it is set.
fn stitch_kind(kind: &ObjectKind, entry: Point, exit: Option<Point>) -> Result<ObjectStitches, StitchError> {
    match kind {
        // Artwork and rhinestones sew nothing (ADR 0024, 0039).
        ObjectKind::Vector { .. } | ObjectKind::Bling(_) | ObjectKind::Sketch(_) => Ok(ObjectStitches::default()),
        ObjectKind::Running { path, params } => {
            // The line is flattened finer for a curve gap.
            let gap = if params.has_curve_gap() {
                params.curve_gap_mm
            } else {
                0.0
            };
            let lines = path.flatten(running::flatten_tol(FLATTEN_TOL_MM, gap));
            let runs: Vec<Run> = if params.cording {
                cording_runs(&lines, params.stitch_length_mm, &params.cord.sound())
            } else if let Some(r) = &params.ripple {
                lines
                    .iter()
                    .map(|pl| {
                        let line = Polyline {
                            points: crate::ripple::ripple_line(pl, r),
                            closed: false,
                        };
                        let style = if params.style == RunStyle::Manual {
                            RunStyle::Run
                        } else {
                            params.style
                        };
                        styled_run(&line, params, style)
                    })
                    .collect()
            } else if let Some(m) = &params.motif {
                lines
                    .iter()
                    .map(|pl| Run {
                        closed: pl.closed,
                        fixed: false,
                        ..Run::new(crate::motifs::run(pl, m, params.stitch_length_mm))
                    })
                    .collect()
            } else if let Some(border) = &params.border {
                border_runs(&lines, border, entry, exit)
            } else if matches!(params.pass, RunPass::Redwork | RunPass::Branch) {
                let branch = params.pass == RunPass::Branch;
                let stitches = network::Stitches {
                    len_mm: params.stitch_length_mm,
                    curve_gap_mm: gap,
                    repeats: params.repeats,
                };
                network::network_runs(&lines, entry, &stitches, branch)
                    .into_iter()
                    .map(Run::new)
                    .collect()
            } else {
                lines
                    .iter()
                    .map(|pl| Run {
                        closed: pl.closed,
                        pass: params.pass,
                        exact: params.style == RunStyle::Manual,
                        ..styled_run(pl, params, params.style)
                    })
                    .collect()
            };
            let mut runs: Vec<Run> = runs.into_iter().filter(|r| r.points.len() >= 2).collect();
            // Cut lines (cutwork needles): a trim between the parts, so the
            // needle lifts in each file format (VP3 has no jump of its own,
            // and a stitch there would cut the fabric).
            if params.cut {
                for (i, r) in runs.iter_mut().enumerate() {
                    if i > 0 {
                        r.link = RunLink::Trim;
                    }
                    r.repeats = 1;
                    if !r.times.is_empty() {
                        r.times.clear();
                        r.style = RunStyle::Run;
                    }
                }
            }
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
        ObjectKind::Fill { outer, holes, params } => {
            let outers = outer.flatten(FLATTEN_TOL_MM);
            let holes: Vec<Polyline> = holes.iter().flat_map(|h| h.flatten(FLATTEN_TOL_MM)).collect();
            let runs = fill_runs(&Shape::new(&outers, &holes), params, entry, exit);
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
        ObjectKind::Satin { geometry, params } => match satin::satin_marked(geometry, params, entry, exit) {
            Some((points, under)) if points.len() >= 2 => Ok(ObjectStitches {
                runs: vec![Run {
                    long_jumps: params.auto_jump,
                    under: std::iter::once(0..under).collect(),
                    ..Run::new(points)
                }],
            }),
            _ => Err(StitchError::Empty),
        },
        ObjectKind::Lettering(l) => {
            let runs = lettering_runs(l, entry, exit);
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
        ObjectKind::Applique { pieces, params } => {
            let runs = crate::applique::applique_runs(pieces, params, entry);
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
        ObjectKind::CrossStitch(x) => {
            let runs = crate::cross::cross_runs(x, entry);
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
        ObjectKind::Stitches { path, trims } => {
            let runs: Vec<Run> = stitch_subpaths(path)
                .into_iter()
                .enumerate()
                .map(|(i, mut points)| {
                    // One needle point: a stitch in place.
                    if points.len() == 1 {
                        points.push(points[0]);
                    }
                    Run {
                        style: RunStyle::Manual,
                        link: match i {
                            0 => RunLink::Auto,
                            i if trims.contains(&i) => RunLink::Trim,
                            _ => RunLink::Jump,
                        },
                        exact: true,
                        ..Run::new(points)
                    }
                })
                .collect();
            if runs.is_empty() {
                Err(StitchError::Empty)
            } else {
                Ok(ObjectStitches { runs })
            }
        }
    }
}

/// The needle points of a line with the run settings of `params`, sewn in
/// the style `style`. The plan makes the pattern of the style.
fn styled_run(line: &Polyline, params: &emb_model::RunningParams, style: RunStyle) -> Run {
    let (len, gap) = (params.stitch_length_mm, params.curve_gap_mm);
    let mut times = Vec::new();
    let points = match (style, &params.sculpt) {
        (RunStyle::Sculpture, Some(s)) => {
            let (points, t) = running::sculpt_points(line, s, gap);
            times = t;
            points
        }
        (RunStyle::Run | RunStyle::Sculpture, _) => running::curve_points(line, len, gap, 1),
        // A stitch of these styles goes over two steps.
        (RunStyle::Backstitch | RunStyle::Stemstitch, _) => running::curve_points(line, len / 2.0, gap, 2),
        (RunStyle::Manual, _) => {
            let mut p = line.points.clone();
            p.dedup();
            if line.closed && p.len() > 1 && p.first() != p.last() {
                p.push(p[0]);
            }
            p
        }
    };
    Run {
        repeats: params.repeats,
        style,
        fixed: false,
        times,
        ..Run::new(points)
    }
}

/// Cording: for each part of the line, a run along it, then a trim and a
/// stop to lay the cord, then an open zigzag over the cord, a little wider
/// than the cord (P31, ADR 0326).
fn cording_runs(lines: &[Polyline], stitch_len: f64, cord: &emb_model::Cord) -> Vec<Run> {
    let zigzag = emb_model::SatinParams {
        spacing_mm: cord.hold_spacing_mm,
        pull_compensation_mm: 0.0,
        underlay: Underlay::None,
        ..emb_model::SatinParams::with_pattern(emb_model::ColumnPattern::Zigzag)
    };
    let mut place = Vec::new();
    let mut cover = Vec::new();
    for pl in lines {
        let pts = running::running_points(pl, stitch_len);
        if pts.len() < 2 {
            continue;
        }
        let end = pts[pts.len() - 1];
        place.push(Run {
            closed: pl.closed,
            fixed: false,
            ..Run::new(pts)
        });
        let Some(path) = path_of_polyline(pl) else { continue };
        let g = SatinGeometry::from_centerline(&path, cord.hold_width_mm());
        if let Some(z) = satin::satin(&g, &zigzag, end, None) {
            cover.push(Run::new(z));
        }
    }
    // A trim, then the stop: the operator lays the cord, and the zigzag
    // starts with lock stitches.
    if let Some(first) = cover.first_mut() {
        first.stop = Some(StopReason::PlaceCord);
        first.link = RunLink::Trim;
    }
    place.into_iter().chain(cover).collect()
}

/// A path through the points of a polyline (closed if it is closed).
fn path_of_polyline(pl: &Polyline) -> Option<emb_geom::Path> {
    let (&first, rest) = pl.points.split_first()?;
    let path = rest
        .iter()
        .fold(emb_geom::Path::new().move_to(first), |p, q| p.line_to(*q));
    Some(if pl.closed { path.close() } else { path })
}

/// The lines of the columns of a line with a width: with lap corners, a
/// column ends at each corner and the next one starts there.
fn border_parts(pl: &Polyline, border: &LineBorder) -> Vec<emb_geom::Path> {
    if border.corner != emb_model::Corner::Lap {
        return path_of_polyline(pl).into_iter().collect();
    }
    crate::effects::lap_parts(pl, border.limits.lap_mm(border.width_mm), border.limits.corner_cos())
        .into_iter()
        .filter_map(|points| path_of_polyline(&Polyline { points, closed: false }))
        .collect()
}

/// A line with a border: each subpath sews as a column of the border width
/// along it, from the end nearer to the needle. Cap corners cut the outer
/// edge straight; lap corners sew each part between corners as a column of
/// its own, longer by half the width so the parts overlap.
fn border_runs(lines: &[Polyline], border: &LineBorder, entry: Point, exit: Option<Point>) -> Vec<Run> {
    let parts: Vec<emb_geom::Path> = lines.iter().flat_map(|pl| border_parts(pl, border)).collect();
    let mut needle = entry;
    let mut runs = Vec::new();
    for (i, path) in parts.iter().enumerate() {
        let geometry = border.geometry(path);
        let last = i + 1 == parts.len();
        let exit = if last { exit } else { None };
        if let Some((points, under)) = satin::satin_marked(&geometry, &border.column, needle, exit)
            && points.len() >= 2
        {
            needle = points[points.len() - 1];
            runs.push(Run {
                long_jumps: border.column.auto_jump,
                under: std::iter::once(0..under).collect(),
                ..Run::new(points)
            });
        }
    }
    runs
}

/// The box of the parts of a letter.
/// A fixed letter that sews the other way must save at least this much of
/// the way from the needle to it and from it to the next letter, in mm, so
/// that a letter keeps the direction of its route where both ways are
/// about the same (ADR 0220).
const FLIP_GAIN_MM: f64 = 1.0;

/// `true` if `k` sews the same the other way: a satin column or a run
/// with ends (not a ring) and no setting that has a direction (a lean,
/// bands, an accordion profile, a pattern along the column, puff ends, an
/// omitted last stitch, a motif, a border, a ripple, cording, a cut line or
/// stem stitch, whose stitches lie to one side of the direction).
fn flips_freely(k: &ObjectKind) -> bool {
    use emb_model::{ColumnPattern, RunStyle};
    match k {
        ObjectKind::Satin { geometry, params: p } => {
            !geometry.rail_a.is_closed()
                && matches!(
                    p.pattern,
                    ColumnPattern::Satin | ColumnPattern::Zigzag | ColumnPattern::Tatami { .. }
                )
                && p.lean_deg == 0.0
                && p.band.is_none()
                && p.accordion.is_none()
                && p.share.is_none()
                && !p.puff
                && !p.omit_last
                && p.motif.is_none()
                && p.split_pattern.is_none()
        }
        ObjectKind::Running { path, params: p } => {
            !path.is_closed()
                && p.style != RunStyle::Stemstitch
                && p.motif.is_none()
                && p.border.is_none()
                && p.ripple.is_none()
                && !p.cording
                && !p.cut
        }
        _ => false,
    }
}

/// The letters of `l` that sew the other way, in the order of `letters`
/// (ADR 0220): a fixed letter of one part that flips freely (a bar, an
/// "I"), when the way from the needle to its start and from its end to
/// the next letter in `seq` (or to `exit` after the last letter) has fewer
/// trims the other way (a step longer than the **Trim over** of the
/// lettering is a trim; the audit of 2026-12-14: a flip that saved 1.9 mm
/// cost a trim), or the same trims and is [`FLIP_GAIN_MM`] shorter. A fixed letter of more parts
/// keeps its route: its travel runs lie under the parts that sew after
/// them. The next letter starts at the start of its first part (either
/// end, if it is a letter of one part that flips freely), else at its box.
/// The needle after a letter is the end of its last part with ends, or the
/// middle of its box.
fn flipped_letters(
    l: &emb_model::Lettering,
    seq: &[usize],
    entry: Point,
    exit: Option<Point>,
) -> Vec<Option<ObjectKind>> {
    let mut out = vec![None; l.letters.len()];
    let mut needle = entry;
    for (n, &li) in seq.iter().enumerate() {
        let letter = &l.letters[li];
        let next = seq.get(n + 1).map(|&k| &l.letters[k]);
        let starts: Vec<Point> = match next.map(|nl| (nl, nl.parts.as_slice())) {
            Some((nl, [part])) if nl.fixed && flips_freely(part) => {
                part_ends(part).map(|(a, b)| vec![a, b]).unwrap_or_default()
            }
            Some((nl, parts)) if nl.fixed => parts
                .first()
                .and_then(part_ends)
                .map(|(a, _)| vec![a])
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let next_box = next.and_then(letter_box);
        let last = n + 1 == seq.len();
        let ahead = |p: Point| {
            if !starts.is_empty() {
                starts.iter().map(|s| s.distance(p)).fold(f64::MAX, f64::min)
            } else if let Some(b) = next_box {
                nearest_in(&b, p).distance(p)
            } else if let (Some(x), true) = (exit, last) {
                x.distance(p)
            } else {
                0.0
            }
        };
        let one = match letter.parts.as_slice() {
            [part] if letter.fixed && flips_freely(part) => part_ends(part).map(|e| (part, e)),
            _ => None,
        };
        if let Some((part, (start, end))) = one {
            // The trims and the length of the way, each way.
            let way = |from: f64, to: f64| {
                let trims = usize::from(from > l.trim_over_mm) + usize::from(to > l.trim_over_mm);
                (trims, from + to)
            };
            let keep = way(needle.distance(start), ahead(end));
            let other = way(needle.distance(end), ahead(start));
            if other.0 < keep.0 || (other.0 == keep.0 && other.1 + FLIP_GAIN_MM <= keep.1) {
                let mut k = part.clone();
                emb_model::editing::reverse_kind(&mut k);
                out[li] = Some(k);
                needle = start;
            } else {
                needle = end;
            }
            continue;
        }
        needle = letter
            .parts
            .iter()
            .rev()
            .find_map(part_ends)
            .map(|(_, e)| e)
            .or_else(|| letter_box(letter).map(|b| b.center()))
            .unwrap_or(needle);
    }
    out
}

/// The area of a lettering part as rings (even-odd): where its stitches
/// cover the fabric.
///
/// A part with an open stitch type (zigzag, E stitch, motifs) hides
/// nothing: it has no area here (P27 Milestone 6, ADR 0295).
fn part_area(k: &ObjectKind) -> Vec<Vec<Point>> {
    if is_open(k) {
        return Vec::new();
    }
    let rings = |p: &emb_geom::Path| -> Vec<Polyline> { p.flatten(0.1) };
    match k {
        ObjectKind::Satin { geometry, .. } => {
            let (a, b) = (rings(&geometry.rail_a), rings(&geometry.rail_b));
            match (a.first(), b.first()) {
                // A ring column (as in "O"): the area between two closed rails.
                (Some(a), Some(b)) if a.closed && b.closed => vec![a.points.clone(), b.points.clone()],
                (Some(a), Some(b)) => vec![a.points.iter().chain(b.points.iter().rev()).copied().collect()],
                _ => Vec::new(),
            }
        }
        ObjectKind::Fill { outer, holes, .. } => std::iter::once(outer)
            .chain(holes)
            .flat_map(rings)
            .map(|pl| pl.points)
            .collect(),
        _ => Vec::new(),
    }
}

/// The stitch type of a part is open: the fabric, and each travel stitch
/// on it, shows between its stitches.
fn is_open(k: &ObjectKind) -> bool {
    match k {
        ObjectKind::Satin { params, .. } => params.pattern.is_open(),
        ObjectKind::Fill { params, .. } => params.pattern.is_open(),
        _ => false,
    }
}

/// The travel from `a` to `b` is under one of `areas` (so the stitches of
/// that area cover it): every point of it, except near its ends, is inside.
fn hidden(a: Point, b: Point, areas: &[Vec<Vec<Point>>]) -> bool {
    let len = a.distance(b);
    let steps = (len / 0.25).ceil().max(1.0) as usize;
    (0..=steps).map(|i| a.lerp(b, i as f64 / steps as f64)).all(|p| {
        p.distance(a) < 0.3
            || p.distance(b) < 0.3
            || areas
                .iter()
                .any(|rings| rings.iter().filter(|r| emb_geom::region::ring_contains(r, p)).count() % 2 == 1)
    })
}

/// The ends of a satin column (the middle of each end), if it has two.
fn satin_ends(k: &ObjectKind) -> Option<(Point, Point)> {
    let ObjectKind::Satin { geometry, .. } = k else {
        return None;
    };
    let ends = |path: &emb_geom::Path| {
        let pts: Vec<Point> = path.points().collect();
        Some((*pts.first()?, *pts.last()?))
    };
    let ((a0, a1), (b0, b1)) = (ends(&geometry.rail_a)?, ends(&geometry.rail_b)?);
    (a0.distance(a1) > 1e-6).then(|| (a0.midpoint(b0), a1.midpoint(b1)))
}

/// The start edge and the end edge of a part that has them: the ends of
/// the two rails of a satin column, or the ends of an open line of run
/// stitches (each as an edge with no length).
fn part_edges(k: &ObjectKind) -> Option<((Point, Point), (Point, Point))> {
    match k {
        ObjectKind::Satin { geometry, .. } => {
            let ends = |path: &emb_geom::Path| {
                let pts: Vec<Point> = path.points().collect();
                Some((*pts.first()?, *pts.last()?))
            };
            let ((a0, a1), (b0, b1)) = (ends(&geometry.rail_a)?, ends(&geometry.rail_b)?);
            (a0.distance(a1) > 1e-6).then_some(((a0, b0), (a1, b1)))
        }
        _ => part_ends(k).map(|(a, b)| ((a, a), (b, b))),
    }
}

/// The shortest stitch of a travel run in a fixed letter, in mm.
const MIN_TRAVEL_MM: f64 = 0.4;

/// Takes out the points of `points` that are nearer than `min` to the
/// point before them. The first and the last point stay.
fn thin_points(points: &mut Vec<Point>, min: f64) {
    if points.len() < 3 {
        return;
    }
    let last = points[points.len() - 1];
    let mut out = vec![points[0]];
    for &p in &points[1..points.len() - 1] {
        let near_last = p.distance(last) < min;
        if out.last().is_some_and(|q| q.distance(p) >= min) && !near_last {
            out.push(p);
        }
    }
    out.push(last);
    *points = out;
}

/// The travel of a fixed letter from `needle` to the first point of `run`
/// along the edges where the font joins two parts: along the end edge of
/// the part before to `p`, to `q` on the start edge of this part, and along
/// that edge to the first point. The two points go into `run` as travel. Not
/// when the straight line goes near them already, when it goes along the
/// two `edges` (two parts with one edge: a cut column), or when the parts
/// that sew from now on (`unsewn`) cover the straight line.
fn along_edges(run: &mut Run, needle: Point, (p, q): (Point, Point), edges: [Edge; 2], unsewn: &[&ObjectKind]) {
    let Some(&start) = run.points.first() else {
        return;
    };
    let on_edges = |w: Point| edges.iter().any(|e| w.distance_to_segment(e.0, e.1) <= EDGE_WAY_MM);
    if (0..=8).all(|i| on_edges(needle.lerp(start, f64::from(i) / 8.0))) {
        return;
    }
    let off = |w: Point| w.distance_to_segment(needle, start) > EDGE_WAY_MM;
    if !off(p) && !off(q) {
        return;
    }
    let areas: Vec<Vec<Vec<Point>>> = unsewn.iter().map(|k| part_area(k)).collect();
    if hidden(needle, start, &areas) {
        return;
    }
    let mut way: Vec<Point> = Vec::with_capacity(2);
    for w in [p, q] {
        let last = way.last().copied().unwrap_or(needle);
        if w.distance(last) >= MIN_TRAVEL_MM && w.distance(start) >= MIN_TRAVEL_MM {
            way.push(w);
        }
    }
    let k = way.len();
    if k == 0 {
        return;
    }
    run.points.splice(0..0, way);
    for r in &mut run.travel {
        *r = r.start + k..r.end + k;
    }
    run.travel.insert(0, 0..k);
}

/// The points of the edges `a` and `b` that are nearest to each other
/// (from steps along each edge).
fn nearest_points(a: (Point, Point), b: (Point, Point)) -> (Point, Point) {
    const STEPS: usize = 16;
    let along = |e: (Point, Point), i: usize| e.0.lerp(e.1, i as f64 / STEPS as f64);
    let mut best = (f64::MAX, a.0, b.0);
    for i in 0..=STEPS {
        for j in 0..=STEPS {
            let (p, q) = (along(a, i), along(b, j));
            if p.distance(q) < best.0 {
                best = (p.distance(q), p, q);
            }
        }
    }
    (best.1, best.2)
}

/// The start and the end of a part that has them: a satin column with two
/// ends, or an open line of run stitches.
fn part_ends(k: &ObjectKind) -> Option<(Point, Point)> {
    match k {
        ObjectKind::Running { path, .. } => {
            let pts: Vec<Point> = path.points().collect();
            let (a, b) = (*pts.first()?, *pts.last()?);
            (a.distance(b) > 1e-6).then_some((a, b))
        }
        _ => satin_ends(k),
    }
}

/// The point of the outline of `k` nearest `p` (where a fill starts).
fn nearest_on_outline(k: &ObjectKind, p: Point) -> Point {
    let mut best = (f64::MAX, p);
    for path in k.paths() {
        for pl in path.flatten(0.1) {
            let n = pl.points.len();
            let segs = if pl.closed { n } else { n.saturating_sub(1) };
            for i in 0..segs {
                let (a, b) = (pl.points[i], pl.points[(i + 1) % n]);
                let ab = b - a;
                let t = if ab.length_sq() > 0.0 {
                    ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let q = a + ab * t;
                if q.distance(p) < best.0 {
                    best = (q.distance(p), q);
                }
            }
        }
    }
    best.1
}

/// Letters with more parts than this get no full search of their sew order.
const MAX_SEARCH_PARTS: usize = 9;

/// One way to sew a part: its index, and the start and end of a satin
/// (`None`: the part starts at the point of its outline nearest the needle).
type Mode = (usize, Option<(Point, Point)>);

/// The sew order of the parts of one letter, with the fewest trims, then
/// the shortest travel, then the end nearest `target`. A connection needs
/// no trim when it is at most `trim_over` long or the parts that sew after
/// it cover it. `free_entry`: the first connection is not counted (it joins
/// the object before). Returns (part, start, end) for each part; the end is
/// `None` for a part with no fixed ends.
fn plan_letter(
    parts: &[ObjectKind],
    needle: Point,
    target: Option<Point>,
    trim_over: f64,
    free_entry: bool,
) -> Vec<(usize, Point, Option<Point>)> {
    let n = parts.len();
    if n == 0 {
        return Vec::new();
    }
    let modes: Vec<Mode> = (0..n)
        .flat_map(|i| match satin_ends(&parts[i]) {
            Some((a, b)) => vec![(i, Some((a, b))), (i, Some((b, a)))],
            None => vec![(i, None)],
        })
        .collect();
    let center = |i: usize| parts[i].control_bbox().map_or(needle, |b| b.center());
    let start_of = |m: &Mode, from: Point| m.1.map_or_else(|| nearest_on_outline(&parts[m.0], from), |(s, _)| s);
    let end_of = |m: &Mode| m.1.map_or_else(|| center(m.0), |(_, e)| e);
    if n > MAX_SEARCH_PARTS {
        // Too many parts to search: the order of the font, each from its end nearest the needle.
        let mut at = needle;
        return (0..n)
            .map(|i| {
                let m = modes
                    .iter()
                    .filter(|m| m.0 == i)
                    .min_by(|a, b| start_of(a, at).distance(at).total_cmp(&start_of(b, at).distance(at)))
                    .copied()
                    .unwrap_or((i, None));
                let s = start_of(&m, at);
                at = end_of(&m);
                (i, s, m.1.map(|(_, e)| e))
            })
            .collect();
    }
    let areas: Vec<Vec<Vec<Point>>> = parts.iter().map(part_area).collect();
    let inside = |k: usize, p: Point| {
        areas[k]
            .iter()
            .filter(|r| emb_geom::region::ring_contains(r, p))
            .count()
            % 2
            == 1
    };
    // For a connection from `a` to `b`: for each point on it, the parts that cover it.
    let cover = |a: Point, b: Point| -> Vec<u32> {
        let steps = (a.distance(b) / 0.25).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|i| a.lerp(b, i as f64 / steps as f64))
            .filter(|p| p.distance(a) >= 0.3 && p.distance(b) >= 0.3)
            .map(|p| (0..n).filter(|&k| inside(k, p)).fold(0u32, |m, k| m | 1 << k))
            .collect()
    };
    // Connections from the needle (from 0) and from the end of each mode (from 1 + mode).
    let froms: Vec<Point> = std::iter::once(needle).chain(modes.iter().map(&end_of)).collect();
    struct Link {
        dist: f64,
        short: bool,
        cover: Vec<u32>,
    }
    let links: Vec<Vec<Link>> = froms
        .iter()
        .map(|&f| {
            modes
                .iter()
                .map(|m| {
                    let s = start_of(m, f);
                    let dist = f.distance(s);
                    Link {
                        dist,
                        short: dist <= trim_over,
                        cover: if dist <= trim_over { Vec::new() } else { cover(f, s) },
                    }
                })
                .collect()
        })
        .collect();
    let trim = |link: &Link, unsewn: u32| u32::from(!(link.short || link.cover.iter().all(|c| c & unsewn != 0)));
    let all: u32 = (1 << n) - 1;
    let size = 1usize << n;
    // best[mask][mode] = (trims, travel, previous mode)
    let mut best: Vec<Vec<Option<(u32, f64, usize)>>> = vec![vec![None; modes.len()]; size];
    for (j, m) in modes.iter().enumerate() {
        let link = &links[0][j];
        let t = if free_entry { 0 } else { trim(link, all) };
        best[1 << m.0][j] = Some((t, link.dist, usize::MAX));
    }
    let better = |a: (u32, f64), b: Option<(u32, f64, usize)>| b.is_none_or(|b| a.0 < b.0 || (a.0 == b.0 && a.1 < b.1));
    for mask in 1..size {
        for i in 0..modes.len() {
            let Some((t0, d0, _)) = best[mask][i] else { continue };
            if mask & (1 << modes[i].0) == 0 {
                continue;
            }
            let unsewn = all & !(mask as u32);
            for (j, m) in modes.iter().enumerate() {
                if mask & (1 << m.0) != 0 {
                    continue;
                }
                let link = &links[1 + i][j];
                let cost = (t0 + trim(link, unsewn), d0 + link.dist);
                let next = mask | (1 << m.0);
                if better(cost, best[next][j]) {
                    best[next][j] = Some((cost.0, cost.1, i));
                }
            }
        }
    }
    let finish = |j: usize| target.map_or(0.0, |t| end_of(&modes[j]).distance(t));
    let Some(mut j) = (0..modes.len())
        .filter(|&j| best[size - 1][j].is_some())
        .min_by(|&a, &b| {
            let (ta, da, _) = best[size - 1][a].unwrap_or((u32::MAX, 0.0, 0));
            let (tb, db, _) = best[size - 1][b].unwrap_or((u32::MAX, 0.0, 0));
            ta.cmp(&tb).then((da + finish(a)).total_cmp(&(db + finish(b))))
        })
    else {
        return Vec::new();
    };
    let mut order = Vec::with_capacity(n);
    let mut mask = size - 1;
    loop {
        order.push(j);
        let Some((_, _, prev)) = best[mask][j] else { break };
        mask &= !(1 << modes[j].0);
        if prev == usize::MAX {
            break;
        }
        j = prev;
    }
    order.reverse();
    let mut at = needle;
    order
        .into_iter()
        .map(|j| {
            let m = modes[j];
            let s = start_of(&m, at);
            at = end_of(&m);
            (m.0, s, m.1.map(|(_, e)| e))
        })
        .collect()
}

/// How a part of a fixed letter (ADR 0112) joins the part before it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FixedJoin {
    /// With a trim, if the gap is longer than the trim distance and the
    /// parts that sew from now on do not cover it.
    Apart,
    /// With no trim: the end edge of the part before is near the start
    /// edge of this part (the first point and the second point are the
    /// nearest points of the two edges), or the parts that sew from now on
    /// cover the way between them. With the two edges.
    Near(Point, Point, [Edge; 2]),
}

/// An edge of a part: the end or the start of a column.
type Edge = (Point, Point);

/// A way along the edges is used when a point of it is farther than this
/// from the straight line, mm (the half width of a thread and a groove).
const EDGE_WAY_MM: f64 = 0.3;

/// Sewing state of a lettering object.
struct LetterSewer<'a> {
    l: &'a emb_model::Lettering,
    runs: Vec<Run>,
    needle: Point,
    long_gap: RunLink,
    /// The satin and fill parts of the letter that sews, with their areas
    /// and `true` once they are sewn: a satin sews no underlay where
    /// another of them lies (ADR 0163), and a puff column no end stitches
    /// where one sewn before it lies (ADR 0165).
    parts: Vec<(&'a ObjectKind, Vec<Vec<Point>>, bool)>,
    /// The parts in the order and the direction in which they sew, if
    /// [`sewn_parts`] asks for them.
    sewn: Option<Vec<ObjectKind>>,
}

impl<'a> LetterSewer<'a> {
    /// The parts of a letter (`parts`, as it sews them) that a satin does
    /// not sew its underlay on.
    fn start_letter(&mut self, parts: &'a [ObjectKind]) {
        self.parts = parts
            .iter()
            .filter(|p| matches!(p, ObjectKind::Satin { .. } | ObjectKind::Fill { .. }))
            .map(|p| (p, part_area(p), false))
            .filter(|(_, a, _)| !a.is_empty())
            .collect();
    }
}

impl LetterSewer<'_> {
    /// Sews `part` from `from` (to `exit`). `unsewn` are the parts that sew
    /// from now on, `part` too: with `smart`, their stitches can cover a
    /// connection. `fixed`: a part of a fixed letter, and how it joins the
    /// part before it. `stroke`: a run of a fixed letter that is a stroke
    /// of the letter, not a travel run ([`emb_model::PartTuning::stroke`]).
    #[allow(clippy::too_many_arguments)]
    fn sew(
        &mut self,
        part: &ObjectKind,
        from: Point,
        exit: Option<Point>,
        unsewn: &[&ObjectKind],
        smart: bool,
        fixed: Option<FixedJoin>,
        stroke: bool,
    ) {
        if let Some(sewn) = &mut self.sewn {
            let mut kind = part.clone();
            // A letter with no order of its own can sew a column from its
            // other end.
            if fixed.is_none() && part_ends(part).is_some_and(|(a, b)| from.distance(b) < from.distance(a)) {
                emb_model::editing::reverse_kind(&mut kind);
            }
            sewn.push(kind);
        }
        let others: Vec<Vec<Vec<Point>>> = self
            .parts
            .iter()
            .filter(|(p, _, _)| !std::ptr::eq(*p, part))
            .map(|(_, a, _)| a.clone())
            .collect();
        let before: Vec<Vec<Vec<Point>>> = self
            .parts
            .iter()
            .filter(|(p, _, sewn)| *sewn && !std::ptr::eq(*p, part))
            .map(|(_, a, _)| a.clone())
            .collect();
        if let Some(entry) = self.parts.iter_mut().find(|(p, _, _)| std::ptr::eq(*p, part)) {
            entry.2 = true;
        }
        let made = match part {
            ObjectKind::Satin { geometry, params } if !others.is_empty() => {
                match satin::satin_on(geometry, params, from, exit, &others, &before) {
                    Some((points, under)) if points.len() >= 2 => Ok(ObjectStitches {
                        runs: vec![Run {
                            long_jumps: params.auto_jump,
                            under: std::iter::once(0..under).collect(),
                            ..Run::new(points)
                        }],
                    }),
                    _ => Err(StitchError::Empty),
                }
            }
            _ => stitch_kind(part, from, exit),
        };
        let Ok(mut st) = made else {
            return;
        };
        let near = match fixed {
            Some(FixedJoin::Near(p, q, edges)) => Some(((p, q), edges)),
            _ => None,
        };
        let joined = near.is_some();
        let fixed = fixed.is_some();
        // A travel run of a fixed letter turns in the columns that hide it.
        // At a small size two turns are near, and each turn is a needle
        // point: the points that are too near go.
        if fixed && matches!(part, ObjectKind::Running { .. }) {
            for run in &mut st.runs {
                thin_points(&mut run.points, MIN_TRAVEL_MM);
            }
        }
        if let Some(first) = st.runs.first_mut()
            && !self.runs.is_empty()
            && let Some(&p) = first.points.first()
        {
            let short = p.distance(self.needle) <= self.l.trim_over_mm;
            let covered = || {
                let areas: Vec<Vec<Vec<Point>>> = unsewn.iter().map(|k| part_area(k)).collect();
                hidden(self.needle, p, &areas)
            };
            first.link = if short || joined || (smart && covered()) {
                RunLink::Travel
            } else {
                self.long_gap
            };
            // In a fixed letter, a part starts where the part before it
            // ends: the first needle point is the same place again. A
            // stroke starts at the needle: its first stitch stays a stitch
            // of the stroke, so a bean stroke sews it three times (ADR 0212;
            // as the link from the needle it was one travel stitch). A
            // travel run keeps its way along the edges (below).
            if fixed
                && first.link == RunLink::Travel
                && p.distance(self.needle) < MIN_TRAVEL_MM
                && first.points.len() > 1
            {
                if stroke {
                    first.points[0] = self.needle;
                } else {
                    first.points.remove(0);
                }
            }
            // The font joins the two parts at their edges: the needle goes
            // along the end edge of the part before (on its end stitches)
            // and along the start edge of this part (under its first
            // stitches). The straight line from the needle to the first
            // point went across the column sewn before when the needle and
            // the first point are at far ends of the two edges: 11 mm in
            // a letter of Fat Face Serif at 42.5 mm (P22 Milestone 1).
            if let Some((pq, edges)) = near
                && first.link == RunLink::Travel
            {
                along_edges(first, self.needle, pq, edges, unsewn);
            }
        }
        // A run in a fixed letter is a travel run (the route makes it under
        // the parts that sew later), in the direction of the route: the
        // plan must not turn it round. As the first run of a lettering the
        // plan turned it to the needle, and a straight travel stitch of up to
        // 27 mm went back over the fabric to the next part (P22 Milestone 1).
        // A stroke of the letter (a thin column sewn as a run) is not travel:
        // it shows, as it must (ADR 0211).
        if fixed && matches!(part, ObjectKind::Running { .. }) {
            for run in &mut st.runs {
                if !stroke {
                    let all = 0..run.points.len().saturating_sub(1);
                    run.travel = Vec::from([all]);
                }
                run.fixed = true;
            }
        }
        if let Some(p) = st.runs.last().and_then(|r| r.points.last()) {
            self.needle = *p;
        }
        self.runs.extend(st.runs);
    }
}

/// The stitch length of a join along the baseline, in mm.
const JOIN_STITCH_MM: f64 = 2.0;
/// How far from the baseline the two ends of a join are at most, as a factor
/// of the height of the letters.
const JOIN_NEAR: f64 = 0.15;

impl LetterSewer<'_> {
    /// Sews the way from the needle, at the end of letter `prev`, to
    /// `start`, where letter `next` starts, with run stitches along the
    /// baseline ([`emb_model::LetterConnection::Baseline`]). Only between
    /// two letters of one word, and only if both ends are near the baseline;
    /// else the letters join as with a trim.
    fn join_baseline(&mut self, prev: usize, next: usize, start: Point) {
        let l = self.l;
        let gap = self.needle.distance(start);
        if self.runs.is_empty() || gap <= l.trim_over_mm {
            return;
        }
        let (a, b) = (&l.letters[prev], &l.letters[next]);
        let (first, last) = if a.index < b.index { (a, b) } else { (b, a) };
        let one_word = a.line == b.line
            && first.index + first.text.chars().count() == last.index
            && !a.text.is_empty()
            && !b.text.is_empty();
        // How far `p` is above or under the baseline of letter `i`.
        let off = |i: usize, p: Point| {
            let c = l.letters[i].center;
            let foot = |x: f64| l.letter_point(i, Point::new(x, 0.0));
            match (foot(0.0), foot(2.0 * c.x)) {
                (Some(u), Some(v)) if u.distance(v) > 1e-6 => {
                    let d = v - u;
                    ((p - u).x * d.y - (p - u).y * d.x).abs() / d.length()
                }
                _ => f64::INFINITY,
            }
        };
        let near = JOIN_NEAR * l.line_size(a.line).0.max(0.0);
        if !one_word || off(prev, self.needle) > near || off(next, start) > near {
            return;
        }
        let steps = (gap / JOIN_STITCH_MM).ceil().clamp(1.0, 200.0) as usize;
        let points: Vec<Point> = (0..=steps)
            .map(|i| self.needle.lerp(start, i as f64 / steps as f64))
            .collect();
        self.needle = start;
        if let Some(sewn) = &mut self.sewn {
            let line = points
                .iter()
                .skip(1)
                .fold(emb_geom::Path::new().move_to(points[0]), |p, q| p.line_to(*q));
            sewn.push(ObjectKind::Running {
                path: line,
                params: emb_model::RunningParams {
                    stitch_length_mm: JOIN_STITCH_MM,
                    ..Default::default()
                },
            });
        }
        self.runs.push(Run {
            link: RunLink::Travel,
            fixed: true,
            ..Run::new(points)
        });
    }
}

/// The runs of a lettering object: the letters in the sew order of the
/// object. A part joins the one before it with a travel stitch when the gap
/// is at most `trim_over_mm`, else with a trim (or a jump, with the jump
/// connection). The last part of the last letter ends near `exit` if it is
/// set.
///
/// In text order, each letter sews the part nearest the needle next. The
/// center-out and closest orders optimize the connections (ADR 0018): the
/// parts of each letter sew in the order and direction with the fewest
/// trims (a longer gap needs no trim when the parts that sew after it cover
/// it), then the shortest travel, ending near the next letter.
fn lettering_runs(l: &emb_model::Lettering, entry: Point, exit: Option<Point>) -> Vec<Run> {
    sew_letters(l, entry, exit, false).0
}

/// The lettering without its appliqué pieces, and the pieces of all its
/// letters, in the sew order, as one appliqué object. `None`: it has none.
fn applique_of_letters(l: &emb_model::Lettering, entry: Point) -> Option<(emb_model::Lettering, ObjectKind)> {
    let params = l.applique_params()?.clone();
    let mut pieces = Vec::new();
    for i in l.sew_sequence(entry) {
        for p in &l.letters[i].parts {
            if let ObjectKind::Applique { pieces: of_part, .. } = p {
                pieces.extend(of_part.iter().cloned());
            }
        }
    }
    let mut rest = l.clone();
    for letter in &mut rest.letters {
        let keep: Vec<bool> = (letter.parts.iter())
            .map(|p| !matches!(p, ObjectKind::Applique { .. }))
            .collect();
        if letter.tuning.len() == letter.parts.len() {
            let mut k = keep.iter();
            letter.tuning.retain(|_| k.next().copied().unwrap_or(true));
        }
        let mut k = keep.iter();
        letter.parts.retain(|_| k.next().copied().unwrap_or(true));
    }
    Some((rest, ObjectKind::Applique { pieces, params }))
}

/// As [`lettering_runs`]; with `list`, also the parts as they sew.
fn sew_letters(l: &emb_model::Lettering, entry: Point, exit: Option<Point>, list: bool) -> (Vec<Run>, Vec<ObjectKind>) {
    use emb_model::{LetterConnection, LetterOrder};
    // A knockout leaves out the area that objects in front cut (ADR 0093).
    let cut = crate::knockout::knocked_out(l);
    let l = cut.as_ref().unwrap_or(l);
    // The appliqué pieces of all letters sew first, as one appliqué (P32,
    // ADR 0340): one stop for the fabric and one to cut it.
    let split = applique_of_letters(l, entry);
    let (l, applique) = match &split {
        Some((rest, applique)) => (rest, Some(applique)),
        None => (l, None),
    };
    let first = match applique {
        Some(ObjectKind::Applique { pieces, params }) => crate::applique::applique_runs(pieces, params, entry),
        _ => Vec::new(),
    };
    let entry = (first.last().and_then(|r| r.points.last())).copied().unwrap_or(entry);
    let smart = !matches!(l.order, LetterOrder::Text | LetterOrder::RightToLeft);
    let seq = l.sew_sequence(entry);
    // A letter of one column can sew the other way (ADR 0220).
    let flipped = flipped_letters(l, &seq, entry, exit);
    let mut w = LetterSewer {
        l,
        runs: first,
        needle: entry,
        long_gap: match l.connection {
            LetterConnection::Trim | LetterConnection::Baseline => RunLink::Trim,
            LetterConnection::Jump => RunLink::Jump,
        },
        parts: Vec::new(),
        sewn: list.then(|| applique.cloned().into_iter().collect()),
    };
    // The end edge of the last part of the letter before, if it is a fixed
    // letter: a fixed letter joins it as it joins its own parts (ADR 0207).
    let mut before: Option<Edge> = None;
    for (n, &li) in seq.iter().enumerate() {
        let letter = &l.letters[li];
        // The parts as the letter sews them: a letter that sews the other
        // way is its reversed copy.
        let parts: &[ObjectKind] = match &flipped[li] {
            Some(k) => std::slice::from_ref(k),
            None => &letter.parts,
        };
        w.start_letter(parts);
        if l.connection == LetterConnection::Baseline
            && let Some(prev) = n.checked_sub(1).map(|k| seq[k])
            && let Some(start) = parts.first().and_then(part_ends).map(|(a, _)| a)
        {
            w.join_baseline(prev, li, start);
        }
        // Where this letter should end: near the next letter.
        let target = match seq.get(n + 1) {
            None => exit,
            Some(_) if !smart => None,
            Some(&next) => letter_box(&l.letters[next])
                .zip(letter_box(letter))
                .map(|(nb, b)| nearest_in(&nb, b.center())),
        };
        if letter.fixed {
            // A letter that a person put in order (ADR 0112): the parts
            // in the order of the font, each column from its start to its
            // end. A part with no ends starts near the needle and ends
            // near the start of the next part.
            let last = parts.len().saturating_sub(1);
            // The end edge of the part before (in this letter, or the last
            // part of the letter before), if it has ends.
            let mut anchor: Option<(Point, Point)> = before.take();
            // Under open stitches the travel of the font shows: it does not
            // sew, and the parts join as near parts do, or with a trim.
            let open = parts.iter().any(is_open);
            let travel = |k: usize| {
                matches!(parts[k], ObjectKind::Running { .. }) && !letter.tuning.get(k).is_some_and(|t| t.stroke)
            };
            for (k, part) in parts.iter().enumerate() {
                if open && travel(k) {
                    continue;
                }
                let ends = part_ends(part);
                let from = ends.map_or(w.needle, |(a, _)| a);
                let next = parts.get(k + 1).and_then(part_ends).map(|(a, _)| a);
                let to = ends.map(|(_, b)| b).or(next).or(if k == last {
                    target.or(exit.filter(|_| n + 1 == seq.len()))
                } else {
                    None
                });
                let unsewn: Vec<&ObjectKind> = parts[k..].iter().collect();
                // The font joins the end of the part before with the start
                // of this part: the two edges are near, or the parts that
                // sew from now on cover the way between them. The needle
                // is on the end edge of the column before, and the first
                // stitch is on the start edge of this column: a travel
                // stitch along an edge lies on the end stitches of its
                // column, so it does not show.
                let edges = part_edges(part);
                let join = anchor
                    .zip(edges)
                    .map(|(a, (s, _))| (nearest_points(a, s), [a, s]))
                    .filter(|&((p, q), _)| {
                        p.distance(q) <= l.trim_over_mm || {
                            let areas: Vec<Vec<Vec<Point>>> = unsewn.iter().map(|k| part_area(k)).collect();
                            hidden(p, q, &areas)
                        }
                    })
                    .map_or(FixedJoin::Apart, |((p, q), edges)| FixedJoin::Near(p, q, edges));
                let stroke = letter.tuning.get(k).is_some_and(|t| t.stroke);
                w.sew(part, from, to, &unsewn, true, Some(join), stroke);
                anchor = edges.map(|(_, b)| b);
            }
            before = anchor;
            continue;
        }
        before = None;
        if smart {
            let plan = plan_letter(&letter.parts, w.needle, target, l.trim_over_mm, w.runs.is_empty());
            let last = plan.len().saturating_sub(1);
            for (k, &(pi, from, end)) in plan.iter().enumerate() {
                let unsewn: Vec<&ObjectKind> = plan[k..].iter().map(|&(i, _, _)| &letter.parts[i]).collect();
                let to = if k == last { end.or(target) } else { end };
                w.sew(&letter.parts[pi], from, to, &unsewn, true, None, false);
            }
            continue;
        }
        let mut left: Vec<&ObjectKind> = letter.parts.iter().collect();
        while !left.is_empty() {
            let needle = w.needle;
            let dist = |k: &ObjectKind| {
                k.control_bbox()
                    .map_or(f64::MAX, |b| nearest_in(&b, needle).distance(needle))
            };
            let i = (0..left.len())
                .min_by(|&a, &b| dist(left[a]).total_cmp(&dist(left[b])))
                .unwrap_or(0);
            let part = left.remove(i);
            let last = left.is_empty() && n + 1 == seq.len();
            w.sew(part, needle, if last { exit } else { None }, &[], false, None, false);
        }
    }
    (w.runs, w.sewn.unwrap_or_default())
}

/// The parts of the lettering `obj` as the stitch plan sews them, each with its
/// thread: in the order of the color blocks (ADR 0297), of the lines and of
/// the letters, each part in its direction, with the joins along the
/// baseline and with no travel run of the font that does not sew. For the
/// Ink/Stitch file and for Break Apart, whose objects sew in the order in
/// which they come. The needle comes from the start point of the object, or
/// from the first letter. A knockout cuts the parts. Empty for another kind, or
/// for lettering that is too large to sew.
pub fn sewn_parts(obj: &DesignObject) -> Vec<(emb_model::ThreadId, ObjectKind)> {
    let ObjectKind::Lettering(l) = &obj.kind else {
        return Vec::new();
    };
    if too_large(obj) {
        return Vec::new();
    }
    let first = l.letters.first().and_then(|x| x.parts.first());
    let first = first.and_then(|p| {
        part_ends(p)
            .map(|e| e.0)
            .or_else(|| p.control_bbox().map(|b| b.center()))
    });
    let mut needle = obj.start.or(first).unwrap_or_default();
    let blocks = (l.color_blocks(obj.thread)).unwrap_or_else(|| vec![(obj.thread, l.letters.clone())]);
    let last = blocks.len().saturating_sub(1);
    let mut one = (**l).clone();
    let mut out = Vec::new();
    for (k, (thread, letters)) in blocks.into_iter().enumerate() {
        one.letters = letters;
        let (runs, parts) = sew_letters(&one, needle, obj.end.filter(|_| k == last), true);
        if let Some(p) = runs.last().and_then(|r| r.points.last()) {
            needle = *p;
        }
        out.extend(parts.into_iter().map(|p| (thread, p)));
    }
    out
}

/// Lettering with letters or parts in threads of their own (P27 Milestone
/// 5, ADR 0297), for an object with the thread `own`: block after block, each
/// block as lettering of one color. The first run of a block has its thread.
fn colored_letters(
    l: &emb_model::Lettering,
    own: emb_model::ThreadId,
    entry: Point,
    exit: Option<Point>,
) -> Result<ObjectStitches, StitchError> {
    let mut runs: Vec<Run> = Vec::new();
    // Each block cuts its knockout ([`lettering_runs`]).
    match l.color_blocks(own) {
        None => runs = lettering_runs(l, entry, exit),
        Some(blocks) => {
            let mut one = l.clone();
            let mut needle = entry;
            let last = blocks.len().saturating_sub(1);
            for (k, (thread, letters)) in blocks.into_iter().enumerate() {
                one.letters = letters;
                let mut of_block = lettering_runs(&one, needle, exit.filter(|_| k == last));
                for r in &mut of_block {
                    r.thread = (thread != own).then_some(thread);
                }
                if let (Some(first), false) = (of_block.first_mut(), runs.is_empty()) {
                    first.link = RunLink::Trim;
                }
                if let Some(p) = of_block.last().and_then(|r| r.points.last()) {
                    needle = *p;
                }
                runs.extend(of_block);
            }
        }
    }
    if runs.is_empty() {
        return Err(StitchError::Empty);
    }
    Ok(ObjectStitches { runs })
}

/// The underlay layers that `Auto` selects for a fill shape.
pub fn auto_fill_underlay(shape: &Shape) -> Vec<UnderlayLayer> {
    let area: f64 = shape.regions.iter().map(|r| r.area()).sum();
    if area < AUTO_FILL_MIN_AREA || shape.inset(AUTO_FILL_INSET_MM).is_empty() {
        return Vec::new();
    }
    vec![UnderlayLayer::Tatami {
        inset_mm: AUTO_FILL_INSET_MM,
        spacing_mm: AUTO_FILL_SPACING_MM,
        angle_deg: 90.0,
        stitch_mm: 0.0,
    }]
}

/// The underlay layers that `Light` selects for a fill shape: an edge walk
/// for shapes that `Auto` gives underlay.
pub fn light_fill_underlay(shape: &Shape) -> Vec<UnderlayLayer> {
    if auto_fill_underlay(shape).is_empty() {
        return Vec::new();
    }
    vec![UnderlayLayer::edge_walk(AUTO_FILL_INSET_MM)]
}

/// The underlay layers that `Heavy` selects for a fill shape: an edge walk,
/// the tatami of `Auto`, and a second tatami along the top rows. A small
/// shape gets the edge walk only.
pub fn heavy_fill_underlay(shape: &Shape) -> Vec<UnderlayLayer> {
    if shape.inset(AUTO_FILL_INSET_MM).is_empty() {
        return Vec::new();
    }
    let mut v = vec![UnderlayLayer::edge_walk(AUTO_FILL_INSET_MM)];
    let auto = auto_fill_underlay(shape);
    if !auto.is_empty() {
        v.extend(auto);
        v.push(UnderlayLayer::Tatami {
            inset_mm: AUTO_FILL_INSET_MM,
            spacing_mm: HEAVY_FILL_SPACING_MM,
            angle_deg: 0.0,
            stitch_mm: 0.0,
        });
    }
    v
}

/// The underlay layers that `Lace` selects for a fill shape (free-standing
/// lace): the edge walk two times on the same needle points, so its threads
/// lock, and the tatami of `Auto` across the top rows.
pub fn lace_fill_underlay(shape: &Shape) -> Vec<UnderlayLayer> {
    if shape.inset(AUTO_FILL_INSET_MM).is_empty() {
        return Vec::new();
    }
    let edge = UnderlayLayer::edge_walk(AUTO_FILL_INSET_MM);
    let mut v = vec![edge.clone(), edge];
    v.extend(auto_fill_underlay(shape));
    v
}

/// The underlay layers of the setting `u` for a fill shape.
fn fill_underlay_layers(shape: &Shape, u: &Underlay) -> Vec<UnderlayLayer> {
    match u {
        Underlay::Auto => auto_fill_underlay(shape),
        Underlay::Light => light_fill_underlay(shape),
        Underlay::Heavy => heavy_fill_underlay(shape),
        Underlay::Double => {
            let mut v = auto_fill_underlay(shape);
            if let Some(UnderlayLayer::Tatami {
                inset_mm, spacing_mm, ..
            }) = v.first().cloned()
            {
                v = vec![
                    UnderlayLayer::Tatami {
                        inset_mm,
                        spacing_mm,
                        angle_deg: 45.0,
                        stitch_mm: 0.0,
                    },
                    UnderlayLayer::Tatami {
                        inset_mm,
                        spacing_mm,
                        angle_deg: -45.0,
                        stitch_mm: 0.0,
                    },
                ];
            }
            v
        }
        Underlay::Lace => lace_fill_underlay(shape),
        Underlay::None => Vec::new(),
        Underlay::Custom(l) => l.iter().take(UnderlayLayer::MAX_LAYERS).cloned().collect(),
    }
}

/// The underlay layers that a fill or a satin column sews: the layers of
/// its underlay setting for its shape or its width (the writer of Ink/Stitch
/// files needs them, ADR 0136). `None` for the other kinds. Tatami angles
/// are relative to the fill angle.
pub fn underlay_layers(kind: &ObjectKind) -> Option<Vec<UnderlayLayer>> {
    match kind {
        ObjectKind::Fill { outer, holes, params } => {
            let outers = outer.flatten(FLATTEN_TOL_MM);
            let holes: Vec<Polyline> = holes.iter().flat_map(|h| h.flatten(FLATTEN_TOL_MM)).collect();
            Some(fill_underlay_layers(&Shape::new(&outers, &holes), &params.underlay))
        }
        // A band after the first has no underlay (the first band sews the
        // underlay of the whole column).
        ObjectKind::Satin { params, .. } if params.active_band().is_some_and(|b| !b.sews_underlay()) => {
            Some(Vec::new())
        }
        ObjectKind::Satin { geometry, params } => {
            let width = crate::satin::Column::new(geometry).map_or(0.0, |c| c.mean_width());
            Some(crate::satin::underlay_layers(&params.underlay, width))
        }
        _ => None,
    }
}

/// The underlay layers that `kind` sews where its underlay setting is
/// `from`: those of its columns, or with `fill` those of its fills. A line
/// with a width has columns, and lettering has columns and fills. The widths
/// of the letters are not the same, so their layers can be different: these
/// are the layers of most of the parts. `None` with no such part.
pub fn main_underlay_layers(kind: &ObjectKind, from: &Underlay, fill: bool) -> Option<Vec<UnderlayLayer>> {
    let mut found: Vec<(Vec<UnderlayLayer>, usize)> = Vec::new();
    let mut add = |layers: Option<Vec<UnderlayLayer>>| {
        let Some(layers) = layers else { return };
        match found.iter_mut().find(|(l, _)| *l == layers) {
            Some((_, n)) => *n += 1,
            None => found.push((layers, 1)),
        }
    };
    let part = |k: &ObjectKind| match k {
        ObjectKind::Fill { params, .. } if fill && params.underlay == *from => underlay_layers(k),
        ObjectKind::Satin { params, .. } if !fill && params.underlay == *from => underlay_layers(k),
        _ => None,
    };
    match kind {
        ObjectKind::Running { path, params } => {
            let border = params.border.as_ref().filter(|b| !fill && b.column.underlay == *from)?;
            for pl in path.flatten(FLATTEN_TOL_MM) {
                for path in border_parts(&pl, border) {
                    let column = crate::satin::Column::new(&border.geometry(&path));
                    add(column.map(|c| crate::satin::underlay_layers(from, c.mean_width())));
                }
            }
        }
        ObjectKind::Lettering(l) => l.parts().for_each(|k| add(part(k))),
        _ => add(part(kind)),
    }
    // The first of the most common ones.
    let most = found.iter().map(|(_, n)| *n).max()?;
    found.into_iter().find(|(_, n)| *n == most).map(|(l, _)| l)
}

/// The row split of a fill sewn as tatami rows (tatami, program split, user
/// split, with their carving stamps); `None` for the other fill types.
fn row_split(shape: &Shape, p: &FillParams) -> Option<crate::fill::RowSplit> {
    let mut split = crate::fill::RowSplit::default();
    match &p.pattern {
        FillPattern::Tatami => {}
        FillPattern::Gradient { line, stops, color } => {
            split.keep = Some(crate::tartan::gradient_keep(shape, p.angle_deg, *line, stops, *color));
        }
        FillPattern::ProgramSplit { pattern, scale } if pattern.has_plain_fill() || p.center().is_some() => {
            let tiles = emb_model::split::Tiles::new(pattern, *scale);
            split.tiles = Some((tiles, p.center().unwrap_or(Point::ZERO)));
        }
        FillPattern::ProgramSplit { pattern, scale } => {
            // A tile less than 0.5 mm wide (a wrong value) would give no end of needle points.
            split.pattern = Some((pattern.rows.clone(), (pattern.width_mm * scale.max(0.1)).max(0.5)));
        }
        FillPattern::UserSplit { lines } => {
            split.lines = lines.clone();
            split.only_lines = true;
        }
        _ => return None,
    }
    if p.pattern.takes_stamps() {
        split.lines.extend(p.stamps.iter().flat_map(|s| s.lines()));
    }
    if p.pattern.has_row_offsets() {
        split.offsets = p.row_offsets.clone();
        split.random = (p.row_random_percent / 100.0).clamp(0.0, 1.0);
    }
    split.ends = p.row_ends;
    split.pull_b_mm = p.pull_b_mm;
    split.pull_percent = p.pull_percent;
    split.jagged_mm = p.jagged_sides();
    split.accordion = p.accordion.clone();
    split.share = p.active_share().copied();
    Some(split)
}

/// An underlay past the edge stays this far inside the area of its travel,
/// mm, so that rounding puts no needle point outside it.
const CLIP_MM: f64 = 0.01;
/// How much smaller [`FillUnderlay::core`] is than the shape, mm.
const CORE_MM: f64 = 0.05;

/// The underlay of a fill, for all of its shape or for one section.
struct FillUnderlay<'a> {
    layers: &'a [UnderlayLayer],
    /// For each layer that goes past the edge: the area of the fill with the
    /// layer, and the travel in it.
    around: &'a [Option<(Shape, Travel)>],
    /// With underlay for each section: the shape of the fill, a hair
    /// smaller, so that it leaves no gap to the edge of a section.
    core: Option<Shape>,
    /// The travel in the fill.
    home: &'a Travel,
    angle_deg: f64,
    entry: Point,
}

impl<'a> BeforeSection<'a> for FillUnderlay<'a> {
    /// Sews the layers under `part`: the shape of the fill, or a section.
    fn sew(&self, part: &Shape, sewer: &mut Sewer<'a>) {
        let from = sewer.place();
        for (layer, around) in self.layers.iter().zip(self.around) {
            let inset = layer.inset_mm().max(-satin::MAX_OUTSET_MM);
            let mut area = part.inset(inset);
            if let Some((outer, travel)) = around {
                // A section grows only past the edge of the fill, not over
                // the rows of the section next to it.
                if let Some(core) = &self.core {
                    let past = emb_geom::region::intersection(&area.regions, &outer.regions);
                    let past = emb_geom::region::difference(&past, &core.regions);
                    area.regions = emb_geom::region::union(&part.regions, &past);
                }
                sewer.enter(travel);
            }
            match *layer {
                UnderlayLayer::Tatami {
                    spacing_mm,
                    angle_deg,
                    stitch_mm,
                    ..
                } => {
                    let t = Tatami {
                        spacing_mm,
                        angle_deg: self.angle_deg + angle_deg,
                        stitch_len_mm: satin::layer_stitch(stitch_mm, UNDERLAY_LEN_MM),
                        pull_comp_mm: 0.0,
                        staggers: FILL_STAGGERS,
                        split: crate::fill::RowSplit::default(),
                    };
                    sew_tatami(&area, &t, self.entry, None, sewer);
                }
                UnderlayLayer::EdgeWalk { stitch_mm, .. } => {
                    let len = satin::layer_stitch(stitch_mm, UNDERLAY_LEN_MM);
                    for ring in area.rings() {
                        let line = Polyline {
                            points: ring.clone(),
                            closed: true,
                        };
                        let mut pts = running::running_points(&line, len);
                        // Start the loop at its point nearest to the needle.
                        let at = sewer.needle().unwrap_or(self.entry);
                        pts.pop();
                        let start = (0..pts.len())
                            .min_by(|&i, &j| pts[i].distance(at).total_cmp(&pts[j].distance(at)))
                            .unwrap_or(0);
                        pts.rotate_left(start);
                        if let Some(&first) = pts.first() {
                            pts.push(first);
                            sewer.go_to(first);
                            sewer.stitch(pts.into_iter().skip(1));
                        }
                    }
                }
                // These layers are for satin columns.
                UnderlayLayer::CenterWalk { .. } | UnderlayLayer::Zigzag { .. } => {}
            }
            if around.is_some() {
                sewer.enter(self.home);
            }
        }
        sewer.mark_under(from);
    }
}

/// Needle paths of a fill: underlay, then the top rows. Underlay tatami
/// angles are relative to the fill angle.
fn fill_runs(shape: &Shape, p: &FillParams, entry: Point, exit: Option<Point>) -> Vec<Run> {
    let hole = crate::curves::with_hole(shape, p);
    let shape = hole.as_ref().unwrap_or(shape);
    if shape.is_empty() {
        return Vec::new();
    }
    let travel = Travel::with_margin(shape, p.own_travel_margin().unwrap_or(0.0));
    let layers = fill_underlay_layers(shape, &p.underlay);
    let split = row_split(shape, p);
    // The areas of the layers that go past the edge, for the travel in them.
    let around: Vec<Option<(Shape, Travel)>> = layers
        .iter()
        .map(|l| {
            (l.inset_mm() < 0.0).then(|| {
                let inset = l.inset_mm().max(-satin::MAX_OUTSET_MM);
                // The layer stays a hair inside the area of its travel.
                (shape.inset(inset + CLIP_MM), Travel::new(&shape.inset(inset)))
            })
        })
        .collect();
    let mut sewer = Sewer::new(&travel, TRAVEL_LEN_MM);
    sewer.edge_only = p.trapunto;
    // All travel of the fill, also of its underlay, goes along the top rows
    // where it can: the top rows cover it best there. Only straight rows
    // have a direction: the rows of the other patterns (circular, guided,
    // contour...) are curves, and the angle of the fill sent their travel
    // straight across them (P22 Milestone 1).
    if split.is_some() {
        sewer.rows = Some(emb_geom::Transform::rotate_deg(p.angle_deg).apply_vector(Point::new(1.0, 0.0)));
    }
    let underlay = FillUnderlay {
        layers: &layers,
        around: &around,
        core: (p.underlay_by_section && split.is_some()).then(|| shape.inset(CORE_MM)),
        home: &travel,
        angle_deg: p.angle_deg,
        entry,
    };
    let by_section = p.underlay_by_section && split.is_some();
    if !by_section {
        underlay.sew(shape, &mut sewer);
    }
    if let Some(split) = split {
        // The travel between the sections of the top rows goes round the
        // rows that are sewn where it would cross them (ADR 0210: it went
        // straight across them, on top).
        sewer.track_sewn();
        let top = Tatami {
            spacing_mm: p.spacing_mm,
            angle_deg: p.angle_deg,
            stitch_len_mm: p.stitch_length_mm,
            pull_comp_mm: p.pull_compensation_mm,
            staggers: FILL_STAGGERS,
            split,
        };
        if by_section {
            sew_tatami_with(shape, &top, entry, exit, &mut sewer, Some(&underlay));
        } else {
            sew_tatami(shape, &top, entry, exit, &mut sewer);
        }
    } else {
        // Rings and guided rows: the travel between the parts goes round
        // the rows that are sewn, else the needle path starts again (P22
        // Milestone 1: their travel went straight across sewn rows). The
        // fills of columns go round too where that is better
        // (`textures::columns`). The other curved
        // patterns keep their travel.
        if matches!(p.pattern, FillPattern::Circular { .. } | FillPattern::Guided { .. }) {
            sewer.track_sewn();
        }
        crate::curves::sew(shape, p, entry, &mut sewer);
    }
    sewer.finish_runs()
}

pub type CachedStitches = Arc<Result<ObjectStitches, StitchError>>;

/// Cache of object stitches. The key `(ObjectId, revision)` changes when the
/// object changes, and undo brings back an old key, so an undo needs no
/// regeneration. Old entries are removed when the cache is too large.
#[derive(Debug, Default)]
pub struct StitchCache {
    map: HashMap<CacheKey, (CachedStitches, u64)>,
    /// The walks to the first stitch of objects in other ones
    /// ([`StitchCache::walk`]).
    walks: HashMap<WalkKey, Arc<Vec<Point>>>,
    tick: u64,
    hits: u64,
    misses: u64,
}

/// Object id, revision, and the entry point in µm (see [`entry_for`]).
type CacheKey = (ObjectId, u64, Option<(i64, i64)>);

/// Object id, revision, and the two ends and the stitch length in µm.
type WalkKey = (ObjectId, u64, [i64; 5]);

/// The most walks that the cache keeps.
const MAX_WALKS: usize = 4000;

/// The way under the stitches of `obj` from the point of it nearest to
/// `from`, to `to`: along the middle of a column, or in the area of a fill.
/// Empty for other objects, and when there is no way.
fn walk_in(obj: &DesignObject, from: Point, to: Point, len_mm: f64) -> Vec<Point> {
    // The part of the middle line of a column between the two ends.
    let along = |middle: Vec<Point>| {
        let nearest = |to: Point| {
            let at = |i: &usize| middle[*i].distance(to);
            (0..middle.len()).min_by(|a, b| at(a).total_cmp(&at(b)))
        };
        let (Some(a), Some(b)) = (nearest(from), nearest(to)) else {
            return Vec::new();
        };
        let mut way = middle[a.min(b)..=a.max(b)].to_vec();
        if a > b {
            way.reverse();
        }
        way
    };
    let way = match &obj.kind {
        ObjectKind::Satin { geometry, params } if !params.puff => {
            let band = params.active_band().and_then(|b| geometry.band(&b));
            along(band.as_ref().unwrap_or(geometry).middle())
        }
        // A line that sews as a column.
        ObjectKind::Running { path, params } if params.border.as_ref().is_some_and(|b| !b.column.puff) => {
            match &path.flatten(FLATTEN_TOL_MM)[..] {
                [line] if !line.closed => along(running::running_points(line, 0.5)),
                _ => return Vec::new(),
            }
        }
        ObjectKind::Fill { outer, holes, params } if !params.trapunto => {
            let outers = outer.flatten(FLATTEN_TOL_MM);
            let holes: Vec<Polyline> = holes.iter().flat_map(|h| h.flatten(FLATTEN_TOL_MM)).collect();
            let shape = Shape::new(&outers, &holes);
            let edge = |p: Point| {
                let on = |r: &Vec<Point>| {
                    let segments = (0..r.len()).map(|i| p.nearest_on_segment(r[i], r[(i + 1) % r.len()]));
                    segments.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
                };
                let all = shape.rings().filter_map(on);
                all.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            };
            let inside = |p: Point| emb_geom::region::rings_contain(&shape.rings().cloned().collect::<Vec<_>>(), p);
            let a = if inside(from) { Some(from) } else { edge(from) };
            let Some(a) = a else { return Vec::new() };
            // (The way can have only its points between the two ends.)
            let mut way = vec![a];
            match Travel::new(&shape).path(a, to) {
                Some(path) => way.extend(path),
                None => return Vec::new(),
            }
            if way[way.len() - 1].distance(to) > 1e-6 {
                way.push(to);
            }
            way
        }
        _ => return Vec::new(),
    };
    let line = Polyline {
        points: way,
        closed: false,
    };
    running::running_points(&line, len_mm)
}

/// Entries kept beyond the objects in the current design (for undo).
const EXTRA_ENTRIES: usize = 512;

impl StitchCache {
    /// The stitches of `obj` when the needle is at `needle` (design coordinates).
    pub fn get(&mut self, obj: &DesignObject, needle: Point) -> CachedStitches {
        self.tick += 1;
        let entry = entry_for(obj, needle);
        let um = |v: f64| (v * 1000.0).round() as i64;
        let key = (obj.id, obj.revision, entry.map(|p| (um(p.x), um(p.y))));
        if let Some((v, used)) = self.map.get_mut(&key) {
            *used = self.tick;
            self.hits += 1;
            return v.clone();
        }
        self.misses += 1;
        let v = Arc::new(stitch_object(obj, entry.unwrap_or(needle)));
        self.map.insert(key, (v.clone(), self.tick));
        v
    }

    /// As [`walk_in`], kept for the next plan.
    pub(crate) fn walk(&mut self, obj: &DesignObject, from: Point, to: Point, len_mm: f64) -> Arc<Vec<Point>> {
        let um = |v: f64| (v * 1000.0).round() as i64;
        let key = (
            obj.id,
            obj.revision,
            [um(from.x), um(from.y), um(to.x), um(to.y), um(len_mm)],
        );
        if self.walks.len() >= MAX_WALKS {
            self.walks.clear();
        }
        let make = || Arc::new(walk_in(obj, from, to, len_mm));
        self.walks.entry(key).or_insert_with(make).clone()
    }

    /// Removes the least recently used entries above `live + EXTRA_ENTRIES`.
    pub fn trim(&mut self, live: usize) {
        let max = live + EXTRA_ENTRIES;
        if self.map.len() <= max {
            return;
        }
        let mut by_use: Vec<(CacheKey, u64)> = self.map.iter().map(|(k, (_, t))| (*k, *t)).collect();
        by_use.sort_by_key(|(_, t)| *t);
        let remove = self.map.len() - max;
        for (k, _) in by_use.into_iter().take(remove) {
            self.map.remove(&k);
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// (hits, misses) since the cache was made.
    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{Design, RunningParams, ThreadId};

    use super::*;

    fn line_design() -> (Design, ObjectId) {
        let mut d = Design::new("t");
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(10.0, 0.0)),
                params: RunningParams::default(),
            },
        );
        (d, id)
    }

    /// A lettering with one letter of two upright columns: the first one
    /// at X = 20 from the top down, the second one at X = 0 from the
    /// bottom up.
    fn two_columns(fixed: bool) -> emb_model::Lettering {
        let column = |x: f64, from: f64, to: f64| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(
                &Path::new().move_to(Point::new(x, from)).line_to(Point::new(x, to)),
                2.0,
            ),
            params: Default::default(),
        };
        let mut l = emb_model::Lettering::new("H", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![emb_model::Letter {
            text: "H".into(),
            parts: vec![column(20.0, -10.0, 0.0), column(0.0, 0.0, -10.0)],
            fixed,
            ..Default::default()
        }];
        l
    }

    /// The parts of a letter for Break Apart: a column that sews from its other
    /// end has that direction.
    #[test]
    fn the_sewn_parts_have_the_direction_in_which_they_sew() {
        let column = |x: f64| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(
                &Path::new().move_to(Point::new(x, 0.0)).line_to(Point::new(x, -10.0)),
                2.0,
            ),
            params: Default::default(),
        };
        let mut l = emb_model::Lettering::new("H", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![emb_model::Letter {
            text: "H".into(),
            parts: vec![column(0.0), column(4.0)],
            ..Default::default()
        }];
        let mut d = emb_model::Design::new("t");
        let t = d.add_thread("a", emb_model::Rgb(0, 0, 0));
        let id = d.add_object(t, ObjectKind::Lettering(Box::new(l)));
        d.object_mut(id).unwrap().start = Some(Point::new(0.0, 1.0));
        let parts = sewn_parts(d.object(id).unwrap());
        let ends: Vec<(Point, Point)> = parts.iter().map(|p| part_ends(&p.1).unwrap()).collect();
        assert_eq!(ends.len(), 2);
        // Up the first column and down the second one.
        assert!(ends[0].0.y > -1.0 && ends[0].1.y < -9.0, "{ends:?}");
        assert!(ends[1].0.y < -9.0 && ends[1].1.y > -1.0, "{ends:?}");
    }

    /// ADR 0211: a run of a fixed letter is a travel run of its route, but
    /// a run that is a stroke of the letter (a thin column that the layout
    /// sews as a run) is not travel: it shows, as it must.
    #[test]
    fn a_stroke_of_a_fixed_letter_is_not_travel() {
        let run = |a: Point, b: Point| ObjectKind::Running {
            path: Path::new().move_to(a).line_to(b),
            params: RunningParams::default(),
        };
        let letter = |stroke: bool| {
            let mut l = emb_model::Lettering::new("L", Default::default(), 10.0, Point::ZERO);
            l.letters = vec![emb_model::Letter {
                text: "L".into(),
                parts: vec![
                    run(Point::new(0.0, -2.0), Point::new(0.0, -8.0)),
                    ObjectKind::Satin {
                        geometry: emb_model::SatinGeometry::from_centerline(
                            &Path::new().move_to(Point::new(0.0, -10.0)).line_to(Point::ZERO),
                            2.0,
                        ),
                        params: Default::default(),
                    },
                    run(Point::new(1.0, 0.0), Point::new(9.0, 0.0)),
                ],
                fixed: true,
                tuning: vec![
                    Default::default(),
                    Default::default(),
                    emb_model::PartTuning {
                        stroke,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }];
            l
        };
        let runs = lettering_runs(&letter(true), Point::new(0.0, -2.0), None);
        assert_eq!(runs.len(), 3);
        assert!(!runs[0].travel.is_empty(), "the run of the route is travel");
        assert!(runs[2].travel.is_empty(), "the stroke is not: {:?}", runs[2].travel);
        assert!(runs[2].fixed, "it keeps its direction");
        let runs = lettering_runs(&letter(false), Point::new(0.0, -2.0), None);
        assert!(!runs[2].travel.is_empty(), "with no mark, a run is travel");
    }

    /// ADR 0220: a rule under a line of text (a letter of one column, its
    /// route from left to right) sews from its right end when the line
    /// before it ends at the right and the next line starts at the left,
    /// and from its left end when the line before it ends at the left and
    /// the next line starts at the right. A fixed letter of two parts keeps
    /// its route.
    #[test]
    fn a_letter_of_one_column_sews_the_nearer_way() {
        let column = |a: Point, b: Point| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(&Path::new().move_to(a).line_to(b), 1.0),
            params: Default::default(),
        };
        // A letter of two columns at `x`: down its stem, then along its foot.
        let letter_at = |x: f64, y: f64| emb_model::Letter {
            text: "L".into(),
            parts: vec![
                column(Point::new(x, y - 10.0), Point::new(x, y)),
                column(Point::new(x + 0.5, y), Point::new(x + 5.0, y)),
            ],
            fixed: true,
            ..Default::default()
        };
        let rule = emb_model::Letter {
            text: "-".into(),
            parts: vec![column(Point::new(0.0, 3.0), Point::new(35.0, 3.0))],
            fixed: true,
            ..Default::default()
        };
        let starts = |letters: Vec<emb_model::Letter>| -> Vec<Point> {
            let mut l = emb_model::Lettering::new("x", Default::default(), 10.0, Point::ZERO);
            l.letters = letters;
            lettering_runs(&l, Point::new(0.0, -10.0), None)
                .iter()
                .filter_map(|r| r.points.first().copied())
                .collect()
        };
        // The line ends at the right: the rule sews from its right end.
        let s = starts(vec![
            letter_at(0.0, 0.0),
            letter_at(30.0, 0.0),
            rule.clone(),
            letter_at(0.0, 16.0),
        ]);
        let on_rule: Vec<&Point> = s.iter().filter(|p| (p.y - 3.0).abs() < 1.0).collect();
        assert_eq!(on_rule.len(), 1, "{s:?}");
        assert!(on_rule[0].x > 30.0, "from the right: {s:?}");
        // The letters of two parts start at the top of their stems.
        assert!(s.iter().any(|p| (p.x - 30.0).abs() < 0.6 && p.y < -9.0), "{s:?}");
        // The audit of 2026-12-14: a flip that is shorter but has more
        // trims does not happen. The letter before ends 1 mm from the start
        // of the rule (no trim), and the next letter starts 5 mm to the
        // left of it: the other way both steps are trims.
        let mut l = emb_model::Lettering::new("x", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![
            emb_model::Letter {
                text: "-".into(),
                parts: vec![column(Point::new(0.0, 0.0), Point::new(10.0, 0.0))],
                fixed: true,
                ..Default::default()
            },
            emb_model::Letter {
                text: "L".into(),
                parts: vec![
                    column(Point::new(-5.0, 0.0), Point::new(-5.0, 6.0)),
                    column(Point::new(-4.5, 6.0), Point::new(-1.0, 6.0)),
                ],
                fixed: true,
                ..Default::default()
            },
        ];
        assert!(l.trim_over_mm >= 1.0);
        let flipped = flipped_letters(&l, &[0, 1], Point::new(0.6, 0.8), None);
        assert!(flipped[0].is_none(), "the rule keeps its route");
        // A ring (an "O") has no ends to change, and stem stitch lies to one
        // side of its direction: they do not flip.
        let ring = ObjectKind::Satin {
            geometry: emb_model::SatinGeometry {
                rail_a: Path::ellipse(Point::ZERO, 5.0, 5.0),
                rail_b: Path::ellipse(Point::ZERO, 4.0, 4.0),
                rungs: Vec::new(),
            },
            params: Default::default(),
        };
        assert!(!flips_freely(&ring));
        let stem = |style| ObjectKind::Running {
            path: Path::new().move_to(Point::ZERO).line_to(Point::new(10.0, 0.0)),
            params: RunningParams {
                style,
                ..Default::default()
            },
        };
        assert!(flips_freely(&stem(emb_model::RunStyle::Run)));
        assert!(!flips_freely(&stem(emb_model::RunStyle::Stemstitch)));
        // The line ends at the left, the next starts at the right: the rule
        // keeps its route.
        let s = starts(vec![
            letter_at(30.0, 0.0),
            letter_at(0.0, 0.0),
            rule,
            letter_at(30.0, 16.0),
        ]);
        let on_rule: Vec<&Point> = s.iter().filter(|p| (p.y - 3.0).abs() < 1.0).collect();
        assert!(on_rule[0].x < 5.0, "from the left: {s:?}");
    }

    /// ADR 0212: a bean stroke of a fixed letter that starts where the part
    /// before it ends sews its first stitch three times, as its other
    /// stitches. The first needle point was taken out (it is the needle),
    /// and the first stitch was the link to the run: one travel stitch, with
    /// a gap in the stroke.
    #[test]
    fn a_bean_stroke_from_the_needle_sews_its_first_stitch_three_times() {
        let (a, b, c) = (Point::new(0.0, 0.0), Point::new(0.0, -5.0), Point::new(4.0, -9.0));
        let mut l = emb_model::Lettering::new("L", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![emb_model::Letter {
            text: "L".into(),
            parts: vec![
                ObjectKind::Running {
                    path: Path::new().move_to(a).line_to(b),
                    params: RunningParams::default(),
                },
                ObjectKind::Running {
                    path: Path::new().move_to(b + Point::new(0.1, 0.0)).line_to(c),
                    params: RunningParams {
                        stitch_length_mm: 1.8,
                        repeats: 3,
                        ..Default::default()
                    },
                },
            ],
            fixed: true,
            tuning: vec![
                Default::default(),
                emb_model::PartTuning {
                    stroke: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }];
        let mut d = Design::new("bean");
        let t = d.add_thread("t", emb_model::Rgb(0, 0, 0));
        d.add_object(t, ObjectKind::Lettering(Box::new(l)));
        let p = crate::build_plan(&d, &Default::default(), &mut Default::default());
        let pts: Vec<Point> = p
            .stitches
            .records
            .iter()
            .filter(|r| r.kind == emb_model::StitchKind::Stitch)
            .map(|r| r.pos)
            .collect();
        // The stitches of the first segment of the stroke: from the needle
        // at `b` to its next needle point and back.
        let near = |p: Point, q: Point| p.distance(q) < 0.05;
        let first = pts
            .windows(2)
            .position(|w| near(w[0], b) && w[1].distance(c) < b.distance(c) - 0.5);
        let next = pts[first.expect("the stroke starts at the needle") + 1];
        let times = pts
            .windows(2)
            .filter(|w| (near(w[0], b) && near(w[1], next)) || (near(w[0], next) && near(w[1], b)))
            .count();
        assert_eq!(times, 3, "{pts:?}");
    }

    #[test]
    fn a_fixed_letter_sews_in_the_order_and_direction_of_the_font() {
        let ends = |l: &emb_model::Lettering| {
            let runs = lettering_runs(l, Point::new(0.0, -10.0), None);
            let first = runs.first().and_then(|r| r.points.first()).copied().unwrap();
            let last = runs.last().and_then(|r| r.points.last()).copied().unwrap();
            (first, last)
        };
        // The stitch engine starts with the column at the needle, at the
        // end that is nearest.
        let (first, _) = ends(&two_columns(false));
        assert!(first.distance(Point::new(0.0, -10.0)) < 1.5, "{first:?}");
        // The order of the font: the column at X = 20 first, from its top
        // to its bottom; then the column at X = 0, from its bottom to its
        // top.
        let (first, last) = ends(&two_columns(true));
        assert!(first.distance(Point::new(20.0, -10.0)) < 1.5, "{first:?}");
        assert!(last.distance(Point::new(0.0, -10.0)) < 1.5, "{last:?}");
        // The closest order of the letters does not change a fixed letter.
        let mut l = two_columns(true);
        l.order = emb_model::LetterOrder::Closest;
        assert_eq!(ends(&l), (first, last));
    }

    #[test]
    fn a_fixed_letter_joins_parts_along_the_end_of_a_column() {
        // A column 6 mm wide from the bottom to the top, a travel run that
        // starts on its end edge 2.5 mm from the middle, and a column that
        // starts where the run ends.
        let column = |from: (f64, f64), to: (f64, f64), width: f64| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(
                &Path::new()
                    .move_to(Point::new(from.0, from.1))
                    .line_to(Point::new(to.0, to.1)),
                width,
            ),
            params: Default::default(),
        };
        let run = ObjectKind::Running {
            path: Path::new()
                .move_to(Point::new(2.5, -20.0))
                .line_to(Point::new(2.5, -23.0))
                .line_to(Point::new(12.0, -23.0)),
            params: RunningParams::default(),
        };
        let mut l = emb_model::Lettering::new("L", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![emb_model::Letter {
            text: "L".into(),
            parts: vec![
                column((0.0, 0.0), (0.0, -20.0), 6.0),
                run,
                // The run goes under this column, which sews after it.
                column((12.0, -23.0), (-3.0, -23.0), 6.0),
            ],
            fixed: true,
            ..Default::default()
        }];
        let trims = |l: &emb_model::Lettering| {
            lettering_runs(l, Point::ZERO, None)
                .iter()
                .skip(1)
                .filter(|r| r.link == RunLink::Trim)
                .count()
        };
        assert_eq!(trims(&l), 0);
        // A run that starts away from the end of the column needs a trim.
        if let ObjectKind::Running { path, .. } = &mut l.letters[0].parts[1] {
            *path = Path::new()
                .move_to(Point::new(9.0, -12.0))
                .line_to(Point::new(12.0, -23.0));
        }
        assert_eq!(trims(&l), 1);
    }

    /// ADR 0207: a fixed letter joins the letter before it as it joins its
    /// own parts. The column of the first letter ends at the top, 0.2 mm
    /// from the top of the column of the next letter, which starts there:
    /// the needle goes along the two edges, with no trim. 3 mm apart, a
    /// trim.
    #[test]
    fn a_fixed_letter_joins_the_letter_before_along_their_edges() {
        let column = |x: f64, from: f64, to: f64| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry::from_centerline(
                &Path::new().move_to(Point::new(x, from)).line_to(Point::new(x, to)),
                3.0,
            ),
            params: Default::default(),
        };
        let two = |gap: f64| {
            let mut l = emb_model::Lettering::new("II", Default::default(), 10.0, Point::ZERO);
            let letter = |part: ObjectKind| emb_model::Letter {
                text: "I".into(),
                parts: vec![part],
                fixed: true,
                ..Default::default()
            };
            l.letters = vec![letter(column(0.0, 0.0, -10.0)), letter(column(3.0 + gap, -10.0, 0.0))];
            l
        };
        let trims = |l: &emb_model::Lettering| {
            lettering_runs(l, Point::ZERO, None)
                .iter()
                .skip(1)
                .filter(|r| r.link == RunLink::Trim)
                .count()
        };
        assert_eq!(trims(&two(0.2)), 0);
        assert_eq!(trims(&two(3.0)), 1);
    }

    #[test]
    fn a_fixed_letter_goes_along_the_edges_where_two_columns_meet() {
        let rails = |a: [(f64, f64); 2], b: [(f64, f64); 2]| {
            let line = |p: [(f64, f64); 2]| {
                Path::new()
                    .move_to(Point::new(p[0].0, p[0].1))
                    .line_to(Point::new(p[1].0, p[1].1))
            };
            ObjectKind::Satin {
                geometry: emb_model::SatinGeometry {
                    rail_a: line(a),
                    rail_b: line(b),
                    rungs: Vec::new(),
                },
                params: Default::default(),
            }
        };
        // A column from left to right (0 to `len`, 5 mm wide), and a column
        // 10 mm wide down from its lower side: the end edge of the first
        // and the start edge of the second meet at (`len`, 5). The second
        // starts at its rail A, at (0, 5).
        let mut far = 0;
        for len in [10.0, 10.2, 10.4, 10.6] {
            let mut l = emb_model::Lettering::new("L", Default::default(), 10.0, Point::ZERO);
            l.letters = vec![emb_model::Letter {
                text: "L".into(),
                parts: vec![
                    rails([(0.0, 0.0), (len, 0.0)], [(0.0, 5.0), (len, 5.0)]),
                    rails([(0.0, 5.0), (0.0, 15.0)], [(len, 5.0), (len, 15.0)]),
                ],
                fixed: true,
                ..Default::default()
            }];
            let runs = lettering_runs(&l, Point::new(-5.0, 0.0), None);
            assert_eq!(runs.len(), 2);
            assert_eq!(runs[1].link, RunLink::Travel);
            let needle = *runs[0].points.last().unwrap();
            if needle.distance(Point::new(len, 0.0)) < 0.5 {
                far += 1;
            }
            // The travel: from the needle to the end of the travel points of
            // the second column. No point of it is inside the first column.
            let k = runs[1].travel.first().map_or(0, |r| r.end);
            let way: Vec<Point> = std::iter::once(needle)
                .chain(runs[1].points[..=k].iter().copied())
                .collect();
            for w in way.windows(2) {
                for i in 0..=20 {
                    let p = w[0].lerp(w[1], f64::from(i) / 20.0);
                    let inside = p.x > 0.5 && p.x < len - 0.5 && p.y > 0.5 && p.y < 4.5;
                    assert!(
                        !inside,
                        "len {len}: the travel {way:?} goes across the first column at {p:?}"
                    );
                }
            }
        }
        assert!(far > 0, "a case with the needle at the far end of the first column");
    }

    /// Two columns of a fixed letter with the same edge (a cut column): the
    /// straight travel along the edge is the way, with no turn at a corner
    /// of the edge (the audit of 2026-11-26).
    #[test]
    fn a_fixed_letter_with_one_edge_for_two_columns_goes_straight() {
        let line = |p: [(f64, f64); 2]| {
            Path::new()
                .move_to(Point::new(p[0].0, p[0].1))
                .line_to(Point::new(p[1].0, p[1].1))
        };
        let rails = |a: [(f64, f64); 2], b: [(f64, f64); 2]| ObjectKind::Satin {
            geometry: emb_model::SatinGeometry {
                rail_a: line(a),
                rail_b: line(b),
                rungs: Vec::new(),
            },
            params: Default::default(),
        };
        for swap in [false, true] {
            for len in [10.0, 10.2, 10.4, 10.6] {
                let (a2, b2) = ([(0.0, 0.0), (0.0, -10.0)], [(5.0, 0.0), (5.0, -10.0)]);
                let (a2, b2) = if swap { (b2, a2) } else { (a2, b2) };
                let mut l = emb_model::Lettering::new("I", Default::default(), 10.0, Point::ZERO);
                l.letters = vec![emb_model::Letter {
                    text: "I".into(),
                    parts: vec![rails([(0.0, len), (0.0, 0.0)], [(5.0, len), (5.0, 0.0)]), rails(a2, b2)],
                    fixed: true,
                    ..Default::default()
                }];
                let runs = lettering_runs(&l, Point::new(0.0, len + 5.0), None);
                assert_eq!(runs.len(), 2);
                let needle = *runs[0].points.last().unwrap();
                let k = runs[1].travel.first().map_or(0, |r| r.end);
                let way: Vec<Point> = std::iter::once(needle)
                    .chain(runs[1].points[..=k].iter().copied())
                    .collect();
                let length: f64 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
                let straight = needle.distance(runs[1].points[k]);
                assert!(
                    length <= straight + 0.5,
                    "swap {swap}, len {len}: {length:.2} mm for {straight:.2} mm: {way:?}"
                );
            }
        }
    }

    #[test]
    fn running_object_has_one_run() {
        let (d, id) = line_design();
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        assert_eq!(s.runs.len(), 1);
        assert_eq!(s.runs[0].points.len(), 5);
    }

    fn square_fill(params: FillParams) -> DesignObject {
        let mut d = Design::new("t");
        let outer = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0)));
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Fill {
                outer,
                holes: vec![],
                params,
            },
        );
        d.object(id).unwrap().clone()
    }

    #[test]
    fn the_colors_of_a_gradient_share_the_rows_of_one_fill() {
        let rows = |runs: &[Run]| -> std::collections::BTreeSet<i64> {
            runs.iter()
                .flat_map(|r| r.points.windows(2))
                .filter(|w| (w[0].y - w[1].y).abs() < 1e-9 && (w[0].x - w[1].x).abs() > 1.0)
                .map(|w| (w[0].y * 100.0).round() as i64)
                .collect()
        };
        let base = FillParams {
            angle_deg: 0.0,
            underlay: Underlay::None,
            ..FillParams::default()
        };
        let tatami = stitch_object(&square_fill(base.clone()), Point::ZERO).unwrap();
        let all = rows(&tatami.runs);
        let mut seen = std::collections::BTreeSet::new();
        for color in 0..3 {
            let p = FillParams {
                pattern: FillPattern::Gradient {
                    line: Some((Point::new(0.0, 0.0), Point::new(0.0, 20.0))),
                    stops: vec![0.0, 0.5, 1.0],
                    color,
                },
                ..base.clone()
            };
            let own = rows(&stitch_object(&square_fill(p), Point::ZERO).unwrap().runs);
            assert!(own.len() > 5, "color {color}: {}", own.len());
            assert!(own.is_disjoint(&seen), "a row of two colors");
            seen.extend(own);
        }
        assert_eq!(seen, all, "the colors together sew each row of the fill");
    }

    #[test]
    fn a_line_with_a_ripple_sews_its_copies() {
        let mut d = Design::new("t");
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Running {
                path: Path::ellipse(Point::ZERO, 10.0, 10.0),
                params: RunningParams {
                    ripple: Some(emb_model::Ripple::default()),
                    ..RunningParams::default()
                },
            },
        );
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        assert_eq!(s.runs.len(), 1);
        let pts = &s.runs[0].points;
        // Ten rings in to the middle: about 10 × 2π × 5 mm of line.
        assert!(pts.len() > 100, "{}", pts.len());
        assert!(pts[pts.len() - 1].length() < 1e-6);
        assert!(pts.windows(2).all(|w| w[0].distance(w[1]) <= 2.5 + 1e-6));
    }

    #[test]
    fn objects_too_large_to_sew_are_refused() {
        let fill = |size: f64, pull: f64| {
            let mut d = Design::new("t");
            let params = FillParams {
                pull_compensation_mm: pull,
                ..FillParams::default()
            };
            let outer = Path::rect(emb_geom::BBox::from_center_size(Point::ZERO, size, size));
            let id = d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer,
                    holes: vec![],
                    params,
                },
            );
            stitch_object(d.object(id).unwrap(), Point::ZERO)
        };
        assert!(fill(20.0, 0.2).is_ok());
        assert_eq!(fill(1e9, 0.2), Err(StitchError::TooLarge), "a wrong coordinate");
        assert_eq!(fill(20.0, 1e9), Err(StitchError::TooLarge), "a wrong pull compensation");
        assert_eq!(fill(f64::NAN, 0.2), Err(StitchError::TooLarge));
    }

    #[test]
    fn lettering_is_measured_by_its_letters() {
        // The audit of P20: two letters 1 m high (2.2 m wide) were refused,
        // because the height counted as a margin round the letters.
        let lettering = |height: f64, width: f64, pull: f64| {
            let mut l = emb_model::Lettering::new("AB", emb_model::FontRef::new("Lato", "Bold"), height, Point::ZERO);
            let params = FillParams {
                pull_compensation_mm: pull,
                ..FillParams::default()
            };
            l.letters.push(emb_model::Letter {
                text: "AB".into(),
                parts: vec![ObjectKind::Fill {
                    outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(width, height))),
                    holes: vec![],
                    params,
                }],
                ..Default::default()
            });
            let mut d = Design::new("t");
            let id = d.add_object(ThreadId(0), ObjectKind::Lettering(Box::new(l)));
            too_large(d.object(id).unwrap())
        };
        assert!(!lettering(1000.0, 2200.0, 0.2));
        assert!(lettering(1000.0, 3100.0, 0.2), "larger than 3 m");
        assert!(lettering(20.0, 50.0, 1e9), "a wrong pull compensation of a letter");
    }

    #[test]
    fn lettering_from_shapes_is_measured_by_its_letters() {
        // The audit of 2026-12-07: the capital height of the kept shapes
        // counted as a margin round the letters, as the height did in P20.
        let lettering = |height: f64, width: f64| {
            let shapes = emb_model::ShapeLetters {
                height_mm: height,
                stroke_mm: 0.1 * height,
                japanese: false,
                letters: vec![],
                sew_order: Vec::new(),
            };
            let mut l = emb_model::Lettering::of_shapes(shapes, Point::ZERO);
            l.letters.push(emb_model::Letter {
                parts: vec![ObjectKind::Fill {
                    outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(width, height))),
                    holes: vec![],
                    params: FillParams::default(),
                }],
                ..Default::default()
            });
            let mut d = Design::new("t");
            let id = d.add_object(ThreadId(0), ObjectKind::Lettering(Box::new(l)));
            too_large(d.object(id).unwrap())
        };
        assert!(!lettering(1000.0, 2200.0));
        assert!(lettering(1000.0, 3100.0), "larger than 3 m");
    }

    #[test]
    fn cache_hits_until_the_object_changes() {
        let (mut d, id) = line_design();
        let mut c = StitchCache::default();
        let a = c.get(d.object(id).unwrap(), Point::ZERO);
        let b = c.get(d.object(id).unwrap(), Point::ZERO);
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(c.stats(), (1, 1));
        if let ObjectKind::Running { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.stitch_length_mm = 2.0;
        }
        let n = c.get(d.object(id).unwrap(), Point::ZERO);
        assert!(!Arc::ptr_eq(&a, &n));
        assert_eq!(n.as_ref().as_ref().unwrap().runs[0].points.len(), 6);
    }

    #[test]
    fn underlay_weights_of_a_fill() {
        let count = |underlay: Underlay| {
            let mut d = Design::new("t");
            let id = d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0))),
                    holes: Vec::new(),
                    params: FillParams {
                        underlay,
                        ..FillParams::default()
                    },
                },
            );
            let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
            s.runs.iter().map(|r| r.points.len()).sum::<usize>()
        };
        let (none, light, auto, heavy) = (
            count(Underlay::None),
            count(Underlay::Light),
            count(Underlay::Auto),
            count(Underlay::Heavy),
        );
        assert!(
            none < light && light < auto && auto < heavy,
            "{none} {light} {auto} {heavy}"
        );
    }

    #[test]
    fn a_line_with_a_border_sews_as_a_column() {
        let (mut d, id) = line_design();
        if let ObjectKind::Running { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.border = Some(LineBorder::new(3.0, emb_model::ColumnPattern::EStitch));
        }
        let o = d.object(id).unwrap();
        // The column starts at the end nearer to the needle.
        let entry = entry_for(o, Point::new(11.0, 0.0)).expect("a border depends on the needle");
        let s = stitch_object(o, entry).unwrap();
        assert_eq!(s.runs.len(), 1);
        let pts = &s.runs[0].points;
        assert!(s.runs[0].fixed);
        assert!((pts[0].x - 10.0).abs() < 1e-6 && pts[pts.len() - 1].x.abs() < 1e-6);
        // 3 mm wide around the line (and the default pull compensation).
        let (lo, hi) = pts
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.y), b.max(q.y)));
        assert!(lo < -1.4 && hi > 1.4 && lo > -1.8 && hi < 1.8, "{lo} {hi}");
    }

    /// The report of 2026-12-09: the satin of a border trace round a logo
    /// had rough edges. A closed line in small steps (the edge of a shape
    /// traced from a picture) with a border of 3 mm: each needle point is
    /// on an edge of the border, 1.5 mm from the line (before: up to 1.4 mm
    /// off it), and no stitch crosses the stitch before it.
    #[test]
    fn a_closed_line_with_a_border_follows_it() {
        let mut ring: Vec<Point> = Vec::new();
        for i in 0..720 {
            let t = f64::from(i) / 720.0 * std::f64::consts::TAU;
            let r = 21.0 + 3.0 * (5.0 * t).sin() + 1.5 * (11.0 * t).cos();
            let q = Point::new((r * t.cos() / 0.25).round() * 0.25, (r * t.sin() / 0.25).round() * 0.25);
            if ring.last() != Some(&q) {
                ring.push(q);
            }
        }
        let mut border = LineBorder::new(3.0, emb_model::ColumnPattern::Satin);
        border.column.pull_compensation_mm = 0.0;
        border.column.underlay = emb_model::Underlay::None;
        border.column.short_stitches = false;
        let mut d = Design::new("t");
        let t = d.add_thread("Black", emb_model::Rgb(0, 0, 0));
        let id = d.add_object(
            t,
            ObjectKind::Running {
                path: emb_geom::Path::polygon(&ring),
                params: RunningParams {
                    border: Some(border),
                    ..RunningParams::default()
                },
            },
        );
        let s = stitch_object(d.object(id).unwrap(), ring[0]).unwrap();
        let line: Vec<emb_geom::Polyline> = vec![Polyline {
            points: ring.clone(),
            closed: true,
        }];
        let from_line = |q: Point| -> f64 {
            line[0]
                .points
                .iter()
                .zip(line[0].points.iter().cycle().skip(1))
                .map(|(a, b)| {
                    let ab = *b - *a;
                    let t = ((q - *a).dot(ab) / ab.length_sq().max(1e-12)).clamp(0.0, 1.0);
                    q.distance(*a + ab * t)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let mut worst: f64 = 0.0;
        let mut crossings = 0;
        for r in &s.runs {
            for q in &r.points {
                worst = worst.max((from_line(*q) - 1.5).abs());
            }
            for w in r.points.windows(4) {
                if crate::satin::pairs_cross((w[0], w[1]), (w[2], w[3])) {
                    crossings += 1;
                }
            }
        }
        assert!(worst < 0.05, "a needle point {worst:.2} mm off the edge");
        assert_eq!(crossings, 0);
    }

    /// The corner turn of a border changes where its stitches turn before
    /// a corner (ADR 0192), and no stitch crosses at any value.
    #[test]
    fn the_corner_turn_of_a_border_changes_its_stitches() {
        let p = Point::new;
        let square = vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 30.0), p(0.0, 30.0)];
        let sew = |turn: f64| -> Vec<Point> {
            let mut border = LineBorder::new(4.0, emb_model::ColumnPattern::Satin);
            border.column.pull_compensation_mm = 0.0;
            border.column.underlay = emb_model::Underlay::None;
            border.column.short_stitches = false;
            border.corner_turn = turn;
            let mut d = Design::new("t");
            let t = d.add_thread("Black", emb_model::Rgb(0, 0, 0));
            let id = d.add_object(
                t,
                ObjectKind::Running {
                    path: emb_geom::Path::polygon(&square),
                    params: RunningParams {
                        border: Some(border),
                        ..RunningParams::default()
                    },
                },
            );
            let s = stitch_object(d.object(id).unwrap(), square[0]).unwrap();
            s.runs.iter().flat_map(|r| r.points.iter().copied()).collect()
        };
        let (soon, late) = (sew(3.0), sew(0.5));
        assert_ne!(soon, late);
        assert_eq!(sew(LineBorder::DEFAULT_TURN), sew(LineBorder::DEFAULT_TURN));
        for points in [soon, late] {
            let crossings = points
                .windows(4)
                .filter(|w| crate::satin::pairs_cross((w[0], w[1]), (w[2], w[3])))
                .count();
            assert_eq!(crossings, 0);
        }
    }

    #[test]
    fn cache_trim_keeps_recent() {
        let (mut d, id) = line_design();
        let mut c = StitchCache::default();
        for _ in 0..(EXTRA_ENTRIES + 10) {
            d.object_mut(id).unwrap();
            c.get(d.object(id).unwrap(), Point::ZERO);
        }
        c.trim(1);
        assert_eq!(c.len(), 1 + EXTRA_ENTRIES);
        // The newest entry is still there.
        let before = c.stats().0;
        c.get(d.object(id).unwrap(), Point::ZERO);
        assert_eq!(c.stats().0, before + 1);
    }

    #[test]
    fn a_knockout_keeps_the_tuning_with_its_part() {
        let p = |x: f64, y: f64| Point::new(x, y);
        let mut l = emb_model::Lettering::new("L", Default::default(), 10.0, Point::ZERO);
        l.letters = vec![emb_model::Letter {
            text: "L".into(),
            parts: vec![
                ObjectKind::Satin {
                    geometry: emb_model::SatinGeometry::from_centerline(
                        &Path::new().move_to(p(0.0, 0.0)).line_to(p(20.0, 0.0)),
                        4.0,
                    ),
                    params: Default::default(),
                },
                ObjectKind::Running {
                    path: Path::new().move_to(p(20.0, 0.0)).line_to(p(30.0, 0.0)),
                    params: RunningParams::default(),
                },
            ],
            fixed: true,
            tuning: vec![
                Default::default(),
                emb_model::PartTuning {
                    stroke: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }];
        l.knockout = Some(emb_model::Knockout {
            overlap_mm: 0.0,
            area: vec![emb_model::CutArea {
                outer: vec![p(8.0, -5.0), p(12.0, -5.0), p(12.0, 5.0), p(8.0, 5.0)],
                holes: vec![],
            }],
        });
        let runs = lettering_runs(&l, Point::ZERO, None);
        assert!(runs.last().unwrap().travel.is_empty(), "the stroke is not travel");
    }

    fn sewn_points(kind: &ObjectKind) -> Vec<Point> {
        let mut d = Design::new("t");
        let id = d.add_object(ThreadId(0), kind.clone());
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        s.runs.into_iter().flat_map(|r| r.points).collect()
    }

    /// The audit of P25: the needle points of a manual line are its own
    /// points, and a curve gap put more of them on its curves.
    #[test]
    fn a_manual_line_has_no_curve_gap() {
        let line = |curve_gap_mm, style| ObjectKind::Running {
            path: Path::ellipse(Point::ZERO, 5.0, 5.0),
            params: RunningParams {
                curve_gap_mm,
                style,
                ..RunningParams::default()
            },
        };
        let points = |gap, style| sewn_points(&line(gap, style));
        assert_eq!(points(0.02, RunStyle::Manual), points(0.0, RunStyle::Manual));
        assert!(points(0.02, RunStyle::Run).len() > points(0.0, RunStyle::Run).len());
    }

    /// The audit of P25: a mirror (and a turn) of a fill with own offsets of
    /// its rows gives the same needle points, mirrored.
    #[test]
    fn a_mirror_takes_the_row_offsets_with_it() {
        let offsets = emb_model::RowOffsets::List {
            offsets_percent: vec![0.0, 20.0, 40.0, 70.0],
        };
        for angle_deg in [0.0, 30.0, 90.0, 135.0] {
            let fill = ObjectKind::Fill {
                outer: Path::ellipse(Point::new(2.0, 3.0), 14.0, 9.0),
                holes: Vec::new(),
                params: FillParams {
                    angle_deg,
                    underlay: Underlay::None,
                    row_offsets: Some(offsets.clone()),
                    ..FillParams::default()
                },
            };
            for t in [
                emb_geom::Transform::scale(-1.0, 1.0),
                emb_geom::Transform::scale(1.0, -1.0),
                emb_geom::Transform::rotate_deg(180.0),
                emb_geom::Transform::rotate_deg(75.0),
            ] {
                let mut other = fill.clone();
                other.transform(&t);
                let made = sewn_points(&other);
                let wanted: Vec<Point> = sewn_points(&fill).into_iter().map(|p| t.apply(p)).collect();
                let far =
                    |a: &[Point], b: &[Point]| a.iter().filter(|p| b.iter().all(|q| q.distance(**p) > 0.02)).count();
                // A few points are travel along the edge.
                let wrong = far(&made, &wanted) + far(&wanted, &made);
                assert!(wrong < 12, "{angle_deg} {t:?}: {wrong} of {}", made.len());
            }
        }
    }

    /// The audit of P25: a column with repeats and the hand-stitch effect
    /// sews its stitches again on the same needle points.
    #[test]
    fn hand_stitch_keeps_the_repeats_on_their_points() {
        let geometry = emb_model::SatinGeometry::from_centerline(
            &Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0)),
            4.0,
        );
        let sew = |repeats, hand_mm| {
            sewn_points(&ObjectKind::Satin {
                geometry: geometry.clone(),
                params: emb_model::SatinParams {
                    repeats,
                    hand_mm,
                    underlay: Underlay::None,
                    ..emb_model::SatinParams::default()
                },
            })
        };
        let distinct = |pts: &[Point]| {
            let mut v: Vec<(u64, u64)> = pts.iter().map(|p| (p.x.to_bits(), p.y.to_bits())).collect();
            v.sort_unstable();
            v.dedup();
            v.len()
        };
        let (plain, one, three) = (sew(3, 0.0), sew(1, 0.4), sew(3, 0.4));
        assert_eq!(three.len(), plain.len());
        assert_eq!(distinct(&three), distinct(&one));
        assert!(three.iter().zip(&plain).filter(|(a, b)| a != b).count() > plain.len() / 2);
        assert_eq!((three[0], three.last()), (plain[0], plain.last()));
    }

    /// The audit of P25: with travel almost 1 mm from the edge, the travel
    /// of a fill does not lie on rows that are sewn.
    #[test]
    fn an_own_travel_margin_stays_off_the_sewn_rows() {
        let shown = |margin: f64| -> f64 {
            (0..24)
                .map(|i| {
                    let angle_deg = f64::from(i) * 7.5;
                    let star = |r: f64, n: usize, deep: f64| {
                        let pts: Vec<Point> = (0..n)
                            .map(|k| {
                                let (s, c) = emb_geom::math::sin_cos_deg(360.0 * k as f64 / n as f64);
                                Point::new(c, s) * if k % 2 == 0 { r } else { r * deep }
                            })
                            .collect();
                        Path::polygon(&pts)
                    };
                    let mut d = Design::new("t");
                    d.add_object(
                        ThreadId(0),
                        ObjectKind::Fill {
                            outer: star(28.0, 10 + 2 * (i as usize % 4), 0.65),
                            holes: vec![Path::ellipse(Point::ZERO, 5.0, 5.0)],
                            params: FillParams {
                                angle_deg,
                                travel_margin_mm: margin,
                                ..FillParams::default()
                            },
                        },
                    );
                    let plan = crate::build_plan(&d, &crate::PlanOptions::default(), &mut StitchCache::default());
                    crate::shown_travel::shown_travel(&plan).on_stitches_mm()
                })
                .sum()
        };
        let standard = shown(0.0);
        for margin in [0.5, 0.9, 0.99, 1.5] {
            let own = shown(margin);
            assert!(
                own < standard + 2.0,
                "{margin} mm: {own} mm shows, {standard} mm as standard"
            );
        }
    }

    /// The audit of P25: with underlay for each section, the rows of a
    /// section end near the next one, so no long travel goes along the edge
    /// on top of them.
    #[test]
    fn sections_with_underlay_end_near_the_next_one() {
        let c = Point::new(-75.0, -60.0);
        let half = Point::new(10.0, 10.0);
        let kind = ObjectKind::Fill {
            outer: Path::rounded_rect(emb_geom::BBox::new(c - half, c + half), 3.0),
            holes: vec![Path::ellipse(c, 4.0, 4.0)],
            params: FillParams {
                angle_deg: 20.0,
                underlay_by_section: true,
                ..FillParams::default()
            },
        };
        let mut d = Design::new("t");
        let id = d.add_object(ThreadId(0), kind);
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        for r in &s.runs {
            for t in &r.travel {
                // The travel that no stitch near it covers after it.
                let on_top: f64 = (t.start..t.end)
                    .map(|k| (r.points[k], r.points[k + 1]))
                    .filter(|(a, b)| {
                        let m = a.midpoint(*b);
                        !r.points[t.end..]
                            .windows(2)
                            .any(|w| m.distance_to_segment(w[0], w[1]) < 0.3)
                    })
                    .map(|(a, b)| a.distance(b))
                    .sum();
                assert!(on_top < 5.0, "{on_top} mm of travel on top");
            }
        }
    }
}
