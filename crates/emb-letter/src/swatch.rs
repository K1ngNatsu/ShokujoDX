//! Test swatches (P22 Milestone 3, ADR 0170): copies of some objects in a
//! grid, with one setting in steps from one value to another and the value
//! as lettering under each copy. The user sews them on the fabric of the
//! design and keeps the setting that looks best.
//!
//! Not a port. The idea is from zigzag (an open-source program under
//! Apache-2.0); the code is our own. The module is in `emb-letter` because
//! the labels are lettering (`layout::relayout`).

use emb_geom::path::PathCmd;
use emb_geom::{BBox, Path, Point, Polyline, Transform, text};
use emb_model::{Corner, Design, Lettering, ObjectId, ObjectKind, SatinGeometry, SatinParams, Underlay};

use crate::layout::relayout;
use crate::source::LetterSource;

/// The space between two copies, mm.
pub const GAP_MM: f64 = 8.0;
/// The space between a copy and its label, mm.
const LABEL_GAP_MM: f64 = 3.0;
/// The most copies.
pub const MAX_COPIES: usize = 24;
/// The copies of new swatches.
pub const DEFAULT_COPIES: usize = 5;

/// The setting that changes from copy to copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SwatchSetting {
    /// The spacing of the rows of a fill or of the stitches of a column.
    #[default]
    Spacing,
    /// The stitch length of a fill or of a line.
    StitchLength,
    /// The pull compensation of a fill or of a column.
    PullCompensation,
    /// The width of a satin column or of a line with a border.
    Width,
    /// The angle of the rows of a fill.
    Angle,
    /// The underlay: none, light, auto, heavy, double.
    Underlay,
    /// The lean of the top stitches of a column, degrees (ADR 0171).
    Lean,
    /// The overlap of the bands of a column of bands (ADR 0171).
    BandOverlap,
    /// The distance of a run from its line on curves (ADR 0257).
    CurveGap,
    /// The random part of the needle points of a fill, percent (ADR 0259).
    RowRandom,
    /// The pull compensation of a fill in percent of its rows (ADR 0259).
    PullPercent,
    /// The overlap of the parts of a satin fill (ADR 0261).
    PartOverlap,
    /// The spacing of a column for its thread, percent (ADR 0260).
    ThreadSpacing,
    /// How much shorter the short stitches of a column are, percent (ADR 0260).
    ShortStitches,
    /// The longest mitre of a line with a width, half widths (ADR 0261).
    LongestPoint,
    /// The overlap of the lap corners of a line with a width, percent (ADR 0261).
    LapOverlap,
}

/// The underlay of each copy for [`SwatchSetting::Underlay`].
pub const UNDERLAYS: [Underlay; 5] = [
    Underlay::None,
    Underlay::Light,
    Underlay::Auto,
    Underlay::Heavy,
    Underlay::Double,
];

impl SwatchSetting {
    pub const ALL: [SwatchSetting; 16] = [
        SwatchSetting::Spacing,
        SwatchSetting::StitchLength,
        SwatchSetting::PullCompensation,
        SwatchSetting::Width,
        SwatchSetting::Angle,
        SwatchSetting::Underlay,
        SwatchSetting::Lean,
        SwatchSetting::BandOverlap,
        SwatchSetting::CurveGap,
        SwatchSetting::RowRandom,
        SwatchSetting::PullPercent,
        SwatchSetting::PartOverlap,
        SwatchSetting::ThreadSpacing,
        SwatchSetting::ShortStitches,
        SwatchSetting::LongestPoint,
        SwatchSetting::LapOverlap,
    ];

    /// The name (English; the program shows it with `tr`).
    pub fn name(self) -> &'static str {
        match self {
            SwatchSetting::Spacing => "Spacing",
            SwatchSetting::StitchLength => "Stitch length",
            SwatchSetting::PullCompensation => "Pull compensation",
            SwatchSetting::Width => "Width",
            SwatchSetting::Angle => "Angle",
            SwatchSetting::Underlay => "Underlay",
            SwatchSetting::Lean => "Lean",
            SwatchSetting::BandOverlap => "Band overlap",
            SwatchSetting::CurveGap => "Distance from the curve",
            SwatchSetting::RowRandom => "Random rows",
            SwatchSetting::PullPercent => "Pull in percent",
            SwatchSetting::PartOverlap => "Overlap of the parts",
            SwatchSetting::ThreadSpacing => "Spacing for the thread",
            SwatchSetting::ShortStitches => "Short stitches",
            SwatchSetting::LongestPoint => "Longest point",
            SwatchSetting::LapOverlap => "Corner overlap",
        }
    }

    /// The values are lengths, in mm.
    pub fn is_length(self) -> bool {
        self.unit() == " mm"
    }

    /// The unit of the values, as it goes after a number.
    pub fn unit(self) -> &'static str {
        use SwatchSetting::*;
        match self {
            Angle | Lean => "°",
            Underlay => "",
            RowRandom | PullPercent | ThreadSpacing | ShortStitches | LapOverlap => " %",
            LongestPoint => "×",
            _ => " mm",
        }
    }

    /// The range of the values that make sense, for the fields of the window.
    pub fn range(self) -> (f64, f64) {
        match self {
            SwatchSetting::Spacing => (0.15, 5.0),
            SwatchSetting::StitchLength => (1.0, 12.0),
            SwatchSetting::PullCompensation => (0.0, 1.5),
            SwatchSetting::Width => (0.5, 12.0),
            SwatchSetting::Angle => (-180.0, 180.0),
            SwatchSetting::Underlay => (0.0, (UNDERLAYS.len() - 1) as f64),
            SwatchSetting::Lean => (-emb_model::object::MAX_LEAN_DEG, emb_model::object::MAX_LEAN_DEG),
            SwatchSetting::BandOverlap | SwatchSetting::CurveGap => (0.0, 1.0),
            SwatchSetting::RowRandom => (0.0, 100.0),
            SwatchSetting::PullPercent => (0.0, 10.0),
            SwatchSetting::PartOverlap => (0.0, 3.0),
            SwatchSetting::ThreadSpacing => (50.0, 200.0),
            SwatchSetting::ShortStitches => (5.0, 40.0),
            SwatchSetting::LongestPoint => (1.0, 5.0),
            SwatchSetting::LapOverlap => (0.0, 150.0),
        }
    }

    /// The value of the setting in `kind`, if it has the setting.
    pub fn value_in(self, kind: &ObjectKind) -> Option<f64> {
        use SwatchSetting::*;
        match (self, kind) {
            (Spacing, ObjectKind::Fill { params, .. }) => Some(params.spacing_mm),
            (StitchLength, ObjectKind::Fill { params, .. }) => Some(params.stitch_length_mm),
            (PullCompensation, ObjectKind::Fill { params, .. }) => Some(params.pull_compensation_mm),
            (Angle, ObjectKind::Fill { params, .. }) => Some(params.angle_deg),
            (Underlay, ObjectKind::Fill { params, .. }) => underlay_index(&params.underlay),
            (Spacing, ObjectKind::Satin { params, .. }) => Some(params.spacing_mm),
            (PullCompensation, ObjectKind::Satin { params, .. }) => Some(params.pull_compensation_mm),
            (Width, ObjectKind::Satin { geometry, .. }) => satin_width(geometry),
            (Underlay, ObjectKind::Satin { params, .. }) => underlay_index(&params.underlay),
            (Lean, ObjectKind::Satin { params, .. }) => Some(params.lean_deg),
            (BandOverlap, ObjectKind::Satin { params, .. }) => {
                params.band.filter(|b| b.count > 1).map(|b| b.overlap_mm)
            }
            (StitchLength, ObjectKind::Running { params, .. }) if params.has_stitch_length() => {
                Some(params.stitch_length_mm)
            }
            (Width, ObjectKind::Running { params, .. }) => params.border.as_ref().map(|b| b.width_mm),
            (Spacing, ObjectKind::Running { params, .. }) => params.border.as_ref().map(|b| b.column.spacing_mm),
            (PullCompensation, ObjectKind::Running { params, .. }) => {
                params.border.as_ref().map(|b| b.column.pull_compensation_mm)
            }
            (Underlay, ObjectKind::Running { params, .. }) => {
                params.border.as_ref().and_then(|b| underlay_index(&b.column.underlay))
            }
            (Lean, ObjectKind::Running { params, .. }) => params.border.as_ref().map(|b| b.column.lean_deg),
            (CurveGap, ObjectKind::Running { params, .. }) if params.has_curve_gap() => Some(params.curve_gap_mm),
            (RowRandom, ObjectKind::Fill { params, .. }) if params.pattern.has_row_offsets() => {
                Some(params.row_random_percent)
            }
            (PullPercent, ObjectKind::Fill { params, .. }) if params.pattern.has_rows() => Some(params.pull_percent),
            (PartOverlap, ObjectKind::Fill { params, .. })
                if matches!(params.pattern, emb_model::FillPattern::Columns { .. }) =>
            {
                Some(params.section_overlap_mm)
            }
            (ThreadSpacing | ShortStitches, _) => {
                let c = column(kind).filter(|c| c.pattern.has_satin_top())?;
                Some(match self {
                    ThreadSpacing => c.thread_percent,
                    _ if c.short_percent > 0.0 => c.short_percent,
                    _ => emb_stitch::satin::SHORT_INSET * 100.0,
                })
            }
            (LongestPoint | LapOverlap, ObjectKind::Running { params, .. }) => {
                let b = params.border.as_ref()?;
                match (self, b.corner) {
                    (LongestPoint, Corner::Mitre) => Some(b.limits.mitre),
                    (LapOverlap, Corner::Lap) => Some(b.limits.lap_percent),
                    _ => None,
                }
            }
            (Spacing, ObjectKind::Lettering(l)) => Some(l.satin.spacing_mm),
            (PullCompensation, ObjectKind::Lettering(l)) => Some(l.satin.pull_compensation_mm),
            (Underlay, ObjectKind::Lettering(l)) => underlay_index(&l.satin.underlay),
            (Lean, ObjectKind::Lettering(l)) => Some(l.satin.lean_deg),
            _ => None,
        }
    }

    /// Sets the setting of `kind` to `v`. `false` if `kind` does not have it.
    pub fn set(self, kind: &mut ObjectKind, v: f64) -> bool {
        use SwatchSetting::*;
        if self.is_of_p25() {
            return self.value_in(kind).is_some() && self.set_p25(kind, v);
        }
        let underlay = || UNDERLAYS[(v.round().max(0.0) as usize).min(UNDERLAYS.len() - 1)].clone();
        match (self, kind) {
            (Spacing, ObjectKind::Fill { params, .. }) => params.spacing_mm = v,
            (StitchLength, ObjectKind::Fill { params, .. }) => params.stitch_length_mm = v,
            (PullCompensation, ObjectKind::Fill { params, .. }) => params.pull_compensation_mm = v,
            (Angle, ObjectKind::Fill { params, .. }) => params.angle_deg = v,
            (Underlay, ObjectKind::Fill { params, .. }) => params.underlay = underlay(),
            (Spacing, ObjectKind::Satin { params, .. }) => params.spacing_mm = v,
            (PullCompensation, ObjectKind::Satin { params, .. }) => params.pull_compensation_mm = v,
            (Width, ObjectKind::Satin { geometry, .. }) => {
                let Some(w) = satin_width(geometry).filter(|w| *w > 1e-6) else {
                    return false;
                };
                *geometry = widened(geometry, v / w);
            }
            (Underlay, ObjectKind::Satin { params, .. }) => params.underlay = underlay(),
            (Lean, ObjectKind::Satin { params, .. }) => params.lean_deg = v,
            (BandOverlap, ObjectKind::Satin { params, .. }) => match &mut params.band {
                Some(b) if b.count > 1 => b.overlap_mm = v.max(0.0),
                _ => return false,
            },
            (StitchLength, ObjectKind::Running { params, .. }) if params.has_stitch_length() => {
                params.stitch_length_mm = v;
            }
            (Width | Spacing | PullCompensation | Underlay | Lean, ObjectKind::Running { params, .. }) => {
                let Some(b) = params.border.as_mut() else {
                    return false;
                };
                match self {
                    Width => b.width_mm = v,
                    Spacing => b.column.spacing_mm = v,
                    PullCompensation => b.column.pull_compensation_mm = v,
                    Lean => b.column.lean_deg = v,
                    _ => b.column.underlay = underlay(),
                }
            }
            (Spacing | PullCompensation | Underlay | Lean, ObjectKind::Lettering(l)) => {
                match self {
                    Spacing => {
                        l.satin.spacing_mm = v;
                        l.fill.spacing_mm = v;
                    }
                    PullCompensation => {
                        l.satin.pull_compensation_mm = v;
                        l.fill.pull_compensation_mm = v;
                    }
                    Lean => l.satin.lean_deg = v,
                    _ => {
                        l.satin.underlay = underlay();
                        l.fill.underlay = underlay();
                    }
                }
                l.apply_params();
            }
            _ => return false,
        }
        true
    }
}

impl SwatchSetting {
    /// The settings of phase P25 (stitch control).
    fn is_of_p25(self) -> bool {
        SwatchSetting::ALL[8..].contains(&self)
    }

    /// [`SwatchSetting::set`] for a setting that `kind` has.
    fn set_p25(self, kind: &mut ObjectKind, v: f64) -> bool {
        use SwatchSetting::*;
        match (self, kind) {
            (CurveGap, ObjectKind::Running { params, .. }) => params.curve_gap_mm = v,
            (RowRandom, ObjectKind::Fill { params, .. }) => params.row_random_percent = v,
            (PullPercent, ObjectKind::Fill { params, .. }) => params.pull_percent = v,
            (PartOverlap, ObjectKind::Fill { params, .. }) => params.section_overlap_mm = v,
            (LongestPoint | LapOverlap, ObjectKind::Running { params, .. }) => {
                let Some(b) = params.border.as_mut() else {
                    return false;
                };
                if self == LongestPoint {
                    b.limits.mitre = v;
                } else {
                    b.limits.lap_percent = v;
                }
            }
            (ThreadSpacing | ShortStitches, kind) => {
                let c = match kind {
                    ObjectKind::Satin { params, .. } => params,
                    ObjectKind::Running { params, .. } => match params.border.as_mut() {
                        Some(b) => &mut b.column,
                        None => return false,
                    },
                    ObjectKind::Lettering(l) => &mut l.satin,
                    _ => return false,
                };
                if self == ThreadSpacing {
                    c.thread_percent = v;
                } else {
                    c.short_percent = v;
                    c.short_stitches = true;
                }
                if let ObjectKind::Lettering(l) = kind {
                    l.apply_params();
                }
            }
            _ => return false,
        }
        true
    }
}

/// The settings of the satin column of `kind`, if it has one.
fn column(kind: &ObjectKind) -> Option<&SatinParams> {
    match kind {
        ObjectKind::Satin { params, .. } => Some(params),
        ObjectKind::Running { params, .. } => params.border.as_ref().map(|b| &b.column),
        ObjectKind::Lettering(l) => Some(&l.satin),
        _ => None,
    }
}

fn underlay_index(u: &Underlay) -> Option<f64> {
    UNDERLAYS.iter().position(|x| x == u).map(|i| i as f64)
}

/// The mean width of a satin column: the mean distance from the points of
/// one rail to the other rail.
fn satin_width(g: &SatinGeometry) -> Option<f64> {
    let a: Vec<Point> = g.rail_a.flatten(0.1).into_iter().flat_map(|p| p.points).collect();
    let b: Vec<Polyline> = g.rail_b.flatten(0.1);
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let d: f64 = a.iter().map(|p| p.distance(nearest(&b, *p))).sum();
    Some(d / a.len() as f64)
}

/// The nearest point of `lines` to `p`.
fn nearest(lines: &[Polyline], p: Point) -> Point {
    let mut best = (f64::INFINITY, p);
    for l in lines {
        for w in l.points.windows(2) {
            let q = p.nearest_on_segment(w[0], w[1]);
            let d = q.distance(p);
            if d < best.0 {
                best = (d, q);
            }
        }
        if l.points.len() == 1 {
            best = (best.0.min(l.points[0].distance(p)), l.points[0]);
        }
    }
    best.1
}

/// The column `g` with its width times `k`: each point of a rail moves
/// from the middle between it and the other rail.
fn widened(g: &SatinGeometry, k: f64) -> SatinGeometry {
    let (fa, fb) = (g.rail_a.flatten(0.1), g.rail_b.flatten(0.1));
    let from = |p: Point, other: &[Polyline]| {
        let m = p.midpoint(nearest(other, p));
        m + (p - m) * k
    };
    let rail = |path: &Path, other: &[Polyline]| Path {
        cmds: path
            .cmds
            .iter()
            .map(|c| match *c {
                PathCmd::MoveTo(p) => PathCmd::MoveTo(from(p, other)),
                PathCmd::LineTo(p) => PathCmd::LineTo(from(p, other)),
                PathCmd::CubicTo(a, b, p) => PathCmd::CubicTo(from(a, other), from(b, other), from(p, other)),
                PathCmd::Close => PathCmd::Close,
            })
            .collect(),
    };
    SatinGeometry {
        rail_a: rail(&g.rail_a, &fb),
        rail_b: rail(&g.rail_b, &fa),
        rungs: g
            .rungs
            .iter()
            .map(|&(a, b)| {
                let m = a.midpoint(b);
                (m + (a - m) * k, m + (b - m) * k)
            })
            .collect(),
    }
}

/// What the swatches change, and where they go.
#[derive(Debug, Clone, PartialEq)]
pub struct SwatchSpec {
    pub setting: SwatchSetting,
    /// The value of the first copy and of the last copy (for
    /// [`SwatchSetting::Underlay`], indices in [`UNDERLAYS`]).
    pub from: f64,
    pub to: f64,
    pub copies: usize,
    /// The width and the height of the field of the hoop, mm: the grid has
    /// as many columns as fit. `None`: one row.
    pub field: Option<(f64, f64)>,
}

impl SwatchSpec {
    /// The value of each copy, in equal steps, in the range of the setting
    /// (the audit of P22: a pull compensation that was not a number gave
    /// stitches that were not numbers, and a width of 1e9 mm a design out
    /// of the range of a project). A value that is not a number is the
    /// start of the range.
    pub fn values(&self) -> Vec<f64> {
        if self.setting == SwatchSetting::Underlay {
            return (0..UNDERLAYS.len()).map(|i| i as f64).collect();
        }
        let (lo, hi) = self.setting.range();
        let in_range = |v: f64| if v.is_nan() { lo } else { v.clamp(lo, hi) };
        let (from, to) = (in_range(self.from), in_range(self.to));
        let n = self.copies.clamp(1, MAX_COPIES);
        if n == 1 {
            return vec![from];
        }
        (0..n).map(|i| from + (to - from) * i as f64 / (n - 1) as f64).collect()
    }
}

/// The swatches: a new design, and its grid.
#[derive(Debug, Clone)]
pub struct Swatches {
    pub design: Design,
    pub values: Vec<f64>,
    pub columns: usize,
    pub rows: usize,
    /// The box of each copy (without its label) and of each label.
    pub copies: Vec<BBox>,
    pub labels: Vec<BBox>,
    /// The size of all of it, mm.
    pub size: (f64, f64),
    /// It fits the field of the hoop.
    pub fits: bool,
}

/// The text of a label: the value of the setting (lengths with
/// `length`, which gives the units of the program).
pub fn label_text(setting: SwatchSetting, v: f64, length: &dyn Fn(f64) -> String) -> String {
    match setting {
        SwatchSetting::Angle | SwatchSetting::Lean => format!("{v:.0}°"),
        SwatchSetting::Underlay => {
            let u = &UNDERLAYS[(v.round().max(0.0) as usize).min(UNDERLAYS.len() - 1)];
            text::tr(match u {
                Underlay::None => "None",
                Underlay::Light => "Light",
                Underlay::Heavy => "Heavy",
                Underlay::Double => "Double",
                _ => "Auto",
            })
            .to_string()
        }
        SwatchSetting::LongestPoint => format!("{v:.1}"),
        s if !s.is_length() => format!("{v:.0}%"),
        _ => length(v),
    }
}

/// The test swatches of the objects `ids` of `design`: a new design with a
/// copy of them for each value of `spec`, in a grid round the center of
/// the hoop, each with the label of its value under it (in the font
/// `label`; `None`: no labels). The objects that do not have the setting
/// are in each copy as they are.
pub fn swatches(
    design: &Design,
    ids: &[ObjectId],
    spec: &SwatchSpec,
    label: Option<&dyn LetterSource>,
    length: &dyn Fn(f64) -> String,
) -> Result<Swatches, String> {
    let objects: Vec<_> = ids.iter().filter_map(|id| design.object(*id)).cloned().collect();
    if objects.is_empty() {
        return Err(text::tr("Select the objects for the swatches.").into());
    }
    if !objects.iter().any(|o| spec.setting.value_in(&o.kind).is_some()) {
        return Err(text::fill(
            "No selected object has the setting {}.",
            &[&text::tr(spec.setting.name())],
        ));
    }
    let values = spec.values();
    // The box of all the copies: the width of a column makes a copy larger
    // than the objects.
    let copies = values.iter().flat_map(|&v| {
        objects.iter().filter_map(move |o| {
            let mut kind = o.kind.clone();
            spec.setting.set(&mut kind, v);
            kind.control_bbox()
        })
    });
    let group = copies
        .chain(objects.iter().filter_map(|o| o.control_bbox()))
        .reduce(BBox::union)
        .ok_or_else(|| text::tr("The objects have no size.").to_string())?;
    // The labels first: their sizes make the cells.
    let label_height = label.map_or(crate::sheet::LABEL_MM, crate::sheet::label_height);
    let labels: Vec<Option<Lettering>> = values
        .iter()
        .map(|&v| {
            let src = label?;
            let mut l = Lettering::new(
                &label_text(spec.setting, v, length),
                src.font_ref(),
                label_height,
                Point::ZERO,
            );
            relayout(&mut l, src);
            Some(l)
        })
        .collect();
    let label_box = |l: &Lettering| l.parts().filter_map(|p| p.control_bbox()).reduce(BBox::union);
    let label_size = labels
        .iter()
        .flatten()
        .filter_map(label_box)
        .fold((0.0_f64, 0.0_f64), |(w, h), b| (w.max(b.width()), h.max(b.height())));
    let cell_w = group.width().max(label_size.0) + GAP_MM;
    let cell_h = group.height()
        + if label.is_some() {
            LABEL_GAP_MM + label_size.1
        } else {
            0.0
        }
        + GAP_MM;
    let n = values.len();
    let columns = match spec.field {
        Some((w, _)) => (((w + GAP_MM) / cell_w).floor() as usize).clamp(1, n),
        None => n,
    };
    let rows = n.div_ceil(columns);
    let size = (columns as f64 * cell_w - GAP_MM, rows as f64 * cell_h - GAP_MM);
    let fits = spec.field.is_none_or(|(w, h)| size.0 <= w + 1e-9 && size.1 <= h + 1e-9);

    let mut out = Design::new(text::fill("{} swatches", &[&text::tr(spec.setting.name())]));
    out.threads = design.threads.clone();
    out.machine = design.machine.clone();
    out.hoop = design.hoop.clone();
    out.fabric = design.fabric.clone();
    out.fabric_mix = design.fabric_mix;
    out.no_topping = design.no_topping;
    out.background = design.background;
    out.background_picture = design.background_picture;
    out.fabric_pictures.clone_from(&design.fabric_pictures);
    out.trim_gap_mm = design.trim_gap_mm;
    out.travel_stitch_mm = design.travel_stitch_mm;
    out.frame_out = design.frame_out;
    let center = design.hoop.center;
    let origin = Point::new(center.x - size.0 / 2.0, center.y - size.1 / 2.0);
    let label_thread = objects[0].thread;
    let (mut copy_boxes, mut label_boxes) = (Vec::new(), Vec::new());
    for (i, (&v, l)) in values.iter().zip(labels).enumerate() {
        let (col, row) = (i % columns, i / columns);
        let cell = Point::new(origin.x + col as f64 * cell_w, origin.y + row as f64 * cell_h);
        // The copy, in the middle of the width of its cell.
        let width = cell_w - GAP_MM;
        let move_copy = Transform::translate(
            cell.x + (width - group.width()) / 2.0 - group.min.x,
            cell.y - group.min.y,
        );
        let mut copy_box: Option<BBox> = None;
        // A group of the copy (the bands of a column, the layers of a
        // tartan) is a new group of its own.
        let mut groups = std::collections::BTreeMap::new();
        let mut blends = std::collections::BTreeMap::new();
        let mut ids = std::collections::HashMap::new();
        for o in &objects {
            let mut kind = o.kind.clone();
            let mut stitch_functions = o.stitch_functions.clone();
            for f in &mut stitch_functions {
                f.place.at = move_copy.apply(f.place.at);
            }
            spec.setting.set(&mut kind, v);
            kind.transform(&move_copy);
            copy_box = match (copy_box, kind.control_bbox()) {
                (Some(a), Some(b)) => Some(a.union(b)),
                (a, b) => a.or(b),
            };
            let id = out.add_object(o.thread, kind);
            ids.insert(o.id, id);
            if let Some(new) = out.object_mut(id) {
                new.name = o.name.clone();
                new.functions = o.functions;
                new.stitch_functions = stitch_functions;
            }
            if let Some(b) = o.blend {
                let blend = *blends.entry(b).or_insert_with(|| out.new_blend_id());
                if let Some(new) = out.object_mut(id) {
                    new.blend = Some(blend);
                }
            }
            if let Some(g) = o.group {
                let group = *groups.entry(g).or_insert_with(|| out.new_group_id());
                if let Some(new) = out.object_mut(id) {
                    new.group = Some(group);
                }
            }
        }
        out.settle_copies(&ids);
        copy_boxes.extend(copy_box);
        if let Some(l) = l
            && let Some(b) = label_box(&l)
        {
            let top = cell.y + group.height() + LABEL_GAP_MM;
            let t = Transform::translate(cell.x + (width - b.width()) / 2.0 - b.min.x, top - b.min.y);
            let mut kind = ObjectKind::Lettering(Box::new(l));
            kind.transform(&t);
            if let ObjectKind::Lettering(l) = &kind
                && let Some(b) = label_box(l)
            {
                label_boxes.push(b);
            }
            out.add_object(label_thread, kind);
        }
    }
    // The copies do not overlap: their colors sew together.
    out.optimize_color_changes();
    Ok(Swatches {
        design: out,
        values,
        columns,
        rows,
        copies: copy_boxes,
        labels: label_boxes,
        size,
        fits,
    })
}

#[cfg(test)]
mod tests {
    use emb_model::{FillParams, Rgb, RunningParams};

    use super::*;

    fn mm(v: f64) -> String {
        format!("{v:.2} mm")
    }

    /// The values of the copies stay in the range of the setting; a value
    /// that is not a number is the start of the range.
    #[test]
    fn the_values_stay_in_the_range_of_the_setting() {
        let spec = |setting, from, to| SwatchSpec {
            setting,
            from,
            to,
            copies: 3,
            field: None,
        };
        assert_eq!(spec(SwatchSetting::Width, 1e9, -1e9).values(), [12.0, 6.25, 0.5]);
        assert_eq!(
            spec(SwatchSetting::PullCompensation, f64::NAN, 1.0).values(),
            [0.0, 0.5, 1.0]
        );
        assert_eq!(
            spec(SwatchSetting::Lean, f64::NEG_INFINITY, 0.0).values(),
            [-45.0, -22.5, 0.0]
        );
        assert_eq!(spec(SwatchSetting::Spacing, 0.4, 0.4).values(), [0.4, 0.4, 0.4]);
    }

    /// The settings of P25: an object that has one gives its value back
    /// after a change, the label font has the signs of the label, and the
    /// stitches change.
    #[test]
    fn the_settings_of_stitch_control() {
        use emb_model::{ColumnPattern, FillPattern, LineBorder};
        use emb_stitch::{PlanOptions, StitchCache, build_plan};
        let line = Path::new()
            .move_to(Point::new(0.0, 20.0))
            .line_to(Point::new(5.0, 0.0))
            .line_to(Point::new(10.0, 20.0));
        let running = |path: Path, border| ObjectKind::Running {
            path,
            params: RunningParams {
                border,
                ..RunningParams::default()
            },
        };
        let border = |corner| {
            Some(LineBorder {
                corner,
                ..LineBorder::new(4.0, ColumnPattern::Satin)
            })
        };
        let ring = |params| ObjectKind::Fill {
            outer: Path::ellipse(Point::ZERO, 12.0, 10.0),
            holes: vec![Path::ellipse(Point::ZERO, 4.0, 4.0)],
            params,
        };
        let satin_fill = FillParams::default().with_pattern(FillPattern::Columns {
            column: ColumnPattern::Satin,
        });
        let bend = SatinGeometry::from_centerline(&Path::ellipse(Point::ZERO, 4.0, 4.0), 5.0);
        let column = ObjectKind::Satin {
            geometry: bend,
            params: SatinParams::default(),
        };
        let cases = [
            (
                SwatchSetting::CurveGap,
                running(Path::ellipse(Point::ZERO, 3.0, 3.0), None),
                0.05,
            ),
            (SwatchSetting::RowRandom, ring(FillParams::default()), 60.0),
            (SwatchSetting::PullPercent, ring(FillParams::default()), 8.0),
            (SwatchSetting::PartOverlap, ring(satin_fill), 2.0),
            (SwatchSetting::ThreadSpacing, column.clone(), 150.0),
            (SwatchSetting::ShortStitches, column, 35.0),
            (
                SwatchSetting::LongestPoint,
                running(line.clone(), border(Corner::Mitre)),
                1.0,
            ),
            (SwatchSetting::LapOverlap, running(line, border(Corner::Lap)), 120.0),
        ];
        let font = label_font();
        for (setting, kind, v) in cases {
            assert!(setting.is_of_p25() && setting.value_in(&kind).is_some(), "{setting:?}");
            let mut d = Design::new("t");
            let t = d.add_thread("Red", Rgb(200, 30, 30));
            let id = d.add_object(t, kind);
            let plan = |d: &Design| build_plan(d, &PlanOptions::default(), &mut StitchCache::default()).stitches;
            let before = plan(&d);
            assert!(setting.set(&mut d.object_mut(id).unwrap().kind, v));
            assert_eq!(setting.value_in(&d.object(id).unwrap().kind), Some(v));
            assert_ne!(plan(&d), before, "{setting:?}");
            for c in label_text(setting, v, &mm).chars().filter(|c| !c.is_whitespace()) {
                assert!(font.letters.contains_key(&c), "{setting:?}: {c:?}");
            }
        }
        // An object with no such setting stays as it is.
        let mut plain = ring(FillParams::default());
        assert!(!SwatchSetting::PartOverlap.set(&mut plain, 1.0));
        assert!(!SwatchSetting::LapOverlap.set(&mut plain, 1.0));
    }

    /// The audit of P25: a setting that the swatches offer for an object
    /// changes its stitches.
    #[test]
    fn each_setting_that_is_offered_changes_the_stitches() {
        use emb_model::{ColumnPattern, LineBorder, RunPass, RunStyle, Sculpt};
        let path = Path::ellipse(Point::ZERO, 4.0, 4.0);
        let run = |params| ObjectKind::Running {
            path: path.clone(),
            params,
        };
        let base = RunningParams::default();
        let mut kinds = vec![
            run(RunningParams {
                cording: true,
                ..base.clone()
            }),
            run(RunningParams {
                motif: Some(emb_model::MotifRun::new(emb_model::Motif::default())),
                ..base.clone()
            }),
            run(RunningParams {
                style: RunStyle::Sculpture,
                sculpt: Some(Sculpt::default()),
                ..base.clone()
            }),
            run(RunningParams {
                pass: RunPass::Redwork,
                style: RunStyle::Manual,
                ..base.clone()
            }),
        ];
        for style in [
            RunStyle::Run,
            RunStyle::Backstitch,
            RunStyle::Sculpture,
            RunStyle::Manual,
        ] {
            kinds.push(run(RunningParams { style, ..base.clone() }));
        }
        for pattern in ColumnPattern::ALL {
            let column = SatinParams {
                underlay: Underlay::None,
                ..SatinParams::with_pattern(pattern)
            };
            kinds.push(ObjectKind::Satin {
                geometry: SatinGeometry::from_centerline(&path, 5.0),
                params: column.clone(),
            });
            kinds.push(run(RunningParams {
                border: Some(LineBorder {
                    column,
                    ..LineBorder::new(5.0, pattern)
                }),
                ..base.clone()
            }));
        }
        let sew = |kind: &ObjectKind| {
            let mut d = Design::new("t");
            let t = d.add_thread("Red", Rgb(200, 30, 30));
            d.add_object(t, kind.clone());
            let options = emb_stitch::PlanOptions::default();
            emb_stitch::build_plan(&d, &options, &mut emb_stitch::StitchCache::default()).stitches
        };
        let settings = [
            (SwatchSetting::CurveGap, [0.0, 0.02]),
            (SwatchSetting::StitchLength, [1.5, 4.0]),
            (SwatchSetting::ThreadSpacing, [80.0, 150.0]),
            (SwatchSetting::ShortStitches, [10.0, 35.0]),
        ];
        let mut offered = 0;
        for kind in &kinds {
            for (setting, values) in settings {
                let copies = values.map(|v| {
                    let mut k = kind.clone();
                    setting.set(&mut k, v).then(|| sew(&k))
                });
                assert_eq!(copies[0].is_some(), setting.value_in(kind).is_some());
                if copies[0].is_some() {
                    offered += 1;
                    assert_ne!(copies[0], copies[1], "{setting:?}: {kind:?}");
                }
            }
        }
        assert!(offered > 12, "{offered}");
    }

    fn label_font() -> crate::embfont::EmbFont {
        crate::bundled::embroidery(crate::sheet::LABEL_FONT).expect("a bundled font for small text")
    }

    fn satin() -> (Design, ObjectId) {
        let mut d = Design::new("satin");
        let t = d.add_thread("Red", Rgb(200, 30, 30));
        let center = Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(30.0, 0.0));
        let id = d.add_object(
            t,
            ObjectKind::Satin {
                geometry: SatinGeometry::from_centerline(&center, 4.0),
                params: SatinParams::default(),
            },
        );
        (d, id)
    }

    /// The exit test of Milestone 3: five copies of a satin with spacing
    /// from 0.30 mm to 0.50 mm have these spacings and these labels, and
    /// no label touches a copy.
    #[test]
    fn five_copies_of_a_satin_with_their_spacings_and_labels() {
        let (d, id) = satin();
        let spec = SwatchSpec {
            setting: SwatchSetting::Spacing,
            from: 0.30,
            to: 0.50,
            copies: 5,
            field: Some((200.0, 260.0)),
        };
        let font = label_font();
        let s = swatches(&d, &[id], &spec, Some(&font), &mm).unwrap();
        let spacings: Vec<f64> = s
            .design
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Satin { params, .. } => Some(params.spacing_mm),
                _ => None,
            })
            .collect();
        for (a, b) in spacings.iter().zip([0.30, 0.35, 0.40, 0.45, 0.50]) {
            assert!((a - b).abs() < 1e-9, "{spacings:?}");
        }
        let labels: Vec<String> = s
            .design
            .objects()
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Lettering(l) => Some(l.text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["0.30 mm", "0.35 mm", "0.40 mm", "0.45 mm", "0.50 mm"]);
        assert_eq!(s.copies.len(), 5);
        assert_eq!(s.labels.len(), 5);
        for l in &s.labels {
            for c in &s.copies {
                assert!(!l.intersects(c), "a label touches a copy: {l:?} {c:?}");
            }
        }
        assert!(s.fits);
        assert!(s.columns * s.rows >= 5);
    }

    /// A column of two bands (ADR 0171) with the overlap from 0 to 0.6 mm:
    /// each copy is a group of its own, with the overlap in both bands.
    #[test]
    fn a_column_of_bands_gets_the_overlap_in_each_copy() {
        let (mut d, first) = satin();
        let blue = d.add_thread("Blue", Rgb(30, 30, 200));
        let mut kind = d.object(first).unwrap().kind.clone();
        let band = |index| emb_model::ColumnBand {
            index,
            count: 2,
            overlap_mm: 0.0,
        };
        if let ObjectKind::Satin { params, .. } = &mut kind {
            params.band = Some(band(1));
        }
        let second = d.add_object(blue, kind);
        for (id, index) in [(first, 0), (second, 1)] {
            let o = d.object_mut(id).unwrap();
            o.group = Some(7);
            if let ObjectKind::Satin { params, .. } = &mut o.kind {
                params.band = Some(band(index));
            }
        }
        let spec = SwatchSpec {
            setting: SwatchSetting::BandOverlap,
            from: 0.0,
            to: 0.6,
            copies: 3,
            field: Some((200.0, 260.0)),
        };
        let s = swatches(&d, &[first, second], &spec, None, &mm).unwrap();
        let mut by_group: std::collections::BTreeMap<u32, Vec<f64>> = Default::default();
        for o in s.design.objects() {
            if let ObjectKind::Satin { params, .. } = &o.kind {
                let g = o.group.expect("a copy of a group is in a group");
                by_group.entry(g).or_default().push(params.band.unwrap().overlap_mm);
            }
        }
        let overlaps: Vec<Vec<f64>> = by_group.into_values().collect();
        assert_eq!(overlaps.len(), 3, "{overlaps:?}");
        for (got, want) in overlaps.iter().zip([0.0, 0.3, 0.6]) {
            assert_eq!(got.len(), 2);
            assert!(got.iter().all(|v| (v - want).abs() < 1e-9), "{overlaps:?}");
        }
    }

    #[test]
    fn each_setting_changes_the_kinds_that_have_it() {
        let (mut d, satin) = satin();
        let t = d.threads[0].id;
        let fill = d.add_object(
            t,
            ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::new(0.0, 10.0), Point::new(20.0, 30.0))),
                holes: Vec::new(),
                params: FillParams::default(),
            },
        );
        let line = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new()
                    .move_to(Point::new(0.0, 40.0))
                    .line_to(Point::new(20.0, 40.0)),
                params: emb_model::RunningParams::default(),
            },
        );
        let has = |id: ObjectId, s: SwatchSetting| s.value_in(&d.object(id).unwrap().kind).is_some();
        use SwatchSetting::*;
        assert!(has(fill, Spacing) && has(fill, StitchLength) && has(fill, PullCompensation));
        assert!(has(fill, Angle) && has(fill, Underlay) && !has(fill, Width));
        assert!(has(satin, Spacing) && has(satin, PullCompensation) && has(satin, Width));
        assert!(has(satin, Underlay) && !has(satin, Angle) && !has(satin, StitchLength));
        // Lean is a setting of each column; the overlap only of a column of bands.
        assert!(has(satin, Lean) && !has(satin, BandOverlap) && !has(fill, Lean));
        assert!(has(line, StitchLength) && !has(line, Spacing) && !has(line, Width));
        for s in SwatchSetting::ALL {
            for id in [satin, fill, line] {
                let Some(v) = s.value_in(&d.object(id).unwrap().kind) else {
                    continue;
                };
                // A new value: the kind has it after `set`.
                let new = if s == Underlay { (v + 1.0) % 5.0 } else { v * 1.5 + 1.0 };
                let mut k = d.object(id).unwrap().kind.clone();
                assert!(s.set(&mut k, new), "{s:?} {id:?}");
                let got = s.value_in(&k).unwrap();
                let tol = if s == Width { 0.05 * new } else { 1e-9 };
                assert!((got - new).abs() <= tol, "{s:?}: {got} for {new}");
            }
        }
    }

    #[test]
    fn a_grid_larger_than_the_hoop_does_not_fit() {
        let (d, id) = satin();
        let spec = SwatchSpec {
            setting: SwatchSetting::Width,
            from: 2.0,
            to: 8.0,
            copies: 24,
            field: Some((100.0, 100.0)),
        };
        let s = swatches(&d, &[id], &spec, None, &mm).unwrap();
        assert_eq!(s.columns, 2, "two 30 mm copies with the gap in 100 mm");
        assert!(!s.fits, "{:?}", s.size);
        // Underlay: one copy for each kind of underlay.
        let spec = SwatchSpec {
            setting: SwatchSetting::Underlay,
            ..spec
        };
        let s = swatches(&d, &[id], &spec, None, &mm).unwrap();
        assert_eq!(s.values.len(), UNDERLAYS.len());
    }

    #[test]
    fn wide_copies_do_not_touch_the_labels() {
        let (d, id) = satin(); // 30 x 4 mm
        let spec = SwatchSpec {
            setting: SwatchSetting::Width,
            from: 4.0,
            to: 12.0,
            copies: 2,
            field: None,
        };
        let font = label_font();
        let s = swatches(&d, &[id], &spec, Some(&font), &mm).unwrap();
        for l in &s.labels {
            for c in &s.copies {
                assert!(!l.intersects(c), "{l:?} {c:?}"); // now the 12 mm copy touches its label
            }
        }
    }

    /// In each swatch, the copy of an object with another one in it has the
    /// copy of that one in it.
    #[test]
    fn objects_in_objects_stay_in_their_swatch() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(200, 30, 30));
        let square = |r: f64| ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::new(-r, -r), Point::new(r, r))),
            holes: Vec::new(),
            params: FillParams::default(),
        };
        let ids = [d.add_object(t, square(10.0)), d.add_object(t, square(3.0))];
        d.insert_into(ids[0], emb_model::StitchPlace::at(Point::ZERO), &[ids[1]]);
        let spec = SwatchSpec {
            setting: SwatchSetting::PullCompensation,
            from: 0.0,
            to: 0.4,
            copies: 3,
            field: None,
        };
        let made = swatches(&d, &ids, &spec, None, &mm).unwrap().design;
        let inside = made.inserted();
        assert_eq!(inside.len(), 3);
        for (guest, i) in &inside {
            let of = |id| made.object(id).unwrap().control_bbox().unwrap();
            let (g, h) = (of(*guest), of(i.host));
            assert!(g.center().distance(h.center()) < 0.01 && g.width() < h.width());
        }
    }
}
