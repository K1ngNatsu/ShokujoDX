//! Design objects: geometry plus stitch parameters.

use std::sync::atomic::{AtomicU64, Ordering};

use emb_geom::{BBox, Path, Point};
use serde::{Deserialize, Serialize};

use crate::ThreadId;
use crate::applique::{AppliqueParams, AppliquePiece};
use crate::blend::RowShare;
use crate::cord::{Cord, HandLook};
use crate::layout::PatternLayout;
use crate::motif::{Motif, MotifRun};
use crate::motif_fill::{MotifMore, MotifSizes};
use crate::split::{SplitPattern, StampPlacement};

/// Stable identifier of an object in a design. It does not change when the
/// object changes or moves in the sew order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u64);

static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// Returns a revision number that is unique in this process.
///
/// Revisions are unique across all designs and all undo branches, so the
/// stitch cache key `(ObjectId, revision)` never refers to two different contents.
/// Revisions are not saved in project files; loading gives fresh revisions.
pub fn fresh_revision() -> u64 {
    NEXT_REVISION.fetch_add(1, Ordering::Relaxed)
}

/// The revisions of this process start at `first`: a second process that
/// makes the stitches of the designs of another one (a worker of a page)
/// must not give a number that the other one gives too.
pub fn start_revisions_at(first: u64) {
    NEXT_REVISION.store(first, Ordering::Relaxed);
}

/// One object of a design. The position in [`crate::Design::objects`] is the sew order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesignObject {
    pub id: ObjectId,
    /// Changes each time the object changes. Use `(id, revision)` as the stitch cache key.
    #[serde(skip, default = "fresh_revision")]
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub thread: ThreadId,
    /// Where the object starts to sew. If `None`, the engine selects the point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Point>,
    /// Where the object stops sewing. If `None`, the engine selects the point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Point>,
    /// Objects with the same group number are selected and moved together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// The layers of one color blend have the same number, and no other
    /// object has it (`Design::blend_layers`, ADR 0329).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend: Option<u32>,
    /// A locked object cannot be selected on the canvas.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Machine functions: lock stitches, trim and stop.
    #[serde(default, skip_serializing_if = "Functions::is_default")]
    pub functions: Functions,
    /// Machine functions at single stitches of the object (see `function`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stitch_functions: Vec<crate::StitchFunction>,
    pub kind: ObjectKind,
}

/// What the machine does after an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrimMode {
    /// Trim when the next object of the same color is farther than the
    /// trim distance of the machine; else a travel stitch.
    #[default]
    Auto,
    /// Always trim after the object.
    Always,
    /// Never trim after the object (but at a color change); a long gap is a jump.
    Never,
    /// As `Auto`, but a long gap to the next object of the same color gets
    /// travel stitches if objects that sew later cover all of the way
    /// (hidden travel, ADR 0082); else a trim.
    Hidden,
    /// Never trim: travel stitches straight to the next object of the same
    /// color, at any distance (P25 Milestone 6, ADR 0262).
    Run,
    /// Never trim and no travel stitches: the needle jumps to the next
    /// object of the same color, at any distance.
    Jump,
}

/// When an object sews its lock stitches, if it has them.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TieWhen {
    /// After and before a trim (and a color change).
    #[default]
    Trim,
    /// Also where the way from or to the next object of the same color is
    /// longer than this, with no trim.
    Far { over_mm: f64 },
    /// Also at each way from or to another object of the same color.
    Always,
}

/// How the lock stitches of an object sew (P25 Milestone 6, ADR 0262).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ties {
    pub when: TieWhen,
    /// How many lock stitches, an even number (each goes forward and back);
    /// 0: the standard, 4.
    pub stitches: u8,
    /// The length of the lock stitches; 0: the standard.
    pub length_mm: f64,
}

impl Ties {
    pub const STANDARD_STITCHES: u8 = 4;
    pub const MAX_STITCHES: u8 = 12;
    pub const MAX_LENGTH_MM: f64 = 3.0;

    pub fn is_standard(&self) -> bool {
        *self == Ties::default()
    }

    /// `true` if a way of `mm` with no trim gets lock stitches.
    pub fn at_way(&self, mm: f64) -> bool {
        match self.when {
            TieWhen::Trim => false,
            TieWhen::Far { over_mm } => mm > over_mm,
            TieWhen::Always => true,
        }
    }
}

/// The machine functions of an object.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Functions {
    /// Lock stitches where the object starts after a trim.
    pub tie_in: bool,
    /// Lock stitches where the object ends before a trim.
    pub tie_off: bool,
    pub trim: TrimMode,
    /// The machine stops after the object (for example to put on appliqué
    /// fabric). A color change after the object stops the machine anyway.
    pub stop: bool,
    /// The machine sews the object slowly (for example small lettering or
    /// metallic thread). Only industrial formats with speed functions
    /// keep it (U01); the other formats sew at the normal speed.
    pub slow: bool,
    /// When and how the lock stitches sew.
    #[serde(skip_serializing_if = "Ties::is_standard")]
    pub ties: Ties,
}

impl Default for Functions {
    fn default() -> Self {
        Functions {
            tie_in: true,
            tie_off: true,
            trim: TrimMode::Auto,
            stop: false,
            slow: false,
            ties: Ties::default(),
        }
    }
}

impl Functions {
    pub fn is_default(&self) -> bool {
        *self == Functions::default()
    }
}

impl DesignObject {
    /// Compares all saved fields. The revision is not compared.
    pub fn same_content(&self, o: &DesignObject) -> bool {
        self.id == o.id
            && self.name == o.name
            && self.thread == o.thread
            && self.start == o.start
            && self.end == o.end
            && self.group == o.group
            && self.blend == o.blend
            && self.locked == o.locked
            && self.functions == o.functions
            && self.stitch_functions == o.stitch_functions
            && self.kind == o.kind
    }

    /// The object has pieces of fabric ([`ObjectKind::applique_pieces`]).
    pub fn has_fabric(&self) -> bool {
        match &self.kind {
            ObjectKind::Applique { .. } => true,
            ObjectKind::Lettering(l) => l.has_applique(),
            _ => false,
        }
    }

    /// Bounding box of the geometry, control points included.
    pub fn control_bbox(&self) -> Option<BBox> {
        self.kind.control_bbox()
    }

    pub fn type_name(&self) -> &'static str {
        self.kind.type_name()
    }
}

/// The stitch type of an object, with the geometry and parameters for that type.
///
/// Geometry and parameters are in one enum, so an object cannot have a
/// geometry that does not match its stitch type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObjectKind {
    Running {
        path: Path,
        #[serde(default)]
        params: RunningParams,
    },
    Satin {
        geometry: SatinGeometry,
        #[serde(default)]
        params: SatinParams,
    },
    Fill {
        outer: Path,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holes: Vec<Path>,
        #[serde(default)]
        params: FillParams,
    },
    /// Stitches from a machine file, sewn as they are. Each subpath of `path`
    /// (straight lines only) is one sequence of needle points; a jump goes
    /// to the start of the next subpath. `trims` are the subpaths that start
    /// after a trim. Reshape moves, adds and deletes single needle points.
    Stitches {
        path: Path,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        trims: Vec<usize>,
    },
    /// Appliqué fabric: placement line, stop, tack-down, stop, cover (see
    /// `applique`). Several pieces sew each step together.
    Applique {
        pieces: Vec<AppliquePiece>,
        #[serde(default)]
        params: AppliqueParams,
    },
    /// Text in a font: letters made of satin and fill parts (ADR 0015).
    Lettering(Box<crate::Lettering>),
    /// Artwork with no stitches (ADR 0024): the subpaths of `path` with a
    /// fill (even-odd) and a stroke. Convert makes embroidery from it.
    Vector {
        path: Path,
        #[serde(default)]
        style: crate::vector::VectorStyle,
    },
    /// Crosses on a grid of cells (ADR 0038). It has no paths.
    CrossStitch(Box<crate::cross::CrossStitch>),
    /// Rhinestones (ADR 0039): no stitches.
    Bling(Box<crate::bling::Bling>),
    /// A parametric sketch (P14, ADR 0069): curves with constraints and
    /// dimensions, no stitches.
    Sketch(Box<crate::sketch::SketchObject>),
}

impl ObjectKind {
    /// The appliqué pieces of the object, with their settings: of an
    /// appliqué object, and of the letters of an appliqué font (P32, ADR
    /// 0340) with its knockout.
    pub fn applique_pieces(&self) -> Option<(std::borrow::Cow<'_, [crate::AppliquePiece]>, &crate::AppliqueParams)> {
        Some(match self {
            ObjectKind::Applique { pieces, params } => (pieces.into(), params),
            ObjectKind::Lettering(l) => {
                let params = l.applique_params()?;
                let pieces = l.parts().flat_map(|p| match p {
                    ObjectKind::Applique { pieces, .. } => pieces.as_slice(),
                    _ => &[],
                });
                let mut pieces: Vec<crate::AppliquePiece> = pieces.cloned().collect();
                if let Some(k) = &l.knockout {
                    pieces = params.cut_pieces(&pieces, &k.regions());
                }
                (pieces.into(), params)
            }
            _ => return None,
        })
    }

    /// Bounding box of the geometry, control points included.
    pub fn control_bbox(&self) -> Option<BBox> {
        match self {
            ObjectKind::CrossStitch(x) => return x.bbox(),
            ObjectKind::Bling(b) => return b.bbox(),
            _ => {}
        }
        self.paths().filter_map(Path::control_bbox).reduce(BBox::union)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            // (Each name is in `TYPE_NAMES`.)
            ObjectKind::Running { .. } => "Running",
            ObjectKind::Satin { .. } => "Satin",
            ObjectKind::Fill { .. } => "Fill",
            ObjectKind::Stitches { .. } => "Stitches",
            ObjectKind::Applique { .. } => "Appliqué",
            ObjectKind::Lettering(_) => "Lettering",
            ObjectKind::Vector { .. } => "Vector",
            ObjectKind::CrossStitch(_) => "Cross stitch",
            ObjectKind::Bling(_) => "Rhinestones",
            ObjectKind::Sketch(_) => "Sketch",
        }
    }

    /// The names of [`ObjectKind::type_name`]: English, because the program
    /// compares them; it translates them where it shows them.
    pub const TYPE_NAMES: [&'static str; 10] = [
        "Running",
        "Satin",
        "Fill",
        "Stitches",
        "Appliqué",
        "Lettering",
        "Vector",
        "Cross stitch",
        "Rhinestones",
        "Sketch",
    ];

    /// Returns `false` for objects that sew nothing (vectors, rhinestones).
    pub fn sews(&self) -> bool {
        !matches!(
            self,
            ObjectKind::Vector { .. } | ObjectKind::Bling(_) | ObjectKind::Sketch(_)
        )
    }

    /// The object asks for the frame to go out to the operator before its
    /// stops (ADR 0304).
    pub fn frame_goes_out(&self) -> bool {
        match self {
            ObjectKind::Applique { params, .. } => params.frame_out,
            ObjectKind::Lettering(l) => l.applique_params().is_some_and(|p| p.frame_out),
            _ => false,
        }
    }

    /// All vector paths of the geometry.
    pub fn paths(&self) -> Box<dyn Iterator<Item = &Path> + '_> {
        match self {
            ObjectKind::Running { path, .. } => Box::new(std::iter::once(path)),
            ObjectKind::Satin { geometry, .. } => Box::new([&geometry.rail_a, &geometry.rail_b].into_iter()),
            ObjectKind::Fill { outer, holes, .. } => Box::new(std::iter::once(outer).chain(holes.iter())),
            ObjectKind::Stitches { path, .. } => Box::new(std::iter::once(path)),
            ObjectKind::Applique { pieces, .. } => Box::new(
                pieces
                    .iter()
                    .flat_map(|p| std::iter::once(&p.outer).chain(p.holes.iter())),
            ),
            ObjectKind::Lettering(l) => Box::new(l.parts().flat_map(|p| p.paths())),
            ObjectKind::Vector { path, .. } => Box::new(std::iter::once(path)),
            ObjectKind::CrossStitch(_) => Box::new(std::iter::empty()),
            ObjectKind::Bling(b) => Box::new(b.paths().into_iter()),
            ObjectKind::Sketch(s) => Box::new(s.paths()),
        }
    }

    /// All vector paths of the geometry, in the same order as [`ObjectKind::paths`].
    pub fn paths_mut(&mut self) -> Vec<&mut Path> {
        match self {
            ObjectKind::Running { path, .. } => vec![path],
            ObjectKind::Satin { geometry, .. } => vec![&mut geometry.rail_a, &mut geometry.rail_b],
            ObjectKind::Fill { outer, holes, .. } => std::iter::once(outer).chain(holes.iter_mut()).collect(),
            ObjectKind::Stitches { path, .. } => vec![path],
            ObjectKind::Applique { pieces, .. } => pieces
                .iter_mut()
                .flat_map(|p| std::iter::once(&mut p.outer).chain(p.holes.iter_mut()))
                .collect(),
            ObjectKind::Lettering(l) => l.parts_mut().flat_map(|p| p.paths_mut()).collect(),
            ObjectKind::Vector { path, .. } => vec![path],
            ObjectKind::CrossStitch(_) => Vec::new(),
            ObjectKind::Bling(b) => b.paths_mut(),
            // The paths of a sketch come from its points (`sketch`).
            ObjectKind::Sketch(_) => Vec::new(),
        }
    }
}

/// Satin column geometry: two rails and optional rungs.
///
/// The stitches go from `rail_a` to `rail_b`. Each rung is a pair of points,
/// one near each rail, that sets the stitch direction at that place.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SatinGeometry {
    pub rail_a: Path,
    pub rail_b: Path,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rungs: Vec<(Point, Point)>,
}

impl SatinGeometry {
    /// The rails of the band `band` of the column (P22 Milestone 4): the
    /// points of each pair across the column at the fractions of the band.
    /// The pairs are those of the rungs, and between two rungs points at
    /// the same part of the length of each rail, about 0.5 mm apart. `None`
    /// if a rail has no length.
    pub fn band(&self, band: &ColumnBand) -> Option<SatinGeometry> {
        let pairs = self.pairs(0.5)?;
        let mut a = Vec::with_capacity(pairs.len());
        let mut b = Vec::with_capacity(pairs.len());
        for &(p, q) in &pairs {
            let (lo, hi) = band.fractions(p.distance(q));
            a.push(p.lerp(q, lo));
            b.push(p.lerp(q, hi));
        }
        // A rung every few pairs keeps the stitch direction.
        let rungs = (0..pairs.len()).step_by(4).skip(1).map(|i| (a[i], b[i])).collect();
        Some(SatinGeometry {
            rail_a: polyline_path(&a),
            rail_b: polyline_path(&b),
            rungs,
        })
    }

    /// The middle line of the column (empty if a rail has no length).
    pub fn middle(&self) -> Vec<Point> {
        let pairs = self.pairs(0.5).unwrap_or_default();
        pairs.into_iter().map(|(p, q)| p.midpoint(q)).collect()
    }

    /// The two parts of the column, cut across it where its middle line is
    /// nearest to `at`. `None` at an end, and for a ring.
    pub fn split_at(&self, at: Point) -> Option<[SatinGeometry; 2]> {
        let (pairs, k) = self.pair_at(at).filter(|_| !self.is_ring())?;
        Some([Self::from_pairs(&pairs[..=k]), Self::from_pairs(&pairs[k..])])
    }

    /// The ring column with its start and end where its middle line is
    /// nearest to `at`. `None` if it is there already, and for a column that
    /// is no ring.
    pub fn seam_at(&self, at: Point) -> Option<SatinGeometry> {
        let (pairs, k) = self.pair_at(at).filter(|_| self.is_ring())?;
        let mut from = pairs[k..].to_vec();
        from.extend_from_slice(&pairs[1..=k]);
        Some(Self::from_pairs(&from))
    }

    /// The column goes round and ends where it starts.
    pub fn is_ring(&self) -> bool {
        let Some(pairs) = self.pairs(0.5) else { return false };
        let (Some(first), Some(last)) = (pairs.first(), pairs.last()) else {
            return false;
        };
        pairs.len() > 4 && first.0.distance(last.0) < 0.05 && first.1.distance(last.1) < 0.05
    }

    /// The pairs of the column, and the one whose middle is nearest to `at`
    /// if it is not at an end.
    #[allow(clippy::type_complexity)]
    fn pair_at(&self, at: Point) -> Option<(Vec<(Point, Point)>, usize)> {
        let pairs = self.pairs(0.5)?;
        let d = |i: &usize| pairs[*i].0.midpoint(pairs[*i].1).distance(at);
        let k = (0..pairs.len()).min_by(|a, b| d(a).total_cmp(&d(b)))?;
        (k >= 2 && k + 3 <= pairs.len()).then_some((pairs, k))
    }

    fn from_pairs(pairs: &[(Point, Point)]) -> SatinGeometry {
        let (a, b): (Vec<Point>, Vec<Point>) = pairs.iter().copied().unzip();
        SatinGeometry {
            rungs: (0..a.len()).step_by(4).skip(1).map(|i| (a[i], b[i])).collect(),
            rail_a: polyline_path(&a),
            rail_b: polyline_path(&b),
        }
    }

    /// Pairs of points across the column about `step` apart: at each rung,
    /// and between two rungs at the same part of the length of each rail.
    fn pairs(&self, step: f64) -> Option<Vec<(Point, Point)>> {
        let l = self.lines(step)?;
        let at = |(s, t): &(f64, f64)| (point_at(&l.a, &l.at_a, *s), point_at(&l.b, &l.at_b, *t));
        // The first pair is the first points of the rails.
        let first = (l.a[0], l.b[0]);
        Some(std::iter::once(first).chain(l.places[1..].iter().map(at)).collect())
    }

    /// The rails as lines, the rungs as lengths along the rails, and the
    /// pairs of [`SatinGeometry::pairs`] as lengths.
    pub(crate) fn lines(&self, step: f64) -> Option<ColumnLines> {
        let line = |p: &Path| -> Option<Vec<Point>> {
            let mut pts: Vec<Point> = Vec::new();
            for l in p.flatten(0.05) {
                // A closed rail (a ring) goes back to its start.
                let start = l.points.first().copied().filter(|_| l.closed);
                pts.extend(l.points);
                pts.extend(start);
            }
            pts.dedup();
            (pts.len() >= 2).then_some(pts)
        };
        let (ra, rb) = (line(&self.rail_a)?, line(&self.rail_b)?);
        let lengths = |r: &[Point]| {
            let mut l = vec![0.0];
            for w in r.windows(2) {
                l.push(l[l.len() - 1] + w[0].distance(w[1]));
            }
            l
        };
        let (la, lb) = (lengths(&ra), lengths(&rb));
        let (ta, tb) = (la[la.len() - 1], lb[lb.len() - 1]);
        if ta <= 0.0 || tb <= 0.0 {
            return None;
        }
        // At most about MAX_PAIRS pairs (the audit of P22: a column of
        // 1.5 km gave 3 million, and an Ink/Stitch file of 120 MB).
        let step = step.max((ta + tb) / 2.0 / MAX_PAIRS);
        let project = |r: &[Point], l: &[f64], p: Point| {
            let mut best = (f64::INFINITY, 0.0);
            for (i, w) in r.windows(2).enumerate() {
                let q = p.nearest_on_segment(w[0], w[1]);
                let d = q.distance(p);
                if d < best.0 {
                    best = (d, l[i] + w[0].distance(q));
                }
            }
            best.1
        };
        let mut rungs: Vec<(f64, f64)> = self
            .rungs
            .iter()
            .map(|&(p, q)| (project(&ra, &la, p), project(&rb, &lb, q)))
            .collect();
        rungs.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut keys = vec![(0.0, 0.0)];
        for r in rungs {
            let last = keys[keys.len() - 1];
            if r.0 > last.0 + 1e-6 && r.1 > last.1 + 1e-6 && r.0 < ta - 1e-6 && r.1 < tb - 1e-6 {
                keys.push(r);
            }
        }
        keys.push((ta, tb));
        let mut places = vec![(0.0, 0.0)];
        for w in keys.windows(2) {
            let (da, db) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let n = ((da + db) / 2.0 / step).ceil().max(1.0) as usize;
            for q in 1..=n {
                let f = q as f64 / n as f64;
                places.push((w[0].0 + f * da, w[0].1 + f * db));
            }
        }
        Some(ColumnLines {
            a: ra,
            at_a: la,
            b: rb,
            at_b: lb,
            keys,
            places,
        })
    }
}

/// The rails of a column as lines (see [`SatinGeometry::lines`]).
pub(crate) struct ColumnLines {
    pub a: Vec<Point>,
    /// The length along the rail at each point.
    pub at_a: Vec<f64>,
    pub b: Vec<Point>,
    pub at_b: Vec<f64>,
    /// The two ends and the rungs between them, as lengths along each rail.
    pub keys: Vec<(f64, f64)>,
    /// Pairs across the column, as lengths along each rail.
    pub places: Vec<(f64, f64)>,
}

/// The point of the line `r` at the length `s` (`l`: the length at each point).
pub(crate) fn point_at(r: &[Point], l: &[f64], s: f64) -> Point {
    let i = l.partition_point(|&x| x <= s).clamp(1, r.len() - 1);
    let seg = l[i] - l[i - 1];
    let f = if seg > 0.0 {
        ((s - l[i - 1]) / seg).clamp(0.0, 1.0)
    } else {
        0.0
    };
    r[i - 1].lerp(r[i], f)
}

/// Tolerance to flatten a centerline for [`SatinGeometry::from_centerline`], in mm.
const CENTERLINE_TOL_MM: f64 = 0.05;
/// At sharp corners the rails go no farther out than this many half widths.
const MAX_MITER: f64 = 2.0;
/// Corners sharper than this (the cosine of the turn) get a cap.
const CAP_COS: f64 = 0.707;
/// [`SatinGeometry::from_centerline`] puts a rung at least this often, so
/// the rails stay paired on curves.
const RUNG_STEP_MM: f64 = 2.0;
/// [`SatinGeometry::from_closed_centerline`] puts a rung at each corner of a rail that turns
/// more than this (the cosine of the turn, about 18°).
const BAND_CORNER_COS: f64 = 0.95;
/// The rungs of a fan in [`SatinGeometry::from_closed_centerline`] go on
/// along the rail by this step, mm (the needle points stay at one place).
const FAN_STEP_MM: f64 = 0.001;
/// [`SatinGeometry::from_closed_centerline`] does not count a part or a hole
/// of a smaller area than this (specks where round joins meet), mm².
const SPECK_MM2: f64 = 0.05;

/// Points of a closed ring, and the length along it at each point.
struct Ring {
    pts: Vec<Point>,
    at: Vec<f64>,
}

impl Ring {
    fn new(mut pts: Vec<Point>) -> Ring {
        pts.dedup();
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let mut at = vec![0.0];
        for i in 0..pts.len() {
            let next = pts[(i + 1) % pts.len()];
            at.push(at[i] + pts[i].distance(next));
        }
        Ring { pts, at }
    }

    fn len(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    /// Length along the ring of the ring point nearest to `p`.
    fn project(&self, p: Point) -> f64 {
        let n = self.pts.len();
        let mut best = (f64::INFINITY, 0.0);
        for i in 0..n {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % n]);
            let d = b - a;
            let l2 = d.length_sq();
            let t = if l2 > 0.0 {
                ((p - a).dot(d) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dist = p.distance(a.lerp(b, t));
            if dist < best.0 {
                best = (dist, self.at[i] + t * (self.at[i + 1] - self.at[i]));
            }
        }
        best.1
    }

    fn at(&self, s: f64) -> Point {
        let n = self.pts.len();
        let s = s.rem_euclid(self.len());
        let i = self.at.partition_point(|&l| l <= s).clamp(1, n) - 1;
        let seg = self.at[i + 1] - self.at[i];
        let t = if seg > 0.0 { (s - self.at[i]) / seg } else { 0.0 };
        self.pts[i].lerp(self.pts[(i + 1) % n], t)
    }

    /// The ring from `from` to `to` (lengths along the ring), forward or backward.
    fn arc(&self, from: f64, to: f64, forward: bool) -> Vec<Point> {
        let l = self.len();
        let span = if forward {
            (to - from).rem_euclid(l)
        } else {
            (from - to).rem_euclid(l)
        };
        let mut out = vec![self.at(from)];
        // The ring points inside the arc, in order.
        let mut inner: Vec<(f64, Point)> = self
            .pts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let d = if forward {
                    (self.at[i] - from).rem_euclid(l)
                } else {
                    (from - self.at[i]).rem_euclid(l)
                };
                (d, *p)
            })
            .filter(|(d, _)| *d > 1e-9 && *d < span - 1e-9)
            .collect();
        inner.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(inner.into_iter().map(|(_, p)| p));
        out.push(self.at(to));
        out
    }
}

/// The most pairs of [`SatinGeometry::pairs`] (about).
const MAX_PAIRS: f64 = 20_000.0;

/// [`SatinGeometry::from_outline_to_ends`]: where the outline goes on more
/// than this (mm) beyond the first or the last angle line, the column goes
/// on to the end of the shape.
const END_GAP_MM: f64 = 0.5;
/// Out along a side to the end of a shape, the column ends on that side
/// where the outline turns more than 60° from the way out (a corner of a
/// flat or a slanted end).
const END_TURN_COS: f64 = 0.5;
/// Where the two sides meet at one point (a pointed or a round end), the
/// last line is this far (mm) in from it.
const END_TIP_MM: f64 = 0.05;

/// The line at the end of the shape `ring` beyond the angle line `line`
/// (`next` is the angle line after it), from the side of `line.0` to the
/// side of `line.1`. `None` if the outline goes on less than
/// [`END_GAP_MM`] beyond `line`.
fn end_line(ring: &Ring, line: (Point, Point), next: (Point, Point)) -> Option<(Point, Point)> {
    let l = ring.len();
    let (sa, sb, sn) = (ring.project(line.0), ring.project(line.1), ring.project(next.0));
    // The end: the part of the ring from `line.0` to `line.1` that does not
    // hold the next line.
    let forward = (sn - sa).rem_euclid(l) >= (sb - sa).rem_euclid(l);
    let end = ring.arc(sa, sb, forward);
    if end.len() < 3 {
        return None;
    }
    let back: Vec<Point> = end.iter().rev().copied().collect();
    // The way out of the column: along its two sides into the end, over
    // half the width of the line.
    let reach = 0.5 * line.0.distance(line.1);
    let into = |pts: &[Point]| -> Point {
        let mut left = reach;
        for w in pts.windows(2) {
            let d = w[0].distance(w[1]);
            if left <= d && d > 0.0 {
                return w[0].lerp(w[1], left / d) - pts[0];
            }
            left -= d;
        }
        pts[pts.len() - 1] - pts[0]
    };
    let mid = line.0.midpoint(line.1);
    let toward_end = end.iter().fold(Point::new(0.0, 0.0), |s, &p| s + (p - mid));
    let out = (into(&end).normalized().unwrap_or_default() + into(&back).normalized().unwrap_or_default())
        .normalized()
        .or_else(|| {
            let n = (line.1 - line.0).perp().normalized()?;
            Some(if n.dot(toward_end) < 0.0 { -n } else { n })
        })?;
    let h = |p: Point| (p - mid).dot(out);
    let (far_at, far) = end
        .iter()
        .enumerate()
        .map(|(i, &p)| (i, h(p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if far < END_GAP_MM {
        return None;
    }
    // Out along each side to its corner.
    let corner = |pts: &[Point]| -> usize {
        pts.windows(2)
            .position(|w| (w[1] - w[0]).normalized().is_some_and(|u| u.dot(out) < END_TURN_COS))
            .unwrap_or(pts.len() - 1)
    };
    let (ia, ib) = (corner(&end), end.len() - 1 - corner(&back));
    if ia < ib {
        // (Both sides turn at once: a blunt end, which stays as it is.)
        return (ia > 0 || ib < end.len() - 1).then(|| (end[ia], end[ib]));
    }
    // The sides meet: on each side, the point `END_TIP_MM` in from the far
    // point.
    let level = far - END_TIP_MM;
    let down = |pts: &[Point]| -> Option<Point> {
        pts.windows(2).find_map(|w| {
            let (h0, h1) = (h(w[0]), h(w[1]));
            (h0 >= level && h1 < level).then(|| w[0].lerp(w[1], (h0 - level) / (h0 - h1)))
        })
    };
    let before: Vec<Point> = end[..=far_at].iter().rev().copied().collect();
    let (pa, pb) = (down(&before)?, down(&end[far_at..])?);
    (pa.distance(pb) > 1e-9).then_some((pa, pb))
}

fn polyline_path(pts: &[Point]) -> Path {
    pts[1..]
        .iter()
        .fold(Path::new().move_to(pts[0]), |path, q| path.line_to(*q))
}

/// The point of the closed `ring` nearest `p`: the index of its side and
/// the point.
fn nearest_on_ring(ring: &[Point], p: Point) -> (usize, Point) {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let d = b - a;
            let t = if d.length_sq() > 0.0 {
                ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (i, a + d * t)
        })
        .min_by(|x, y| x.1.distance(p).total_cmp(&y.1.distance(p)))
        .unwrap_or((0, ring[0]))
}

/// The point where the ray from `p` in direction `u` first meets the
/// closed `ring`, if it does.
fn ring_hit(ring: &[Point], p: Point, u: Point) -> Option<Point> {
    let n = ring.len();
    (0..n)
        .filter_map(|i| {
            let (w0, w1) = (ring[i], ring[(i + 1) % n]);
            let d = w1 - w0;
            let den = u.x * d.y - u.y * d.x;
            if den.abs() < 1e-12 {
                return None;
            }
            let q = w0 - p;
            let t = (q.x * d.y - q.y * d.x) / den;
            let v = (q.x * u.y - q.y * u.x) / den;
            (t > 1e-9 && (0.0..=1.0).contains(&v)).then_some((t, w0 + d * v))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, q)| q)
}

/// The length along a column round a corner that turns `cos` (the cosine
/// of the turn) over which the stitches turn, for
/// [`SatinGeometry::from_closed_centerline`]: the outside rail is longer
/// than the inside rail by about the width times the tangent of half the
/// turn, and the turn starts where the inside rail is `turn` times that
/// length from the corner, so along the turn the outside goes at most
/// 1 + 1 / `turn` times as far as the inside.
fn turn_length(cos: f64, width: f64, turn: f64, mitre: f64) -> f64 {
    let half_turn = ((1.0 - cos) / (1.0 + cos).max(1e-9)).sqrt().min(mitre);
    turn * width * half_turn
}

/// The farthest a rung along the bisector of a corner that turns `cos`
/// can go to the other rail, for [`SatinGeometry::from_closed_centerline`]:
/// the inside rail has its point half the width / cos(turn / 2) from the
/// corner of the line, and the outside rail its mitre at most
/// `mitre` half widths from it (with a quarter more). At a sharp
/// point this is longer than three widths (a point of 26° and a border of
/// 1 mm: 3.2 mm), and with no rung there the stitches fan round the point.
fn corner_reach(cos: f64, width: f64, mitre: f64) -> f64 {
    let half_cos = ((1.0 + cos) / 2.0).max(0.0).sqrt().max(1e-3);
    (3.0 * width).max(1.25 * width / 2.0 * (1.0 / half_cos + mitre))
}

/// The closed `ring` from its point nearest `p` (the ring does not repeat
/// its first point).
fn ring_from(ring: &[Point], p: Point) -> Vec<Point> {
    let n = ring.len();
    let (i, q) = nearest_on_ring(ring, p);
    let mut out = vec![q];
    for k in 1..=n {
        let r = ring[(i + k) % n];
        if out.last() != Some(&r) && (k < n || r != q) {
            out.push(r);
        }
    }
    out
}

/// The mitres of the corners of the closed line `pts` for
/// [`SatinGeometry::from_closed_centerline`]: for each corner that sticks
/// out on the side of an offset of `h` (`outward`, or in), the area between
/// the round join and the point of the mitre (cut off at `mitre` half
/// widths). `sign` is the sign of the area of the line. A corner turns
/// more than [`BAND_CORNER_COS`], and the mitre reaches along each side no
/// farther than the side goes: a corner of small steps (the edge of a
/// picture) or of a curve stays round, so the rails have no spikes there.
fn mitre_wedges(pts: &[Point], h: f64, sign: f64, outward: bool, mitre: f64) -> Vec<emb_geom::region::Region> {
    let n = pts.len();
    let mut wedges = Vec::new();
    for i in 0..n {
        let (p0, v, p1) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (Some(d0), Some(d1)) = ((v - p0).normalized(), (p1 - v).normalized()) else {
            continue;
        };
        let cos = d0.dot(d1);
        let cross = d0.x * d1.y - d0.y * d1.x;
        // A turn to the left sticks out on the right; the inside of a line
        // with a positive area is on its left.
        if cos >= BAND_CORNER_COS || (sign * cross > 0.0) != outward {
            continue;
        }
        let side = if outward { -sign } else { sign };
        let (n0, n1) = (d0.perp() * (side * h), d1.perp() * (side * h));
        let Some(u) = (n0 + n1).normalized() else {
            continue;
        };
        // The point of the mitre is h / cos(turn / 2) from the corner, and
        // h tan(turn / 2) along each side from the round join.
        let half_cos = ((1.0 + cos) / 2.0).sqrt();
        let along = d0.dot(u);
        let (reach, tip) = if h <= mitre * h * half_cos {
            let reach = h * ((1.0 - cos) / (1.0 + cos)).sqrt();
            (reach, vec![v + n0 + d0 * reach])
        } else if along > 1e-9 {
            let reach = (mitre * h - n0.dot(u)) / along;
            (reach, vec![v + n0 + d0 * reach, v + n1 - d1 * reach])
        } else {
            continue;
        };
        if v.distance(p0) < reach || v.distance(p1) < reach {
            continue;
        }
        let mut ring = vec![v, v + n0];
        ring.extend(tip);
        ring.push(v + n1);
        wedges.push(emb_geom::region::Region::new(ring, Vec::new()));
    }
    wedges
}

/// A rail as a polyline (a closed rail ends where it starts), with the
/// length along it at each point.
struct RailPoints {
    pts: Vec<Point>,
    at: Vec<f64>,
}

impl RailPoints {
    fn new(pts: Vec<Point>) -> RailPoints {
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        RailPoints { pts, at }
    }

    fn len(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    /// The point at the length `s` along the rail.
    fn at(&self, s: f64) -> Point {
        let s = s.clamp(0.0, self.len());
        let i = self.at.partition_point(|&l| l <= s).clamp(1, self.pts.len() - 1);
        let seg = self.at[i] - self.at[i - 1];
        let t = if seg > 0.0 { (s - self.at[i - 1]) / seg } else { 0.0 };
        self.pts[i - 1].lerp(self.pts[i], t)
    }

    /// The length along the rail of its point nearest `p`.
    fn project(&self, p: Point) -> f64 {
        let mut best = (f64::INFINITY, 0.0);
        for (i, w) in self.pts.windows(2).enumerate() {
            let d = w[1] - w[0];
            let t = if d.length_sq() > 0.0 {
                ((p - w[0]).dot(d) / d.length_sq()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dist = p.distance(w[0].lerp(w[1], t));
            if dist < best.0 {
                best = (dist, self.at[i] + t * (self.at[i + 1] - self.at[i]));
            }
        }
        best.1
    }
}

impl RailPoints {
    /// The corners of the closed rail (not its first and last point):
    /// where it turns more than [`BAND_CORNER_COS`] between two sides of at
    /// least `side` mm. Small steps (the edge of a picture) and the short
    /// sides of a curve are not corners.
    fn corners(&self, side: f64) -> Vec<usize> {
        let p = &self.pts;
        (1..p.len() - 1)
            .filter(|&i| {
                let (s0, s1) = (p[i] - p[i - 1], p[i + 1] - p[i]);
                let turn = s0
                    .normalized()
                    .zip(s1.normalized())
                    .is_some_and(|(d0, d1)| d0.dot(d1) < BAND_CORNER_COS);
                turn && s0.length() >= side && s1.length() >= side
            })
            .collect()
    }

    /// The length along the rail where the ray from `p` in direction `u`
    /// first meets it, and the distance to there.
    fn hit(&self, p: Point, u: Point) -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64)> = None;
        for (i, w) in self.pts.windows(2).enumerate() {
            let d = w[1] - w[0];
            let den = u.x * d.y - u.y * d.x;
            if den.abs() < 1e-12 {
                continue;
            }
            let q = w[0] - p;
            let t = (q.x * d.y - q.y * d.x) / den;
            let v = (q.x * u.y - q.y * u.x) / den;
            if t > 1e-9 && (0.0..=1.0).contains(&v) && best.is_none_or(|b| t < b.1) {
                best = Some((self.at[i] + v * (self.at[i + 1] - self.at[i]), t));
            }
        }
        best
    }
}

/// The longest chain of `places` (in order of the first length) in which
/// the second length does not go back.
fn longest_chain(places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    // Patience sorting: `tails[k]` is the index of the end of the best
    // chain of k + 1 places, `before` the place before each in its chain.
    let mut tails: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; places.len()];
    for (i, p) in places.iter().enumerate() {
        let k = tails.partition_point(|&t| places[t].1 <= p.1);
        if k > 0 {
            before[i] = tails[k - 1];
        }
        if k == tails.len() {
            tails.push(i);
        } else {
            tails[k] = i;
        }
    }
    let mut chain = Vec::with_capacity(tails.len());
    let mut i = tails.last().copied().unwrap_or(usize::MAX);
    while i != usize::MAX {
        chain.push(places[i]);
        i = before[i];
    }
    chain.reverse();
    chain
}

/// `true` if, between two rungs (`chain`: lengths along `a` and `b`, the
/// last one to the first round the rings), a point of one rail is farther
/// from the other rail than [`FAN_REACH`] times the longer of the two rungs
/// (and a quarter of the width): the rails do not go side by side there.
fn fans(a: &RailPoints, b: &RailPoints, chain: &[(f64, f64)], width: f64) -> bool {
    // The points of `r` from `s0` to `s1` (`s1` can be past the end: round
    // the ring again).
    let arc = |r: &RailPoints, s0: f64, s1: f64| -> Vec<Point> {
        let len = r.len();
        let mut out = vec![r.at(s0)];
        for lap in [0.0, len] {
            for (i, &s) in r.at.iter().enumerate() {
                if s + lap > s0 && s + lap < s1 {
                    out.push(r.pts[i]);
                }
            }
        }
        out.push(r.at(if s1 > len { s1 - len } else { s1 }));
        out
    };
    // At most about 400 points of a long arc are measured.
    let far = |from: &[Point], to: &[Point], limit: f64| {
        from.iter().step_by(from.len() / 400 + 1).any(|&p| {
            to.windows(2)
                .map(|w| p.distance_to_segment(w[0], w[1]))
                .fold(f64::INFINITY, f64::min)
                > limit
        })
    };
    let n = chain.len();
    (0..n).any(|k| {
        let (a0, b0) = chain[k];
        let (a1, b1) = if k + 1 < n {
            chain[k + 1]
        } else {
            (chain[0].0 + a.len(), chain[0].1 + b.len())
        };
        let rung = |s: f64, t: f64| a.at(s % a.len()).distance(b.at(t % b.len()));
        let limit = FAN_REACH * rung(a0, b0).max(rung(a1, b1)) + width / 4.0;
        let (pa, pb) = (arc(a, a0, a1), arc(b, b0, b1));
        far(&pa, &pb, limit) || far(&pb, &pa, limit)
    })
}

/// See [`fans`]: between two rungs, the rails of a closed border are at
/// most this many times the longer rung apart.
const FAN_REACH: f64 = 1.5;

/// The rungs of [`SatinGeometry::from_closed_centerline`] as lengths along
/// rails `a` and `b`. Each corner of a rail has a rung along its bisector
/// to the other rail: corner to corner at a mitre, to the middle of the
/// curve round a sharp point. Between the corners, the outside (longer)
/// rail has rungs at even steps of at most `RUNG_STEP_MM` to the nearest
/// point of the other rail, but not near a corner: there the column goes
/// from the last of these rungs to the rung of the corner, so the
/// stitches turn a little at a time over a length of the side and do not
/// all go into the corner. The column has a pair of needle points at each
/// rung, so only one rail has the steps: else a pattern with a large
/// spacing (E stitch) gets its stitches nearer together.
///
/// `start` is the cosine of the turn of the line at its start, if the line
/// starts at a corner: the rails then start across the corner (the first
/// and the last rung of the column), and the stitches turn round it as
/// round the other corners.
fn band_rungs(
    a: &RailPoints,
    b: &RailPoints,
    width: f64,
    turn: f64,
    start: Option<f64>,
    mitre: f64,
) -> Vec<(f64, f64)> {
    let (ca, cb) = (a.corners(width / 2.0), b.corners(width / 2.0));
    let mut rungs = Vec::new();
    // The rungs of the corners, with the length of the turn round each.
    let mut turns: Vec<(f64, f64, f64)> = start
        .map(|c| (0.0, 0.0, turn_length(c, width, turn, mitre)))
        .into_iter()
        .collect();
    // Rungs along the bisectors of the corners.
    for (from, corners, to, a_first) in [(a, &ca, b, true), (b, &cb, a, false)] {
        for &i in corners {
            let p = &from.pts;
            let (d0, d1) = ((p[i] - p[i - 1]).normalized(), (p[i + 1] - p[i]).normalized());
            let Some(u) = d0.zip(d1).and_then(|(d0, d1)| (d0.perp() + d1.perp()).normalized()) else {
                continue;
            };
            let c = d0.zip(d1).map_or(1.0, |(d0, d1)| d0.dot(d1));
            let reach = corner_reach(c, width, mitre);
            let hit = [u, u * -1.0]
                .into_iter()
                .filter_map(|u| to.hit(p[i], u))
                .filter(|h| h.1 < reach)
                .min_by(|x, y| x.1.total_cmp(&y.1));
            let Some((s, _)) = hit else {
                continue;
            };
            let rung = if a_first { (from.at[i], s) } else { (s, from.at[i]) };
            turns.push((rung.0, rung.1, turn_length(c, width, turn, mitre)));
            rungs.push(rung);
        }
    }
    // Rungs at even steps of the outside rail.
    let a_out = a.len() >= b.len();
    let (from, to) = if a_out { (a, b) } else { (b, a) };
    // The distance along a closed rail of length `l`.
    let apart = |x: f64, y: f64, l: f64| (x - y).abs().min(l - (x - y).abs());
    let in_turn = |(sa, sb): (f64, f64)| {
        turns
            .iter()
            .any(|&(ta, tb, z)| apart(sa, ta, a.len()) < z || apart(sb, tb, b.len()) < z)
    };
    let mut ends: Vec<f64> = (if a_out { &ca } else { &cb }).iter().map(|&i| from.at[i]).collect();
    ends.insert(0, 0.0);
    ends.push(from.len());
    for w in ends.windows(2) {
        let n = ((w[1] - w[0]) / RUNG_STEP_MM).ceil().max(1.0);
        for k in 1..n as usize {
            let s = w[0] + (w[1] - w[0]) * k as f64 / n;
            let t = to.project(from.at(s));
            let rung = if a_out { (s, t) } else { (t, s) };
            if !in_turn(rung) {
                rungs.push(rung);
            }
        }
    }
    rungs
}

impl SatinGeometry {
    /// A turning column from a closed outline and stitch angle lines
    /// ("complex turning"). The first and the last angle line cut the
    /// outline into the two rails; all angle lines become rungs. `None` if
    /// there are fewer than two angle lines or the outline has no area.
    pub fn from_outline(outline: &Path, angle_lines: &[(Point, Point)]) -> Option<SatinGeometry> {
        let line = outline.flatten(CENTERLINE_TOL_MM).into_iter().next()?;
        let ring = Ring::new(line.points);
        if ring.pts.len() < 3 || angle_lines.len() < 2 || ring.len() <= 0.0 {
            return None;
        }
        let (first, last) = (angle_lines[0], angle_lines[angle_lines.len() - 1]);
        let (a0, b0) = (ring.project(first.0), ring.project(first.1));
        let (a1, b1) = (ring.project(last.0), ring.project(last.1));
        let l = ring.len();
        // Rail A goes from a0 to a1 the way that does not pass b0.
        let between = |from: f64, to: f64, x: f64, forward: bool| {
            let (span, d) = if forward {
                ((to - from).rem_euclid(l), (x - from).rem_euclid(l))
            } else {
                ((from - to).rem_euclid(l), (from - x).rem_euclid(l))
            };
            d > 1e-9 && d < span - 1e-9
        };
        let fwd_a = !between(a0, a1, b0, true);
        let fwd_b = !between(b0, b1, a0, true);
        let rail_a = ring.arc(a0, a1, fwd_a);
        let rail_b = ring.arc(b0, b1, fwd_b);
        if rail_a.len() < 2 || rail_b.len() < 2 {
            return None;
        }
        Some(SatinGeometry {
            rail_a: polyline_path(&rail_a),
            rail_b: polyline_path(&rail_b),
            rungs: angle_lines.to_vec(),
        })
    }

    /// [`SatinGeometry::from_outline`] for a column made from a shape
    /// (Convert to Satin): where the outline goes on more than
    /// [`END_GAP_MM`] beyond the first or the last angle line, the column
    /// goes on to the end of the shape. Its new first or last line is the
    /// edge of a flat or a slanted end (between the corners where the
    /// outline turns from the way out, [`END_TURN_COS`]), or a line
    /// [`END_TIP_MM`] in from the point of a pointed or a round end. (A
    /// tester's wavy line lost both ends: its spine stopped on a side,
    /// 1.5 mm from the end.)
    pub fn from_outline_to_ends(outline: &Path, angle_lines: &[(Point, Point)]) -> Option<SatinGeometry> {
        let line = outline.flatten(CENTERLINE_TOL_MM).into_iter().next()?;
        let ring = Ring::new(line.points);
        let n = angle_lines.len();
        if ring.pts.len() < 3 || n < 2 || ring.len() <= 0.0 {
            return None;
        }
        let mut lines = angle_lines.to_vec();
        if let Some(first) = end_line(&ring, angle_lines[0], angle_lines[1]) {
            lines.insert(0, first);
        }
        if let Some(last) = end_line(&ring, angle_lines[n - 1], angle_lines[n - 2]) {
            lines.push(last);
        }
        SatinGeometry::from_outline(outline, &lines)
    }

    /// The column with new stitch angle lines from a direction line: lines
    /// at `angle_deg` to `line` (90°: square to it), about `step` apart
    /// along it, from rail to rail (`emb_geom::spine::cross_lines`). The
    /// rails stay. `None` if fewer than two lines cross the column.
    pub fn with_direction(&self, line: &[Point], angle_deg: f64, step: f64) -> Option<SatinGeometry> {
        let flat = |p: &Path| p.flatten(CENTERLINE_TOL_MM).into_iter().next();
        let (a, b) = (flat(&self.rail_a)?, flat(&self.rail_b)?);
        // The area of the column: a ring column has two closed rails.
        let rings: Vec<Vec<Point>> = if a.closed && b.closed {
            vec![a.points.clone(), b.points.clone()]
        } else {
            vec![a.points.iter().chain(b.points.iter().rev()).copied().collect()]
        };
        let near = |pts: &[Point], p: Point| {
            pts.windows(2)
                .map(|w| p.distance_to_segment(w[0], w[1]))
                .fold(f64::INFINITY, f64::min)
        };
        let lines: Vec<(Point, Point)> = emb_geom::spine::cross_lines(&rings, line, angle_deg, step)
            .into_iter()
            // The first point of a rung is on rail A.
            .map(|(l, r)| {
                if near(&a.points, l) <= near(&a.points, r) {
                    (l, r)
                } else {
                    (r, l)
                }
            })
            .collect();
        (lines.len() >= 2).then(|| SatinGeometry {
            rungs: lines,
            ..self.clone()
        })
    }

    /// As [`SatinGeometry::from_centerline`], but at corners sharper than
    /// 45° the outer rail is cut off straight (cap corner) and the inner
    /// rail comes to its point.
    pub fn from_centerline_capped(center: &Path, width: f64) -> SatinGeometry {
        SatinGeometry::capped_with(center, width, &CornerLimits::default())
    }

    /// [`SatinGeometry::from_centerline_capped`] with the limits of the
    /// corners.
    pub fn capped_with(center: &Path, width: f64, limits: &CornerLimits) -> SatinGeometry {
        let corner_cos = limits.corner_cos();
        SatinGeometry::cut_corners(center, width, None, |cos| (cos < corner_cos).then_some(0.0))
    }

    /// [`SatinGeometry::from_centerline`] with the limits of the corners: a
    /// point that is longer than the longest mitre is cut off square to it.
    pub fn mitred_with(center: &Path, width: f64, limits: &CornerLimits) -> SatinGeometry {
        let mitre = limits.longest_mitre();
        if mitre == MAX_MITER {
            return SatinGeometry::from_centerline(center, width);
        }
        SatinGeometry::cut_corners(center, width, Some(mitre), |cos| {
            let half_cos = ((1.0 + cos) / 2.0).max(0.0).sqrt();
            let along = (1.0 - half_cos * half_cos).max(0.0).sqrt();
            // As far along each side as the cut at `mitre` half widths.
            (cos < BAND_CORNER_COS && mitre * half_cos < 1.0).then(|| (mitre - half_cos) / along.max(1e-9))
        })
    }

    /// Rails along `center` whose outside is cut at the corners that `cut`
    /// selects (from the cosine of the turn): two points, each square out
    /// from the corner and then so many half widths on along its side. With
    /// `mitre`, the other corners go out to that many half widths, and the
    /// rungs are those of [`SatinGeometry::from_centerline`].
    fn cut_corners(center: &Path, width: f64, mitre: Option<f64>, cut: impl Fn(f64) -> Option<f64>) -> SatinGeometry {
        let longest = mitre.map_or(MAX_MITER, |m| m.max(MAX_MITER));
        let mut since_rung = 0.0;
        let Some(line) = center.flatten(CENTERLINE_TOL_MM).into_iter().next() else {
            return SatinGeometry::default();
        };
        let mut pts = line.points;
        pts.dedup();
        let closed = line.closed && pts.len() > 2;
        let n = pts.len();
        if n < 2 {
            return SatinGeometry::default();
        }
        let half = width.abs() / 2.0;
        let seg = |i: usize| (pts[(i + 1) % n] - pts[i]).normalized().unwrap_or_default();
        let (mut a, mut b, mut rungs) = (Vec::new(), Vec::new(), Vec::new());
        for (i, &pt) in pts.iter().enumerate() {
            if i > 0 {
                since_rung += pt.distance(pts[i - 1]);
            }
            let end = !closed && (i == 0 || i == n - 1);
            let (d0, d1) = match (closed, i) {
                (false, 0) => (seg(0), seg(0)),
                (false, i) if i == n - 1 => (seg(n - 2), seg(n - 2)),
                (_, i) => (seg((i + n - 1) % n), seg(i)),
            };
            let (n0, n1) = (d0.perp(), d1.perp());
            if let Some(on) = cut(d0.dot(d1)).filter(|_| !end) {
                // The turn is toward rail B if the next direction goes to its side.
                let to_b = d1.dot(n0) > 0.0;
                let m = (n0 + n1).normalized().unwrap_or(n1);
                let inner = m * (half / m.dot(n1).max(1.0 / longest));
                // Each side goes on past the corner by the cut.
                let (on0, on1) = (d0 * (half * on), d1 * (half * on));
                let (o0, o1) = (n0 * half, n1 * half);
                // At the cut of a mitre, the stitches do not all go into the
                // inside corner (the outside would be open): their ends
                // spread along the inside of both sides, as far as the side
                // goes.
                let (in0, in1) = if mitre.is_some() {
                    let cut = (n1 - n0 - d0 * on - d1 * on).length() * half;
                    let cos = d0.dot(d1);
                    let corner = half * ((1.0 - cos) / (1.0 + cos).max(1e-9)).sqrt().min(longest);
                    let room = |a: usize, b: usize| (pts[a].distance(pts[b]) / 2.0 - corner).clamp(0.0, cut / 2.0);
                    (d0 * room((i + n - 1) % n, i), d1 * room(i, (i + 1) % n))
                } else {
                    (Point::ZERO, Point::ZERO)
                };
                if to_b {
                    // Rail A is outside: two points; rail B: the inner point.
                    let bi = pt + inner;
                    for (q, r) in [(pt - o0 + on0, bi - in0), (pt - o1 - on1, bi + in1)] {
                        a.push(q);
                        rungs.push((q, r));
                    }
                    b.push(bi);
                } else {
                    let ai = pt - inner;
                    for (q, r) in [(pt + o0 + on0, ai - in0), (pt + o1 - on1, ai + in1)] {
                        b.push(q);
                        rungs.push((r, q));
                    }
                    a.push(ai);
                }
                continue;
            }
            let mm = (n0 + n1).normalized().unwrap_or(n1);
            let off = mm * (half / mm.dot(n1).max(1.0 / longest));
            a.push(pt - off);
            b.push(pt + off);
            if mitre.is_some() && !end && (n0.dot(n1) < 0.95 || since_rung >= RUNG_STEP_MM) {
                rungs.push((pt - off, pt + off));
                since_rung = 0.0;
            }
        }
        if closed {
            a.push(a[0]);
            b.push(b[0]);
        }
        SatinGeometry {
            rail_a: polyline_path(&a),
            rail_b: polyline_path(&b),
            rungs,
        }
    }

    /// A column of fixed `width` along a closed centerline, with rails at
    /// exactly half the width from the line (ADR 0192): each rail is the
    /// edge of the area of the line moved out or in by half the width
    /// (round, with a mitre at each corner of the line: [`mitre_wedges`]),
    /// and each rung goes
    /// from a point of one rail to the nearest point of the other. Rails
    /// A and B are on the sides of [`SatinGeometry::from_centerline`], go
    /// the same way round as the line and start across from its start.
    ///
    /// `from_centerline` moves each point of the line along its corner
    /// direction: where the line bends tighter than half the width, or
    /// has small steps (the outline of a shape traced from a picture), its
    /// rails go back and forth and the edges of the column are rough.
    ///
    /// `None` if the line is not one closed line with an area, or the area
    /// between the rails is not one ring (the line crosses itself, or the
    /// line moved in splits into parts, or moved out closes round a hole).
    ///
    /// `turn` is [`LineBorder::corner_turn`]: the stitches start to turn
    /// where the inside rail is `turn` times the extra length of the
    /// outside rail from a corner (0: at the corner).
    pub fn from_closed_centerline(center: &Path, width: f64, turn: f64) -> Option<SatinGeometry> {
        SatinGeometry::closed_band(center, width, turn, &CornerLimits::default())
    }

    /// [`SatinGeometry::from_closed_centerline`] with the limits of the
    /// corners.
    pub fn closed_band(center: &Path, width: f64, turn: f64, limits: &CornerLimits) -> Option<SatinGeometry> {
        let mitre = limits.longest_mitre();
        use emb_geom::region::{self, Join, Region};
        let lines = center.flatten(CENTERLINE_TOL_MM);
        let [line] = lines.as_slice() else {
            return None;
        };
        let mut pts = line.points.clone();
        pts.dedup();
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let half = width.abs() / 2.0;
        let area = region::ring_signed_area(&pts);
        if !line.closed || pts.len() < 3 || half <= 0.0 || area.abs() < half * half {
            return None;
        }
        let shape = [Region::new(pts.clone(), Vec::new())];
        // A line that crosses itself has another area as a region.
        let tidy = region::union(&shape, &[]);
        if tidy.len() != 1 || !tidy[0].holes.is_empty() || (tidy[0].area() - area.abs()).abs() > 1e-6 * area.abs() {
            return None;
        }
        // The edge of the area moved by `d`, the same way round as the line:
        // round, with the mitres of the corners.
        let edge = |d: f64| -> Option<Vec<Point>> {
            let round = region::offset(&shape, d, Join::Round);
            let wedges = mitre_wedges(&pts, d.abs(), area.signum(), d > 0.0, mitre);
            let moved = match (wedges.is_empty(), d > 0.0) {
                (true, _) => round,
                (false, true) => region::union(&round, &wedges),
                (false, false) => region::difference(&round, &wedges),
            };
            // Specks where the round joins meet are not parts or holes.
            let parts: Vec<Region> = moved.into_iter().filter(|r| r.area() > SPECK_MM2).collect();
            let [Region { mut outer, holes }] = parts.try_into().ok()?;
            if holes.iter().any(|h| region::ring_signed_area(h).abs() > SPECK_MM2) || outer.len() < 3 {
                return None;
            }
            if region::ring_signed_area(&outer).signum() != area.signum() {
                outer.reverse();
            }
            Some(outer)
        };
        let (out, inside) = (edge(half)?, edge(-half)?);
        // Rail B is on the left of the line (`perp`): inside a line that
        // goes round to the left (a positive area).
        let (a, b) = if area > 0.0 { (out, inside) } else { (inside, out) };
        // A line that starts at a corner: the rails start across it, along
        // its bisector (from the point of each rail nearest the corner, the
        // rung of the corner would go back round the start of the rails,
        // and the column would have no rung there).
        let n = pts.len();
        let (d0, d1) = ((pts[0] - pts[n - 1]).normalized(), (pts[1] - pts[0]).normalized());
        let start = d0.zip(d1).and_then(|(d0, d1)| {
            let c = d0.dot(d1);
            let sides = pts[0].distance(pts[n - 1]).min(pts[0].distance(pts[1]));
            let u = (d0.perp() + d1.perp()).normalized()?;
            // Rail B is on the side of `perp`.
            let at = (ring_hit(&a, pts[0], u * -1.0)?, ring_hit(&b, pts[0], u)?);
            (c < BAND_CORNER_COS && sides >= half).then_some((c, at))
        });
        let (a, b) = match start {
            Some((_, (pa, pb))) => (ring_from(&a, pa), ring_from(&b, pb)),
            None => {
                let a = ring_from(&a, pts[0]);
                let b = ring_from(&b, a[0]);
                (a, b)
            }
        };
        let closed = |r: &[Point]| -> Vec<Point> { r.iter().chain(r.first()).copied().collect() };
        let (ra, rb) = (RailPoints::new(closed(&a)), RailPoints::new(closed(&b)));
        let turn = if turn.is_finite() {
            turn.clamp(0.0, LineBorder::MAX_TURN)
        } else {
            LineBorder::DEFAULT_TURN
        };
        let mut places = band_rungs(&ra, &rb, width.abs(), turn, start.map(|(c, _)| c), mitre);
        places.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
        // A rung from corner to corner comes from each rail: one is used.
        places.dedup_by(|x, y| (x.0 - y.0).abs() < 1e-6 && (x.1 - y.1).abs() < 1e-6);
        // The column takes a rung only if it goes on along both rails: the
        // longest chain of rungs that does. A rung that goes back (round
        // the start of the rings) is not used. Where rungs go to one point
        // of a rail, they go on by a very small step from that point.
        let mut last = (0.0, 0.0);
        let mut rungs = Vec::new();
        let mut chain = Vec::new();
        for (sa, sb) in longest_chain(&places) {
            let (sa, sb) = (sa.max(last.0 + FAN_STEP_MM), sb.max(last.1 + FAN_STEP_MM));
            if sa >= ra.len() - FAN_STEP_MM || sb >= rb.len() - FAN_STEP_MM {
                continue;
            }
            rungs.push((ra.at(sa), rb.at(sb)));
            chain.push((sa, sb));
            last = (sa, sb);
        }
        // A part of the line narrower than the width (a tab, a slot, a
        // spike): one rail goes round it and the other does not, so the
        // stitches would fan across it. The column along the line
        // (`from_centerline`) sews it (the audit of 2026-12-11).
        // Across a corner at the start, the start of the rails is a rung.
        if start.is_some()
            && chain
                .first()
                .is_none_or(|&(sa, sb)| sa > FAN_STEP_MM || sb > FAN_STEP_MM)
        {
            chain.insert(0, (0.0, 0.0));
        }
        if fans(&ra, &rb, &chain, width.abs()) {
            return None;
        }
        Some(SatinGeometry {
            rail_a: polyline_path(&ra.pts),
            rail_b: polyline_path(&rb.pts),
            rungs,
        })
    }

    /// A column of fixed `width` along a centerline ("Column C"). Rail A is
    /// on the left of the line direction (on screen, Y down), rail B on the
    /// right. Rungs at the corners of the flattened line and every
    /// `RUNG_STEP_MM` keep the stitches straight across. Only the first subpath is used.
    pub fn from_centerline(center: &Path, width: f64) -> SatinGeometry {
        let Some(line) = center.flatten(CENTERLINE_TOL_MM).into_iter().next() else {
            return SatinGeometry::default();
        };
        let mut pts = line.points;
        pts.dedup();
        let closed = line.closed && pts.len() > 2;
        let n = pts.len();
        if n < 2 {
            return SatinGeometry::default();
        }
        let half = width.abs() / 2.0;
        // Unit normal of segment i (from point i to point i + 1), pointing to rail B.
        let seg_normal = |i: usize| -> Point {
            let d = pts[(i + 1) % n] - pts[i];
            d.perp().normalized().unwrap_or_default()
        };
        let mut a = Vec::with_capacity(n + 1);
        let mut b = Vec::with_capacity(n + 1);
        let mut rungs = Vec::new();
        let mut since_rung = 0.0;
        for i in 0..n {
            if i > 0 {
                since_rung += pts[i].distance(pts[i - 1]);
            }
            let (prev, next) = match (closed, i) {
                (false, 0) => (seg_normal(0), seg_normal(0)),
                (false, i) if i == n - 1 => (seg_normal(n - 2), seg_normal(n - 2)),
                (_, i) => (seg_normal((i + n - 1) % n), seg_normal(i)),
            };
            // Miter: the offset at a corner is longer, so the column keeps its width.
            let sum = prev + next;
            let m = sum.normalized().unwrap_or(next);
            let cos_half = m.dot(next).max(1.0 / MAX_MITER);
            let off = m * (half / cos_half);
            a.push(pts[i] - off);
            b.push(pts[i] + off);
            let end = !closed && (i == 0 || i == n - 1);
            if !end && (prev.dot(next) < 0.95 || since_rung >= RUNG_STEP_MM) {
                rungs.push((pts[i] - off, pts[i] + off));
                since_rung = 0.0;
            }
        }
        if closed {
            a.push(a[0]);
            b.push(b[0]);
        }
        let to_path = |p: &[Point]| {
            p[1..]
                .iter()
                .fold(Path::new().move_to(p[0]), |path, q| path.line_to(*q))
        };
        SatinGeometry {
            rail_a: to_path(&a),
            rail_b: to_path(&b),
            rungs,
        }
    }
}

/// Parameters of a running stitch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunningParams {
    pub stitch_length_mm: f64,
    /// 1 for a single run, 3 for a bean (triple) stitch.
    pub repeats: u32,
    pub style: RunStyle,
    pub pass: RunPass,
    /// With a border, the line sews as a column of fixed width along it (an
    /// outline stitch type such as satin, E stitch or coil). The run
    /// settings are not used then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<LineBorder>,
    /// With a motif, the line sews as the motif repeated along it (motif
    /// run). The run settings and the border are not used then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motif: Option<MotifRun>,
    /// Hand-stitch effect: needle points move at random by up to this
    /// much, so the line looks sewn by hand (0: off).
    #[serde(skip_serializing_if = "is_zero")]
    pub hand_mm: f64,
    /// The parts of the hand-stitch look with a value of their own (P31,
    /// ADR 0325).
    #[serde(default, skip_serializing_if = "hand_is_default")]
    pub hand_look: Box<HandLook>,
    /// Cording: a run to show where the cord goes, a stop to lay the cord,
    /// then a zigzag that holds the cord down.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cording: bool,
    /// The cord of a line with cording (P31, ADR 0326).
    #[serde(default, skip_serializing_if = "cord_is_default")]
    pub cord: Box<Cord>,
    /// With a ripple, the line sews as copies of itself that get smaller
    /// round a point or move along a guide (P11 Milestone 4). The border
    /// and the motif are not used then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ripple: Option<Ripple>,
    /// A cut line for a cutting needle (P11 Milestone 8, ADR 0051): the
    /// needle points are the cuts, with a trim between the parts (a travel
    /// stitch would cut the fabric too).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// Curve gap (P25, ADR 0257): the largest distance of a stitch from the
    /// line. Where the line bends, the stitches get shorter than
    /// `stitch_length_mm` for it (0: all stitches have the set length).
    #[serde(skip_serializing_if = "is_zero")]
    pub curve_gap_mm: f64,
    /// The pattern of a sculpture run (P25, ADR 0257); with none, triple and
    /// single stitches of `stitch_length_mm` in turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sculpt: Option<Sculpt>,
}

/// The pattern of a sculpture run (P25, ADR 0257): two kinds of stitches in
/// turn along the line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sculpt {
    pub first: SculptPart,
    pub second: SculptPart,
}

/// One kind of stitches of a sculpture run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SculptPart {
    pub stitch_mm: f64,
    /// How many times each stitch sews (an odd number: forward, back,
    /// forward).
    pub times: u32,
    /// How many of these stitches come one after the other.
    pub in_a_row: u32,
}

impl Default for SculptPart {
    fn default() -> Self {
        SculptPart {
            stitch_mm: 2.5,
            times: 1,
            in_a_row: 1,
        }
    }
}

impl Default for Sculpt {
    fn default() -> Self {
        Sculpt::with_length(2.5)
    }
}

impl Sculpt {
    /// The longest stitch of the pattern, mm.
    pub const MAX_STITCH_MM: f64 = 12.0;
    /// The most stitches of one kind in a row.
    pub const MAX_IN_A_ROW: u32 = 20;

    /// The pattern with no settings: a triple stitch and a single stitch,
    /// each `stitch_mm` long.
    pub fn with_length(stitch_mm: f64) -> Sculpt {
        let part = |times| SculptPart {
            stitch_mm,
            times,
            in_a_row: 1,
        };
        Sculpt {
            first: part(3),
            second: part(1),
        }
    }
}

/// A ripple stitch: lines that repeat the shape of a line.
///
/// A closed line makes rings that get smaller round `target` and are sewn
/// as one spiral. An open line makes copies that are sewn back and forth.
/// With a guide, the copies move along the guide (the first copy is the
/// line, the last is at the end of the guide).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ripple {
    /// The number of lines, the line itself included.
    pub lines: u32,
    /// The size of the last line, in percent of the line.
    pub end_percent: f64,
    /// The point that the lines get smaller round (design coordinates);
    /// with none, the middle of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Point>,
    /// The guide line (design coordinates).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guide: Vec<Point>,
}

impl Default for Ripple {
    fn default() -> Self {
        Ripple {
            lines: 10,
            end_percent: 0.0,
            target: None,
            guide: Vec::new(),
        }
    }
}

impl Ripple {
    /// Most lines of a ripple.
    pub const MAX_LINES: u32 = 500;
}

/// serde: the default look is not written.
fn hand_is_default(h: &HandLook) -> bool {
    *h == HandLook::default()
}

/// serde: the default cord is not written.
fn cord_is_default(c: &Cord) -> bool {
    *c == Cord::default()
}

pub(crate) fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Default for RunningParams {
    fn default() -> Self {
        Self {
            stitch_length_mm: 2.5,
            repeats: 1,
            style: RunStyle::Run,
            pass: RunPass::Once,
            border: None,
            motif: None,
            hand_mm: 0.0,
            hand_look: Box::default(),
            cording: false,
            cord: Box::default(),
            ripple: None,
            cut: false,
            curve_gap_mm: 0.0,
            sculpt: None,
        }
    }
}

/// A line sewn as a column of fixed width: the line is the middle of the column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineBorder {
    pub width_mm: f64,
    #[serde(default)]
    pub column: SatinParams,
    /// How the column goes round sharp corners of the line.
    #[serde(default, skip_serializing_if = "Corner::is_mitre")]
    pub corner: Corner,
    /// Where the stitches start to turn before a mitre corner of a closed
    /// line (ADR 0192): where the inside edge is this many times the extra
    /// length of the outside edge from the corner. 0 turns the stitches at
    /// the corner; a larger value starts the turn sooner and keeps the
    /// density more even.
    #[serde(
        default = "LineBorder::default_turn",
        skip_serializing_if = "LineBorder::is_default_turn"
    )]
    pub corner_turn: f64,
    /// Which corners are corners, and how far they go (ADR 0261).
    #[serde(default, skip_serializing_if = "CornerLimits::is_standard")]
    pub limits: CornerLimits,
}

/// The limits of the corners of a line with a width (P25 Milestone 5, ADR
/// 0261).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CornerLimits {
    /// Cap and lap: a turn of the line larger than this is a corner, in
    /// degrees.
    pub angle_deg: f64,
    /// Mitre: the point of a corner goes out at most this many half widths
    /// from the line; a longer point is cut off.
    pub mitre: f64,
    /// Lap: how far a column goes past the corner, in percent of the width.
    pub lap_percent: f64,
}

impl Default for CornerLimits {
    fn default() -> Self {
        CornerLimits {
            angle_deg: CornerLimits::STANDARD_ANGLE,
            mitre: MAX_MITER,
            lap_percent: 50.0,
        }
    }
}

impl CornerLimits {
    pub const STANDARD_ANGLE: f64 = 45.0;
    /// The limits of [`CornerLimits::mitre`].
    pub const MITRES: std::ops::RangeInclusive<f64> = 1.0..=5.0;

    pub fn is_standard(&self) -> bool {
        *self == CornerLimits::default()
    }

    /// The cosine of the turn from which a corner is a corner.
    pub fn corner_cos(&self) -> f64 {
        if self.angle_deg == CornerLimits::STANDARD_ANGLE || !self.angle_deg.is_finite() {
            return CAP_COS;
        }
        emb_geom::math::sin_cos_deg(self.angle_deg.clamp(5.0, 175.0)).1
    }

    /// The longest mitre, in half widths.
    fn longest_mitre(&self) -> f64 {
        if self.mitre.is_finite() {
            self.mitre.clamp(*Self::MITRES.start(), *Self::MITRES.end())
        } else {
            MAX_MITER
        }
    }

    /// How far a lapped column of `width` goes past the corner, mm.
    pub fn lap_mm(&self, width: f64) -> f64 {
        let part = if self.lap_percent.is_finite() {
            self.lap_percent.clamp(0.0, 200.0) / 100.0
        } else {
            0.5
        };
        width * part
    }
}

/// How a column of fixed width goes round a sharp corner of its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    /// The outer edge comes to a point (cut off when the corner is very sharp).
    #[default]
    Mitre,
    /// The outer edge is cut off straight.
    Cap,
    /// The column stops at the corner and a new column starts over it.
    Lap,
}

impl Corner {
    pub fn is_mitre(&self) -> bool {
        *self == Corner::Mitre
    }
}

impl LineBorder {
    /// The default of [`LineBorder::corner_turn`]: along the turn, the
    /// outside edge goes at most 1 + 1 / 1.5 times as far as the inside
    /// edge. With 1 the stitches crowd into the inside corner; from 2 they
    /// lean along most of a side (ADR 0192).
    pub const DEFAULT_TURN: f64 = 1.5;
    /// The largest [`LineBorder::corner_turn`].
    pub const MAX_TURN: f64 = 4.0;

    /// A border of `width_mm` with the column type `pattern` and its default spacing.
    pub fn new(width_mm: f64, pattern: ColumnPattern) -> LineBorder {
        LineBorder {
            width_mm,
            column: SatinParams::with_pattern(pattern),
            corner: Corner::Mitre,
            corner_turn: LineBorder::DEFAULT_TURN,
            limits: CornerLimits::default(),
        }
    }

    /// The rails of the column along `path` (one line of the border; a part
    /// between two corners with lap corners).
    pub fn geometry(&self, path: &Path) -> SatinGeometry {
        // A closed line with mitre corners (a border round a shape) has
        // rails at exactly half the width from it (ADR 0192).
        let band = (self.corner == Corner::Mitre)
            .then(|| SatinGeometry::closed_band(path, self.width_mm, self.corner_turn, &self.limits))
            .flatten();
        match band {
            Some(g) => g,
            None if self.corner == Corner::Cap => SatinGeometry::capped_with(path, self.width_mm, &self.limits),
            None if self.corner == Corner::Mitre => SatinGeometry::mitred_with(path, self.width_mm, &self.limits),
            None => SatinGeometry::from_centerline(path, self.width_mm),
        }
    }

    fn default_turn() -> f64 {
        LineBorder::DEFAULT_TURN
    }

    fn is_default_turn(turn: &f64) -> bool {
        *turn == LineBorder::DEFAULT_TURN
    }
}

/// How the needle points of a running stitch are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStyle {
    /// Even stitches along the line.
    #[default]
    Run,
    /// Two half steps forward, one back, like a hand backstitch.
    Backstitch,
    /// A backstitch with the forward stitches a little to one side, like a hand stem stitch.
    Stemstitch,
    /// The points of the path are the needle points (manual stitches).
    Manual,
    /// Triple stitches and single stitches in turn, so the line looks like
    /// a string of beads.
    Sculpture,
}

/// How many times, and in which order, the line is sewn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPass {
    #[default]
    Once,
    /// Forward, then back along the same line.
    Backtrack,
    /// Two times in the same direction (a closed line); an open line is backtracked.
    Repeat,
    /// All lines of the object sewn as a network: each line two times, and the
    /// object ends where it starts.
    Redwork,
    /// All lines of the object sewn as a network with the fewest lines sewn two times.
    Branch,
}

/// Parameters of a satin column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SatinParams {
    /// Distance between stitches, measured along the column.
    pub spacing_mm: f64,
    /// Extra width on each side.
    pub pull_compensation_mm: f64,
    /// Shorten every second stitch on the inside of tight curves.
    pub short_stitches: bool,
    pub underlay: Underlay,
    /// Stitches longer than this get needle points along them (auto split).
    /// A small value makes a turning fill.
    pub split_mm: f64,
    /// How the column is stitched. The settings above apply to the satin
    /// types; see each type for what `spacing_mm` sets.
    #[serde(skip_serializing_if = "ColumnPattern::is_satin")]
    pub pattern: ColumnPattern,
    /// Liquid effect: the stitch angle changes evenly along the column, also
    /// where the stitch angle lines change it sharply.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub liquid: bool,
    /// The motif of a motif column (the default motif if none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motif: Option<Motif>,
    /// The pattern of a program-split column (the default pattern if none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_pattern: Option<SplitPattern>,
    /// Auto jump: no splits; stitches longer than the machine allows go as
    /// jumps, so the thread lies long (for machines that cut long stitches).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_jump: bool,
    /// Fractional spacing: where across the column the spacing is measured
    /// (0: rail A, 0.5: the middle, 1: rail B).
    #[serde(default = "half", skip_serializing_if = "is_half")]
    pub spacing_at: f64,
    /// Auto spacing: narrow parts of the column get more open spacing, wide
    /// parts denser spacing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_spacing: bool,
    /// Accordion spacing: the spacing changes along the column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accordion: Option<Accordion>,
    /// The rows of a layer of a blend (P31, ADR 0327), in place of the
    /// accordion spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Box<RowShare>>,
    /// Jagged edge: needle points on the rails move in at random by up to
    /// this much (fur, grass); 0: off.
    #[serde(skip_serializing_if = "is_zero")]
    pub jagged_mm: f64,
    /// Another amount for the other side (rail B of a column, the far end
    /// of the rows of a fill; P31, ADR 0325). None: as `jagged_mm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jagged_b_mm: Option<f64>,
    /// Hand-stitch effect: needle points move at random by up to this much.
    #[serde(skip_serializing_if = "is_zero")]
    pub hand_mm: f64,
    /// The parts of the hand-stitch look with a value of their own (P31,
    /// ADR 0325).
    #[serde(default, skip_serializing_if = "hand_is_default")]
    pub hand_look: Box<HandLook>,
    /// Pull compensation as a percent of the width, on each side, added to
    /// `pull_compensation_mm`.
    #[serde(skip_serializing_if = "is_zero")]
    pub pull_percent: f64,
    /// Pull compensation of rail B, if it is not the same as rail A.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_b_mm: Option<f64>,
    /// Omit the last stitch of the cover, so the column ends on the other
    /// rail (a smoother join with a column that starts there).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub omit_last: bool,
    /// Puff (3D foam, P11 Milestone 7): the column sews over foam. Its
    /// underlay has no rows across the column (they would press the foam
    /// flat), stitches go over each end to cut the foam there, and the
    /// machine stops before it to put the foam on (ADR 0050).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub puff: bool,
    /// Lean (P22 Milestone 4, ADR 0171): the angle of the top stitches from
    /// square across the column, in degrees (0: square; positive: the end on
    /// rail B is farther along the column). The underlay does not lean.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lean_deg: f64,
    /// A band of the width of the column, for more than one thread across
    /// a column (P22 Milestone 4): the column sews only its band. `None`:
    /// all of the width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<ColumnBand>,
    /// The table of **Auto spacing** (P25 Milestone 4, ADR 0260): the
    /// spacing at widths of the column. With no table, the standard one
    /// ([`SatinParams::standard_table`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spacing_table: Vec<DensityStep>,
    /// The spacing of the satin stitches in percent of `spacing_mm`, for a
    /// thinner or a thicker thread.
    #[serde(skip_serializing_if = "is_hundred")]
    pub thread_percent: f64,
    /// How many times each top stitch sews: 1, 3, 5 ... (as a bean stitch).
    #[serde(skip_serializing_if = "is_one")]
    pub repeats: u32,
    /// Short stitches: the needle points of a side that are nearer than
    /// this are crowded; 0: the standard distance (0.25 mm).
    #[serde(skip_serializing_if = "is_zero")]
    pub short_distance_mm: f64,
    /// Short stitches: how much shorter they are, in percent of the width;
    /// 0: the standard (15 %).
    #[serde(skip_serializing_if = "is_zero")]
    pub short_percent: f64,
    /// Carving stamps (P31 Milestone 3, ADR 0322): the stitches get needle
    /// points where they cross the lines of the stamps. For the types of
    /// [`ColumnPattern::takes_stamps`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<StampPlacement>,
}

impl SatinParams {
    /// These settings for another column, whose settings are `own`: its
    /// stamps are places in the design, so they stay, and the rows of a
    /// blend are of its layers.
    #[must_use]
    pub fn for_another(&self, own: &SatinParams) -> SatinParams {
        SatinParams {
            stamps: own.stamps.clone(),
            share: own.share.clone(),
            ..self.clone()
        }
    }
}

/// One line of the table of **Auto spacing**: at this width of the column,
/// the spacing is this many percent of the spacing of the column.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DensityStep {
    pub width_mm: f64,
    pub percent: f64,
}

/// The largest lean of satin stitches, degrees.
pub const MAX_LEAN_DEG: f64 = 45.0;

/// One band of the width of a satin column (P22 Milestone 4, ADR 0171): a
/// group of columns with the same rails, each with its band and thread,
/// gives more than one thread across the column (as the tartan and the
/// gradient fills, ADR 0047).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ColumnBand {
    /// The band, from rail A: 0 to `count - 1`.
    pub index: u32,
    pub count: u32,
    /// How far each band goes into the band next to it, mm.
    #[serde(default)]
    pub overlap_mm: f64,
}

impl ColumnBand {
    /// The part of a stitch across the column that the band sews, for a
    /// stitch of width `w`: from `lo` to `hi` (0 at rail A, 1 at rail B).
    pub(crate) fn fractions(&self, w: f64) -> (f64, f64) {
        let n = f64::from(self.count.max(1));
        let k = f64::from(self.index.min(self.count.max(1) - 1));
        let more = if w > 1e-9 {
            self.overlap_mm.max(0.0) / 2.0 / w
        } else {
            0.0
        };
        let lo = if k > 0.0 { k / n - more } else { 0.0 };
        let hi = if k + 1.0 < n { (k + 1.0) / n + more } else { 1.0 };
        (lo.clamp(0.0, 1.0), hi.clamp(0.0, 1.0))
    }

    /// The band has rail A (the first band) and rail B (the last band) of
    /// the column: pull compensation goes only out at these sides.
    pub(crate) fn outer_sides(&self) -> (bool, bool) {
        (self.index == 0, self.index + 1 >= self.count)
    }

    /// The band sews the underlay of the whole column: the first band does,
    /// the others have none.
    pub fn sews_underlay(&self) -> bool {
        self.index == 0
    }
}

/// The satin spacing of puff columns, in mm: dense, so the foam does not show.
pub const PUFF_SPACING_MM: f64 = 0.25;

fn is_hundred(v: &f64) -> bool {
    *v == 100.0
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

fn is_half(v: &f64) -> bool {
    *v == 0.5
}

/// Accordion spacing: the spacing as a factor (1: the set spacing, larger:
/// more open) at points from the start (0) to the end (1), straight in
/// between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accordion {
    pub points: Vec<(f64, f64)>,
}

impl Accordion {
    /// The preset profiles, with their names.
    pub fn presets() -> Vec<(&'static str, Accordion)> {
        let a = |pts: &[(f64, f64)]| Accordion { points: pts.to_vec() };
        vec![
            ("Fade out", a(&[(0.0, 1.0), (1.0, 6.0)])),
            ("Fade in", a(&[(0.0, 6.0), (1.0, 1.0)])),
            ("Dense middle", a(&[(0.0, 6.0), (0.5, 1.0), (1.0, 6.0)])),
            ("Dense ends", a(&[(0.0, 1.0), (0.5, 6.0), (1.0, 1.0)])),
            (
                "Steps",
                a(&[
                    (0.0, 1.0),
                    (0.33, 1.0),
                    (0.34, 3.0),
                    (0.66, 3.0),
                    (0.67, 6.0),
                    (1.0, 6.0),
                ]),
            ),
        ]
    }

    /// The spacing factor at `t` (0 to 1), at least 1.
    pub fn factor(&self, t: f64) -> f64 {
        let pts = &self.points;
        let f = match pts.len() {
            0 => 1.0,
            1 => pts[0].1,
            _ => {
                let i = pts.partition_point(|p| p.0 <= t).clamp(1, pts.len() - 1);
                let (a, b) = (pts[i - 1], pts[i]);
                if b.0 > a.0 {
                    a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
                } else {
                    b.1
                }
            }
        };
        f.max(1.0)
    }

    /// The part of the profile from `from` to `to` (0 to 1; the other way
    /// round if `to` is the smaller one).
    pub fn part(&self, from: f64, to: f64) -> Accordion {
        let (lo, hi) = (from.min(to), from.max(to));
        let mut points = vec![(0.0, self.factor(from))];
        let mut inner: Vec<(f64, f64)> = (self.points.iter())
            .filter(|q| q.0 > lo && q.0 < hi)
            .map(|q| ((q.0 - from) / (to - from), q.1))
            .collect();
        if to < from {
            inner.reverse();
        }
        points.extend(inner);
        points.push((1.0, self.factor(to)));
        Accordion { points }
    }
}

/// The stitch type of a column (a satin column, or a line with a border).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ColumnPattern {
    /// Zigzag from rail to rail; `spacing_mm` is the distance between
    /// needle points on one side.
    #[default]
    Satin,
    /// Open satin: zigzag at the spacing, with no short stitches and no splits.
    Zigzag,
    /// Blanket stitch: a run along rail A, and a stitch across to rail B
    /// and back each `spacing_mm`.
    EStitch,
    /// Satin over lower satin layers, for a raised look. `layers` counts
    /// all layers, the top one too.
    Raised { layers: u32 },
    /// Rows across the column, each split into stitches of `stitch_mm` in
    /// a staggered pattern. `spacing_mm` is the distance of two rows.
    Tatami { stitch_mm: f64 },
    /// Square teeth: a stitch across, a step of `spacing_mm` along the
    /// rail, a stitch back, a step along the other rail.
    Square,
    /// Overlapping loops across the column, like a coiled spring seen from
    /// above. Each loop moves on by `spacing_mm`.
    Coil,
    /// Running lines along the column that follow its shape, about
    /// `spacing_mm` apart where the column has its mean width.
    Contour { stitch_mm: f64 },
    /// String: slanted stitches from rail A to rail B, each `chord_mm`
    /// farther on, which overlap like twisted string.
    String { chord_mm: f64 },
    /// The motif of `SatinParams::motif` repeated along the column, as high
    /// as the column is wide; each repeat is `aspect` times as long as high.
    Motif { aspect: f64 },
    /// Rows across the column split where the program-split pattern of
    /// `SatinParams::split_pattern` puts needle points; the pattern bends
    /// with the column (flexi split). `scale` sizes the pattern tile.
    ProgramSplit { scale: f64 },
}

impl ColumnPattern {
    /// All column types, in menu order, with their default settings.
    pub const ALL: [ColumnPattern; 11] = [
        ColumnPattern::Satin,
        ColumnPattern::Zigzag,
        ColumnPattern::EStitch,
        ColumnPattern::Raised { layers: 2 },
        ColumnPattern::Tatami { stitch_mm: 3.5 },
        ColumnPattern::Square,
        ColumnPattern::Coil,
        ColumnPattern::Contour { stitch_mm: 2.0 },
        ColumnPattern::String { chord_mm: 4.0 },
        ColumnPattern::Motif { aspect: 1.0 },
        ColumnPattern::ProgramSplit { scale: 1.0 },
    ];

    pub fn is_satin(&self) -> bool {
        *self == ColumnPattern::Satin
    }

    /// The types with satin stitches on top: they have a spacing for the
    /// thread and short stitches ([`SatinParams::thread_percent`],
    /// [`SatinParams::short_stitches`]).
    pub fn has_satin_top(&self) -> bool {
        matches!(self, ColumnPattern::Satin | ColumnPattern::Raised { .. })
    }

    pub fn name(&self) -> &'static str {
        match self {
            ColumnPattern::Satin => "Satin",
            ColumnPattern::Zigzag => "Zigzag",
            ColumnPattern::EStitch => "E stitch",
            ColumnPattern::Raised { .. } => "Raised satin",
            ColumnPattern::Tatami { .. } => "Tatami",
            ColumnPattern::Square => "Square",
            ColumnPattern::Coil => "Coil",
            ColumnPattern::Contour { .. } => "Contour",
            ColumnPattern::String { .. } => "String",
            ColumnPattern::Motif { .. } => "Motif column",
            ColumnPattern::ProgramSplit { .. } => "Program split",
        }
    }

    /// The same type, without its settings (for menus).
    pub fn same_type(&self, o: &ColumnPattern) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }

    /// A good `spacing_mm` for this type.
    pub fn default_spacing_mm(&self) -> f64 {
        match self {
            ColumnPattern::Satin => 0.4,
            ColumnPattern::Contour { .. } => 0.6,
            ColumnPattern::Raised { .. } => 0.5,
            ColumnPattern::Tatami { .. } => 0.8,
            ColumnPattern::Zigzag | ColumnPattern::Square => 1.5,
            ColumnPattern::EStitch => 2.0,
            ColumnPattern::Coil => 1.2,
            ColumnPattern::String { .. } => 0.8,
            ColumnPattern::Motif { .. } => 2.0,
            ColumnPattern::ProgramSplit { .. } => 0.4,
        }
    }

    /// Types whose stitches go from side to side, so that a stamp shows.
    pub fn takes_stamps(&self) -> bool {
        self.is_satin()
            || matches!(
                self,
                ColumnPattern::Raised { .. } | ColumnPattern::Tatami { .. } | ColumnPattern::ProgramSplit { .. }
            )
    }

    /// Open types: no underlay by default (it would show).
    pub fn is_open(&self) -> bool {
        matches!(
            self,
            ColumnPattern::Zigzag
                | ColumnPattern::EStitch
                | ColumnPattern::Square
                | ColumnPattern::Coil
                | ColumnPattern::Contour { .. }
                | ColumnPattern::String { .. }
                | ColumnPattern::Motif { .. }
        )
    }
}

/// Auto split length of a normal satin column.
pub const SATIN_SPLIT_MM: f64 = 7.0;

impl Default for SatinParams {
    fn default() -> Self {
        Self {
            spacing_mm: 0.4,
            pull_compensation_mm: 0.2,
            short_stitches: true,
            underlay: Underlay::Auto,
            split_mm: SATIN_SPLIT_MM,
            pattern: ColumnPattern::Satin,
            liquid: false,
            motif: None,
            split_pattern: None,
            auto_jump: false,
            spacing_at: 0.5,
            auto_spacing: false,
            accordion: None,
            share: None,
            jagged_mm: 0.0,
            jagged_b_mm: None,
            hand_mm: 0.0,
            hand_look: Box::default(),
            pull_percent: 0.0,
            pull_b_mm: None,
            omit_last: false,
            puff: false,
            lean_deg: 0.0,
            band: None,
            spacing_table: Vec::new(),
            thread_percent: 100.0,
            repeats: 1,
            short_distance_mm: 0.0,
            short_percent: 0.0,
            stamps: Vec::new(),
        }
    }
}

impl SatinParams {
    /// The most lines of [`SatinParams::spacing_table`] that count.
    pub const MAX_TABLE: usize = 16;

    /// The table of **Auto spacing** with no setting: more open where the
    /// column is narrow, denser where it is wide.
    pub fn standard_table() -> Vec<DensityStep> {
        [(0.0, 130.0), (3.0, 100.0), (5.0, 80.0)]
            .map(|(width_mm, percent)| DensityStep { width_mm, percent })
            .to_vec()
    }

    /// The jagged edge of rail A and of rail B, mm.
    pub fn jagged_sides(&self) -> (f64, f64) {
        (self.jagged_mm, self.jagged_b_mm.unwrap_or(self.jagged_mm))
    }

    /// The band of the column, if the column is one of two or more bands
    /// (a band of one is the whole column).
    pub fn active_band(&self) -> Option<ColumnBand> {
        self.band.filter(|b| b.count > 1)
    }

    /// The settings of the column of the band `band` (P22 Milestone 4,
    /// ADR 0171): pull compensation only out at the sides of the column
    /// (the first band at rail A, the last band at rail B), and no pull in
    /// percent (it is a part of the width of the whole column).
    pub fn banded(&self, band: &ColumnBand) -> SatinParams {
        let (out_a, out_b) = band.outer_sides();
        SatinParams {
            pull_compensation_mm: if out_a { self.pull_compensation_mm } else { 0.0 },
            pull_b_mm: Some(if out_b {
                self.pull_b_mm.unwrap_or(self.pull_compensation_mm)
            } else {
                0.0
            }),
            pull_percent: 0.0,
            ..self.clone()
        }
    }

    /// Default settings for the column type `pattern`. The open types
    /// (zigzag, E stitch, square, coil, contour) have no underlay.
    pub fn with_pattern(pattern: ColumnPattern) -> Self {
        let open = pattern.is_open();
        Self {
            spacing_mm: pattern.default_spacing_mm(),
            short_stitches: pattern.is_satin(),
            underlay: if open { Underlay::None } else { Underlay::Auto },
            pattern,
            ..Self::default()
        }
    }

    /// These settings with the column type `pattern`, and the spacing and
    /// the short stitches of that type. The pull compensation, the underlay
    /// and the other settings stay.
    pub fn with_type(&self, pattern: ColumnPattern) -> Self {
        Self {
            spacing_mm: pattern.default_spacing_mm(),
            short_stitches: pattern.is_satin(),
            pattern,
            ..self.clone()
        }
    }

    /// Settings for a turning fill ("complex turning"): rows 0.4 mm apart,
    /// split into tatami-like stitches of 3.5 mm.
    pub fn turning() -> Self {
        Self {
            spacing_mm: 0.8,
            short_stitches: false,
            split_mm: 3.5,
            ..Self::default()
        }
    }
}

/// Parameters of a tatami fill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FillParams {
    /// Distance between rows.
    pub spacing_mm: f64,
    /// Row direction in degrees. 0° is along +X; positive turns clockwise on screen.
    pub angle_deg: f64,
    pub stitch_length_mm: f64,
    /// Extra size at the ends of the rows.
    pub pull_compensation_mm: f64,
    pub underlay: Underlay,
    /// How the shape is filled. `spacing_mm` is the distance between the
    /// rows or lines of each type; the angle is used by tatami, contour and
    /// Florentine.
    #[serde(skip_serializing_if = "FillPattern::is_tatami")]
    pub pattern: FillPattern,
    /// Carving stamps pressed into the fill (tatami and program split).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<StampPlacement>,
    /// Trapunto: travel goes along the edge, not across the inside, so the
    /// inside can be padded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trapunto: bool,
    /// Accordion spacing: the row spacing changes across the rows (tatami
    /// rows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accordion: Option<Accordion>,
    /// The rows of a layer of a blend (P31, ADR 0327), in place of the
    /// accordion spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Box<RowShare>>,
    /// Jagged edge: row ends move in at random by up to this much; 0: off.
    #[serde(skip_serializing_if = "is_zero")]
    pub jagged_mm: f64,
    /// Another amount for the other side (rail B of a column, the far end
    /// of the rows of a fill; P31, ADR 0325). None: as `jagged_mm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jagged_b_mm: Option<f64>,
    /// Hand-stitch effect: needle points move at random by up to this much.
    #[serde(skip_serializing_if = "is_zero")]
    pub hand_mm: f64,
    /// The parts of the hand-stitch look with a value of their own (P31,
    /// ADR 0325).
    #[serde(default, skip_serializing_if = "hand_is_default")]
    pub hand_look: Box<HandLook>,
    /// A direction line for the column types (satin and the others): the
    /// stitches go at its angle to the line at each place, so they turn
    /// with the line. Without it, they go at `angle_deg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<DirectionLine>,
    /// Each section of the rows sews its underlay and then its rows (P25,
    /// ADR 0258); else the underlay of the whole shape sews first. For the
    /// fills with tatami rows ([`FillPattern::has_rows`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub underlay_by_section: bool,
    /// Where the needle points of a row are, from row to row (`None`: a
    /// quarter of the stitch length more each row). For
    /// [`FillPattern::has_row_offsets`] (ADR 0259).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_offsets: Option<RowOffsets>,
    /// How much the needle points in the rows move at random, 0 to 100 %.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub row_random_percent: f64,
    /// The ends of the rows ([`FillPattern::has_rows`]).
    #[serde(default, skip_serializing_if = "RowEnds::is_square")]
    pub row_ends: RowEnds,
    /// Pull compensation at the other end of the rows (the end that
    /// `angle_deg` points to); `None`: as `pull_compensation_mm`. This one
    /// and the next one: [`FillPattern::has_rows`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_b_mm: Option<f64>,
    /// More pull compensation at both ends, in percent of the length of the
    /// row (at most [`FillParams::MAX_PERCENT_PULL_MM`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pull_percent: f64,
    /// Column types: how much more the parts of the shape that sew one
    /// after the other overlap, mm (P25 Milestone 5, ADR 0261).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub section_overlap_mm: f64,
    /// How far from the edge the travel stitches go; 0: the standard
    /// (0.3 mm).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub travel_margin_mm: f64,
    /// The center, the size, the turn and the hole of the pattern, for the
    /// types that have them ([`FillPattern::layout_kind`]; P31 Milestone 1,
    /// ADR 0320).
    #[serde(default, skip_serializing_if = "PatternLayout::is_standard")]
    pub layout: PatternLayout,
    /// The stamps press into the satin of a column type and of a flexi split
    /// too (P31 Milestone 3, ADR 0322). Off in a design of before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stamps_on_satin: bool,
    /// The rows of a curved fill are one spacing apart in all of the shape
    /// (P31 Milestone 5, ADR 0324). For [`FillPattern::has_even_density`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub even_density: bool,
    /// The accordion spacing also sews on the curved types and on motif
    /// fills (P31, ADR 0327). A file of before can have a profile there that
    /// did nothing.
    ///
    /// In a fill of columns, the profile goes one time over the whole shape,
    /// not over each part that sews by itself (ADR 0329).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub curve_profile: bool,
    /// For a part of a fill (cut for a hooping or with the knife): the outline of the whole
    /// fill. The rows of a curved fill whose density changes are the rows of
    /// the whole, so the density goes on over the cut (ADR 0329). A part
    /// that goes out of it sews its own rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<std::sync::Arc<(Path, Vec<Path>)>>,
}

/// The offset of the needle points of each row of a fill, in percent of the
/// stitch length (ADR 0259).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RowOffsets {
    /// Each row moves on from the row before: by `forward_percent` after
    /// the even rows and by `back_percent` after the odd rows.
    Step { forward_percent: f64, back_percent: f64 },
    /// The offsets of the rows one after the other, again and again.
    List { offsets_percent: Vec<f64> },
}

impl RowOffsets {
    /// The most offsets of a list that sew.
    pub const MAX_LIST: usize = 64;

    /// The offset of row `k`, 0 to 1.
    pub fn phase(&self, k: i64) -> f64 {
        let percent = match self {
            RowOffsets::Step {
                forward_percent: f,
                back_percent: b,
            } => k.div_euclid(2) as f64 * (f + b) + if k.rem_euclid(2) == 1 { *f } else { 0.0 },
            RowOffsets::List { offsets_percent: l } => {
                let l = &l[..l.len().min(Self::MAX_LIST)];
                if l.is_empty() {
                    0.0
                } else {
                    l[k.rem_euclid(l.len() as i64) as usize]
                }
            }
        };
        let phase = (percent / 100.0).rem_euclid(1.0);
        // Rounding: 100 % is 0 %, not a hair less than one stitch.
        if phase.is_finite() && phase < 1.0 - 1e-9 {
            phase
        } else {
            0.0
        }
    }
}

impl RowOffsets {
    /// The offsets after a mirror (or a turn): with `rows`, the rows go the
    /// other way (row `k` is row `-k - 1`: a row is half a spacing from the
    /// middle); with `along`, the needle points in the rows go the other way.
    pub fn mirror(&mut self, rows: bool, along: bool) {
        let negative = |v: f64| {
            let n = (-v).rem_euclid(100.0);
            // Two mirrors give the same number again.
            let r = n.round();
            if (n - r).abs() < 1e-9 { r % 100.0 + 0.0 } else { n }
        };
        match self {
            RowOffsets::Step {
                forward_percent: f,
                back_percent: b,
            } => {
                // The step from an even row to the next one, seen from the
                // other side, is the step from the next one back to it.
                if rows != along {
                    (*f, *b) = (negative(*f), negative(*b));
                }
            }
            RowOffsets::List { offsets_percent: l } => {
                l.truncate(Self::MAX_LIST);
                if rows {
                    l.reverse();
                }
                if along {
                    l.iter_mut().for_each(|v| *v = negative(*v));
                }
            }
        }
    }
}

impl Default for RowOffsets {
    /// The offsets of a fill with no setting.
    fn default() -> Self {
        RowOffsets::Step {
            forward_percent: 25.0,
            back_percent: 25.0,
        }
    }
}

/// The ends of the rows of a fill (ADR 0259).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RowEnds {
    /// Each row ends on the edge: two needle points at each turn.
    #[default]
    Square,
    /// One needle point at each turn: the thread goes at a slant to the
    /// next row, with less thread at the edge.
    Slanted,
    /// Each second row ends `short_mm` before the edge, so the needle
    /// points at the edge are not one line of holes.
    Staggered { short_mm: f64 },
}

impl RowEnds {
    pub fn is_square(&self) -> bool {
        *self == RowEnds::Square
    }
}

/// A stitch direction line (beta tester request, 2026-10-24): the user
/// draws a line through a shape, and the stitches go across it at
/// `angle_deg` (90°: square to the line) at each place along it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectionLine {
    /// The line, in design coordinates.
    pub points: Vec<Point>,
    /// The angle of the stitches to the line, in degrees (0° to 180°).
    #[serde(default = "right_angle")]
    pub angle_deg: f64,
    /// The stitch angle of the parts of the shape that the line does not
    /// reach, in degrees (as `FillParams::angle_deg`). `None`: the angle to
    /// the line from its first to its last point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_angle_deg: Option<f64>,
}

impl DirectionLine {
    /// The place of `p` along the line (the point of the line nearest to
    /// it), in mm from the start. The line goes straight on at its ends.
    pub fn place(&self, p: Point) -> f64 {
        let last = self.points.len().saturating_sub(2);
        let mut best = (f64::INFINITY, 0.0);
        let mut done = 0.0;
        for (i, w) in self.points.windows(2).enumerate() {
            let d = w[1] - w[0];
            let len = d.length();
            if len < 1e-9 {
                continue;
            }
            let mut u = (p - w[0]).dot(d) / len;
            if i > 0 {
                u = u.max(0.0);
            }
            if i < last {
                u = u.min(len);
            }
            let away = p.distance(w[0] + d * (u / len));
            if away < best.0 - 1e-9 {
                best = (away, done + u);
            }
            done += len;
        }
        best.1
    }
}

impl Default for FillParams {
    fn default() -> Self {
        Self {
            spacing_mm: 0.4,
            angle_deg: 45.0,
            stitch_length_mm: 3.5,
            pull_compensation_mm: 0.0,
            underlay: Underlay::Auto,
            pattern: FillPattern::Tatami,
            stamps: Vec::new(),
            trapunto: false,
            accordion: None,
            share: None,
            jagged_mm: 0.0,
            jagged_b_mm: None,
            hand_mm: 0.0,
            hand_look: Box::default(),
            direction: None,
            underlay_by_section: false,
            row_offsets: None,
            row_random_percent: 0.0,
            row_ends: RowEnds::Square,
            pull_b_mm: None,
            pull_percent: 0.0,
            section_overlap_mm: 0.0,
            travel_margin_mm: 0.0,
            layout: PatternLayout::default(),
            stamps_on_satin: false,
            even_density: false,
            curve_profile: false,
            whole: None,
        }
    }
}

impl RunningParams {
    /// These settings for another line, whose settings are `own`: its stamps
    /// and the target of its ripple are places in the design, so they stay.
    #[must_use]
    pub fn for_another(&self, own: &RunningParams) -> RunningParams {
        let mut p = self.clone();
        if let Some(b) = &mut p.border {
            let own = own.border.as_ref().map(|b| b.column.clone()).unwrap_or_default();
            b.column = b.column.for_another(&own);
        }
        if let Some(r) = &mut p.ripple {
            r.target = own.ripple.as_ref().and_then(|r| r.target);
        }
        p
    }

    /// The line has stitches that [`RunningParams::curve_gap_mm`] makes
    /// shorter on curves: the plain runs, the networks and the ripples. The
    /// needle points of a manual line are its own points (ADR 0257).
    pub fn has_curve_gap(&self) -> bool {
        if self.cording {
            return false;
        }
        self.ripple.is_some()
            || self.motif.is_none()
                && self.border.is_none()
                && (self.style != RunStyle::Manual || matches!(self.pass, RunPass::Redwork | RunPass::Branch))
    }

    /// [`RunningParams::stitch_length_mm`] changes the stitches: not those
    /// of a manual line, of a sculpture run with its own pattern or of a
    /// line with a width.
    pub fn has_stitch_length(&self) -> bool {
        if self.cording || self.ripple.is_none() && self.motif.is_some() {
            return true;
        }
        let network = self.ripple.is_none() && matches!(self.pass, RunPass::Redwork | RunPass::Branch);
        self.border.is_none()
            && (network
                || match self.style {
                    RunStyle::Manual => self.ripple.is_some(),
                    RunStyle::Sculpture => self.sculpt.is_none(),
                    _ => true,
                })
    }
}

impl FillParams {
    /// The jagged edge of the two ends of the rows, mm.
    pub fn jagged_sides(&self) -> (f64, f64) {
        (self.jagged_mm, self.jagged_b_mm.unwrap_or(self.jagged_mm))
    }

    /// `true` if the fill has settings of its own for the parts of a satin
    /// fill or for its travel (ADR 0261).
    pub fn has_part_settings(&self) -> bool {
        self.section_overlap_mm > 0.0
            || self.own_travel_margin().is_some()
            || self.direction.as_ref().is_some_and(|d| d.rest_angle_deg.is_some())
    }

    /// The distance of the travel from the edge with no own margin, mm.
    pub const TRAVEL_MARGIN_MM: f64 = 0.3;

    /// The own margin of the travel: `None` for 0 and for the standard one
    /// ([`FillParams::TRAVEL_MARGIN_MM`]), which sew the same.
    pub fn own_travel_margin(&self) -> Option<f64> {
        let m = self.travel_margin_mm;
        (m > 0.0 && (m - Self::TRAVEL_MARGIN_MM).abs() > 1e-9).then_some(m)
    }

    /// The most that [`FillParams::pull_percent`] gives at one end, mm: a
    /// long row does not pull more than this.
    pub const MAX_PERCENT_PULL_MM: f64 = 2.0;

    /// The sizes of a motif fill, for [`crate::MotifGrid`].
    pub fn motif_sizes(&self) -> Option<MotifSizes<'_>> {
        let FillPattern::Motif {
            length_mm,
            height_mm,
            stagger,
            gradient,
            globe,
            more,
            ..
        } = &self.pattern
        else {
            return None;
        };
        Some(MotifSizes {
            length_mm: *length_mm,
            height_mm: *height_mm,
            spacing_mm: self.spacing_mm,
            angle_deg: self.angle_deg,
            stagger: *stagger,
            gradient: *gradient,
            globe: *globe,
            more,
            center: self.layout.center,
        })
    }

    /// The stamps that sew.
    pub fn sewn_stamps(&self) -> &[StampPlacement] {
        if self.pattern.takes_stamps() || (self.stamps_on_satin && self.pattern.is_satin_for_stamps()) {
            &self.stamps
        } else {
            &[]
        }
    }

    /// Gives the fill the split pattern `p`: in place of the one that it
    /// has, or as a program split. The stitch length changes with it only if
    /// it is the standard one.
    pub fn set_split_pattern(&mut self, p: &SplitPattern) {
        let before = self.pattern.defaults().1;
        match &mut self.pattern {
            FillPattern::ProgramSplit { pattern, .. } | FillPattern::FlexiSplit { pattern, .. } => {
                *pattern = p.clone();
                if self.stitch_length_mm == before {
                    self.stitch_length_mm = self.pattern.defaults().1;
                }
            }
            _ => {
                *self = self.with_pattern(FillPattern::ProgramSplit {
                    pattern: p.clone(),
                    scale: 1.0,
                });
            }
        }
    }

    /// These settings for another fill, whose settings are `own`: its stamps,
    /// its direction line and the center of its pattern are places in the
    /// design, so they stay.
    #[must_use]
    pub fn for_another(&self, own: &FillParams) -> FillParams {
        let mut p = FillParams {
            stamps: own.stamps.clone(),
            direction: own.direction.clone(),
            share: own.share.clone(),
            whole: own.whole.clone(),
            ..self.clone()
        };
        p.layout.center = None;
        p.set_center(own.center());
        p
    }

    /// Default settings for the fill type `pattern`, with the angle and the
    /// underlay of `self`. The open types have no underlay, because it
    /// would show between their lines.
    pub fn with_pattern(&self, pattern: FillPattern) -> Self {
        let (spacing_mm, stitch_length_mm) = pattern.defaults();
        let keeps_pull = matches!(
            pattern,
            FillPattern::Tatami
                | FillPattern::Florentine { .. }
                | FillPattern::Square
                | FillPattern::DoubleSquare { .. }
                | FillPattern::ProgramSplit { .. }
                | FillPattern::FlexiSplit { .. }
                | FillPattern::UserSplit { .. }
                | FillPattern::Tartan { .. }
                | FillPattern::Gradient { .. }
        ) || matches!(&pattern, FillPattern::Columns { column } if !column.is_open());
        let stamps_on_satin = pattern.is_satin_for_stamps() && !self.stamps.is_empty();
        // A profile that sews goes on with the new type.
        let profile = self.curve_profile || self.active_accordion().is_some();
        let new = Self {
            spacing_mm,
            stitch_length_mm,
            angle_deg: self.angle_deg,
            pull_compensation_mm: if keeps_pull { self.pull_compensation_mm } else { 0.0 },
            // A gradient alone leaves rows out, so its underlay would show
            // (the first fill of a gradient of several colors gets it back).
            underlay: if pattern.is_open() || matches!(pattern, FillPattern::Gradient { .. }) {
                Underlay::None
            } else {
                self.underlay.clone()
            },
            stamps: if pattern.takes_stamps() || stamps_on_satin {
                self.stamps.clone()
            } else {
                Vec::new()
            },
            // The direction line is for the column types only.
            direction: if matches!(pattern, FillPattern::Columns { .. } | FillPattern::FlexiSplit { .. }) {
                self.direction.clone()
            } else {
                None
            },
            pattern,
            trapunto: self.trapunto,
            accordion: self.accordion.clone(),
            share: self.share.clone(),
            curve_profile: false,
            whole: self.whole.clone(),
            jagged_mm: self.jagged_mm,
            jagged_b_mm: self.jagged_b_mm,
            hand_mm: self.hand_mm,
            hand_look: self.hand_look.clone(),
            underlay_by_section: self.underlay_by_section,
            row_offsets: self.row_offsets.clone(),
            row_random_percent: self.row_random_percent,
            row_ends: self.row_ends,
            pull_b_mm: self.pull_b_mm.filter(|_| keeps_pull),
            pull_percent: if keeps_pull { self.pull_percent } else { 0.0 },
            section_overlap_mm: self.section_overlap_mm,
            travel_margin_mm: self.travel_margin_mm,
            layout: self.layout,
            stamps_on_satin,
            even_density: self.even_density,
        };
        let curve_profile = profile && new.accordion.is_some() && new.needs_curve_profile();
        Self { curve_profile, ..new }
    }
}

/// The legs of a cross stitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossStyle {
    /// Two diagonal legs: X.
    #[default]
    Full,
    /// One diagonal leg: /.
    Diagonal,
    /// A level and an upright leg: +.
    Upright,
}

/// The stitch type of a fill.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FillPattern {
    /// Straight rows at the fill angle, split into stitches in a pattern.
    #[default]
    Tatami,
    /// Stitches across the shape at the fill angle, as on a column of this
    /// type (satin, zigzag, E stitch, raised satin, coil). The two sides of
    /// the column are the two halves of the outline. `stitch_length_mm` is
    /// the split length of satin.
    Columns { column: ColumnPattern },
    /// Straight rows at the fill angle with the needle points in line, so the
    /// rows make a grid of even stitches.
    Square,
    /// Two layers of square stitching; the second turned by `angle_deg`.
    DoubleSquare {
        #[serde(default = "right_angle")]
        angle_deg: f64,
    },
    /// Lines that follow the shape from one end to the other, along the fill
    /// angle: each line keeps a fraction of the way from one side to the other.
    Contour,
    /// Rings inside the edge, one row apart, from the edge to the middle.
    Offset,
    /// One line that turns from the edge to the middle, one row apart.
    Spiral,
    /// Rings of coil loops from the edge to the middle; `spacing_mm` is the
    /// width of each ring.
    IslandCoil,
    /// Lines from a center point to the edge. `center` is in design
    /// coordinates; with none, the middle of the shape.
    Radial {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        center: Option<Point>,
    },
    /// An open double spiral: to the middle, then back out between the rows.
    /// It never crosses itself and ends near its start.
    Maze,
    /// Rows that bend like the guide line (design coordinates). With no
    /// guide, the rows are straight (as tatami).
    Florentine {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        guide: Vec<Point>,
    },
    /// String art: straight lines from each point of the edge to a point a
    /// third of the way round, which overlap in curves. `spacing_mm` is the
    /// distance of the points on the edge.
    String,
    /// Crosses on a grid of `cell_mm` squares. The grid starts at the design
    /// origin, so crosses of all objects line up. Each leg is sewn `passes`
    /// times (1 or 3).
    CrossStitch {
        cell_mm: f64,
        #[serde(default)]
        style: CrossStyle,
        #[serde(default = "one")]
        passes: u32,
    },
    /// A meandering line that fills the shape and never crosses itself;
    /// `spacing_mm` is the distance of its rows. `style` is run, backstitch
    /// or stem stitch.
    Stipple {
        #[serde(default)]
        style: RunStyle,
    },
    /// Rows of motifs at the fill angle: each repeat `length_mm` long and
    /// `height_mm` high, rows `spacing_mm` apart, every second row moved on
    /// by `stagger` of a repeat. `gradient` is the size of the last row
    /// against the first (1: all the same); `globe` bends the rows like a
    /// ball (3D warp).
    Motif {
        motif: Motif,
        length_mm: f64,
        height_mm: f64,
        #[serde(default = "half")]
        stagger: f64,
        #[serde(default = "one_f")]
        gradient: f64,
        #[serde(default)]
        globe: bool,
        /// More settings (P31 Milestone 4).
        #[serde(default, skip_serializing_if = "MotifMore::is_standard")]
        more: MotifMore,
    },
    /// Tatami rows with the needle points where the program-split pattern
    /// puts them, so they make a picture. `scale` sizes the pattern tile.
    ProgramSplit {
        #[serde(default)]
        pattern: SplitPattern,
        #[serde(default = "one_f")]
        scale: f64,
    },
    /// A program-split pattern that bends with the shape: stitches across
    /// the shape at the fill angle, as a column between the two halves of
    /// the outline, split by the pattern.
    FlexiSplit {
        #[serde(default)]
        pattern: SplitPattern,
        #[serde(default = "one_f")]
        scale: f64,
    },
    /// Rows at the fill angle with the needle points where they cross the
    /// split lines (design coordinates); longer stitches get needle points
    /// at the stitch length.
    UserSplit {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lines: Vec<Vec<Point>>,
    },
    /// A light fill under the design that holds down the pile of towels and
    /// fur: `layers` (1 or 2) of open rows, the second turned by `angle_deg`.
    Laydown {
        #[serde(default = "one")]
        layers: u32,
        #[serde(default = "right_angle")]
        angle_deg: f64,
    },
    /// Tartan (P11 Milestone 4, ADR 0047): tatami rows in the stripes of
    /// the sett color `color`, at the fill angle (the warp) and square to
    /// it (the weft), each direction `spacing_mm` apart. The sett is
    /// centered on the middle of the shape. A full tartan is a group of
    /// fills with the same sett, one for each color.
    Tartan {
        #[serde(default)]
        sett: crate::tartan::Sett,
        #[serde(default)]
        color: u32,
    },
    /// Linear gradient: tatami rows at the fill angle, each row of one color
    /// of the gradient. `stops` are the places of the colors across the
    /// rows (0 at the start, 1 at the end of `line`; with no line, from
    /// one side of the shape to the other). Between two stops, more and
    /// more rows go to the second color, so the colors mix and the density
    /// stays the same. The object sews the rows of color `color`; a full
    /// gradient is a group of fills, one for each color (ADR 0047).
    Gradient {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<(Point, Point)>,
        #[serde(default = "zero_one")]
        stops: Vec<f64>,
        #[serde(default)]
        color: u32,
    },
    /// Meander: one line along the edges of a tile pattern, `spacing_mm`
    /// from one corner of a tile to the next, that fills the shape and never
    /// crosses itself. The pattern turns with the fill angle.
    Meander {
        #[serde(default)]
        tile: MeanderTile,
    },
    /// Circular: rings round a center point (design coordinates; with
    /// none, the middle of the shape), `spacing_mm` apart. Where the rings
    /// are whole, they are one spiral.
    Circular {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        center: Option<Point>,
    },
    /// Guided: rows that follow guide lines (design coordinates). Between
    /// two guide lines the rows change from the shape of one to the shape
    /// of the other; past the outer guide lines the rows are copies of
    /// them. With no guide, the rows are straight at the fill angle.
    Guided {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        guides: Vec<Vec<Point>>,
    },
    /// Lace mesh (P11 Milestone 5): the net of free-standing lace. Open
    /// rows `spacing_mm` apart at the fill angle, and a second layer turned
    /// by `angle_deg`. Each row goes there and back on the same needle
    /// points, so it is two threads that lock where the rows cross.
    Mesh {
        #[serde(default = "right_angle")]
        angle_deg: f64,
    },
}

/// The tile pattern of a meander fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeanderTile {
    /// Squares: a line of square turns.
    #[default]
    Square,
    /// Triangles: a line of sharp turns.
    Triangle,
    /// Hexagons, as a honeycomb: a line of wide turns.
    Hexagon,
}

impl MeanderTile {
    pub const ALL: [MeanderTile; 3] = [MeanderTile::Square, MeanderTile::Triangle, MeanderTile::Hexagon];

    pub fn name(self) -> &'static str {
        match self {
            MeanderTile::Square => "Squares",
            MeanderTile::Triangle => "Triangles",
            MeanderTile::Hexagon => "Hexagons",
        }
    }
}

fn zero_one() -> Vec<f64> {
    vec![0.0, 1.0]
}

fn right_angle() -> f64 {
    90.0
}

fn one() -> u32 {
    1
}

fn one_f() -> f64 {
    1.0
}

fn half() -> f64 {
    0.5
}

impl FillPattern {
    /// All fill types, in menu order, with their default settings.
    pub fn all() -> Vec<FillPattern> {
        let mut v = vec![FillPattern::Tatami];
        v.extend(
            [
                ColumnPattern::Satin,
                ColumnPattern::Zigzag,
                ColumnPattern::EStitch,
                ColumnPattern::Raised { layers: 2 },
                ColumnPattern::Coil,
            ]
            .map(|column| FillPattern::Columns { column }),
        );
        v.extend([
            FillPattern::Square,
            FillPattern::DoubleSquare { angle_deg: 90.0 },
            FillPattern::Contour,
            FillPattern::Offset,
            FillPattern::Spiral,
            FillPattern::IslandCoil,
            FillPattern::Radial { center: None },
            FillPattern::Maze,
            FillPattern::Florentine { guide: Vec::new() },
            FillPattern::String,
            FillPattern::CrossStitch {
                cell_mm: 2.5,
                style: CrossStyle::Full,
                passes: 1,
            },
            FillPattern::Stipple { style: RunStyle::Run },
            FillPattern::Motif {
                motif: Motif::default(),
                length_mm: 6.0,
                height_mm: 4.0,
                stagger: 0.5,
                gradient: 1.0,
                globe: false,
                more: MotifMore::default(),
            },
            FillPattern::ProgramSplit {
                pattern: SplitPattern::default(),
                scale: 1.0,
            },
            FillPattern::FlexiSplit {
                pattern: SplitPattern::default(),
                scale: 1.0,
            },
            FillPattern::UserSplit { lines: Vec::new() },
            FillPattern::Laydown {
                layers: 1,
                angle_deg: 90.0,
            },
            FillPattern::Tartan {
                sett: crate::tartan::Sett::default(),
                color: 0,
            },
            FillPattern::Gradient {
                line: None,
                stops: zero_one(),
                color: 0,
            },
            FillPattern::Meander {
                tile: MeanderTile::Square,
            },
            FillPattern::Circular { center: None },
            FillPattern::Guided { guides: Vec::new() },
            FillPattern::Mesh { angle_deg: 90.0 },
        ]);
        v
    }

    /// Fill types that carving stamps can be pressed into (rows of tatami).
    /// (See [`FillParams::sewn_stamps`] for the types of satin.)
    pub fn takes_stamps(&self) -> bool {
        matches!(self, FillPattern::Tatami | FillPattern::ProgramSplit { .. })
    }

    /// Curved types whose rows come closer together at some places, so they
    /// can have even density instead.
    pub fn has_even_density(&self) -> bool {
        matches!(
            self,
            FillPattern::Contour
                | FillPattern::Radial { .. }
                | FillPattern::Guided { .. }
                | FillPattern::Florentine { .. }
        )
    }

    /// Types that sew as satin across the shape, with
    /// [`FillParams::stamps_on_satin`].
    pub fn is_satin_for_stamps(&self) -> bool {
        match self {
            FillPattern::Columns { column } => column.takes_stamps(),
            FillPattern::FlexiSplit { .. } => true,
            _ => false,
        }
    }

    /// Fill types of straight tatami rows in sections: tatami, program
    /// split, user split and gradient.
    pub fn has_rows(&self) -> bool {
        matches!(
            self,
            FillPattern::Tatami
                | FillPattern::ProgramSplit { .. }
                | FillPattern::UserSplit { .. }
                | FillPattern::Gradient { .. }
        )
    }

    /// Fill types whose needle points are on the grid of the rows: tatami and
    /// gradient (a split has a pattern of its own).
    pub fn has_row_offsets(&self) -> bool {
        matches!(self, FillPattern::Tatami | FillPattern::Gradient { .. })
    }

    pub fn is_tatami(&self) -> bool {
        *self == FillPattern::Tatami
    }

    /// Open types: the fabric shows between the lines, so they have no underlay.
    pub fn is_open(&self) -> bool {
        match self {
            FillPattern::Columns { column } => column.is_open(),
            FillPattern::IslandCoil
            | FillPattern::Maze
            | FillPattern::String
            | FillPattern::CrossStitch { .. }
            | FillPattern::Stipple { .. }
            | FillPattern::Motif { .. }
            | FillPattern::Laydown { .. }
            | FillPattern::Meander { .. }
            | FillPattern::Mesh { .. } => true,
            _ => false,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            FillPattern::Tatami => "Tatami",
            FillPattern::Columns { column } => column.name(),
            FillPattern::Square => "Square",
            FillPattern::DoubleSquare { .. } => "Double square",
            FillPattern::Contour => "Contour",
            FillPattern::Offset => "Offset",
            FillPattern::Spiral => "Spiral",
            FillPattern::IslandCoil => "Island coil",
            FillPattern::Radial { .. } => "Radial",
            FillPattern::Maze => "Maze",
            FillPattern::Florentine { .. } => "Florentine",
            FillPattern::String => "String",
            FillPattern::CrossStitch { .. } => "Cross stitch",
            FillPattern::Stipple { .. } => "Stipple",
            FillPattern::Motif { .. } => "Motif fill",
            FillPattern::ProgramSplit { .. } => "Program split",
            FillPattern::FlexiSplit { .. } => "Flexi split",
            FillPattern::UserSplit { .. } => "User split",
            FillPattern::Laydown { .. } => "Laydown",
            FillPattern::Tartan { .. } => "Tartan",
            FillPattern::Gradient { .. } => "Gradient",
            FillPattern::Meander { .. } => "Meander",
            FillPattern::Circular { .. } => "Circular",
            FillPattern::Guided { .. } => "Guided",
            FillPattern::Mesh { .. } => "Lace mesh",
        }
    }

    /// The same type, without its settings (for menus). The column fills
    /// are a type for each column type.
    pub fn same_type(&self, o: &FillPattern) -> bool {
        match (self, o) {
            (FillPattern::Columns { column: a }, FillPattern::Columns { column: b }) => a.same_type(b),
            _ => std::mem::discriminant(self) == std::mem::discriminant(o),
        }
    }

    /// A good row spacing and stitch length for this type, in mm.
    pub fn defaults(&self) -> (f64, f64) {
        match self {
            FillPattern::Tatami | FillPattern::Florentine { .. } => (0.4, 3.5),
            FillPattern::Columns { column } => (column.default_spacing_mm(), SATIN_SPLIT_MM),
            FillPattern::Square => (0.5, 3.0),
            FillPattern::DoubleSquare { .. } => (1.0, 3.0),
            FillPattern::Contour | FillPattern::Offset | FillPattern::Spiral => (0.4, 2.5),
            FillPattern::Radial { .. } => (0.4, 3.0),
            FillPattern::IslandCoil => (2.0, 1.5),
            FillPattern::Maze => (1.5, 2.0),
            FillPattern::String => (1.5, 4.0),
            FillPattern::CrossStitch { .. } => (2.5, 3.0),
            FillPattern::Stipple { .. } => (1.5, 1.5),
            FillPattern::Motif { .. } => (6.0, 2.0),
            // The plain fill round the artwork and between the tiles.
            FillPattern::ProgramSplit { pattern, .. } | FillPattern::FlexiSplit { pattern, .. }
                if pattern.has_plain_fill() =>
            {
                (0.4, 3.0)
            }
            FillPattern::ProgramSplit { .. } | FillPattern::FlexiSplit { .. } => (0.4, 7.0),
            FillPattern::UserSplit { .. } => (0.4, 5.0),
            FillPattern::Laydown { .. } => (2.0, 4.0),
            FillPattern::Tartan { .. } => (0.8, 3.0),
            FillPattern::Gradient { .. } => (0.4, 3.5),
            FillPattern::Meander { .. } => (2.0, 2.0),
            FillPattern::Circular { .. } | FillPattern::Guided { .. } => (0.4, 3.0),
            FillPattern::Mesh { .. } => (1.6, 2.0),
        }
    }
}

/// Underlay setting for satin and fill objects.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", content = "layers", rename_all = "snake_case")]
pub enum Underlay {
    /// The engine selects the underlay from the object type and size.
    #[default]
    Auto,
    /// As `Auto`, with fewer layers (for thin or delicate fabric).
    Light,
    /// As `Auto`, with more layers (for soft, stretchy or high-pile fabric).
    Heavy,
    /// Two crossing layers: two zigzag layers on columns, two tatami layers
    /// at ±45° to the top rows on fills.
    Double,
    /// For free-standing lace (P11 Milestone 5): a run along the edge two
    /// times, so its threads lock, then a zigzag (columns) or tatami rows
    /// (fills) across it.
    Lace,
    None,
    /// The layers sew in list order.
    Custom(Vec<UnderlayLayer>),
}

/// One underlay layer. Its `stitch_mm` is the length of the stitches of a
/// walk or of the rows (0: the standard length of the layer; ADR 0258). A
/// negative inset puts the layer past the edge of the object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnderlayLayer {
    CenterWalk {
        #[serde(default, skip_serializing_if = "is_zero")]
        stitch_mm: f64,
    },
    EdgeWalk {
        inset_mm: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        stitch_mm: f64,
    },
    Zigzag {
        inset_mm: f64,
        spacing_mm: f64,
    },
    Tatami {
        inset_mm: f64,
        spacing_mm: f64,
        angle_deg: f64,
        #[serde(default, skip_serializing_if = "is_zero")]
        stitch_mm: f64,
    },
}

impl UnderlayLayer {
    /// The most layers of an underlay that sew (a damaged file can have any
    /// number).
    pub const MAX_LAYERS: usize = 12;

    /// A walk along the middle with the standard stitch length.
    pub const CENTER_WALK: UnderlayLayer = UnderlayLayer::CenterWalk { stitch_mm: 0.0 };

    /// A walk along the edge with the standard stitch length.
    pub fn edge_walk(inset_mm: f64) -> UnderlayLayer {
        UnderlayLayer::EdgeWalk {
            inset_mm,
            stitch_mm: 0.0,
        }
    }

    /// Rows with the standard stitch length.
    pub fn tatami(inset_mm: f64, spacing_mm: f64, angle_deg: f64) -> UnderlayLayer {
        UnderlayLayer::Tatami {
            inset_mm,
            spacing_mm,
            angle_deg,
            stitch_mm: 0.0,
        }
    }

    /// How far the layer stays inside the edge (0 for the center walk).
    pub fn inset_mm(&self) -> f64 {
        match *self {
            UnderlayLayer::CenterWalk { .. } => 0.0,
            UnderlayLayer::EdgeWalk { inset_mm, .. }
            | UnderlayLayer::Zigzag { inset_mm, .. }
            | UnderlayLayer::Tatami { inset_mm, .. } => inset_mm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centerline_makes_rails_at_half_width() {
        let line = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(10.0, 0.0))
            .line_to(Point::new(10.0, 10.0));
        let g = SatinGeometry::from_centerline(&line, 4.0);
        let a: Vec<Point> = g.rail_a.points().collect();
        let b: Vec<Point> = g.rail_b.points().collect();
        // Going +X, the left side on screen (Y down) is -Y.
        assert_eq!(a[0], Point::new(0.0, -2.0));
        assert_eq!(b[0], Point::new(0.0, 2.0));
        // The corner is mitered: (12, -2) outside, (8, 2) inside.
        assert!(a[1].distance(Point::new(12.0, -2.0)) < 1e-9, "{:?}", a[1]);
        assert!(b[1].distance(Point::new(8.0, 2.0)) < 1e-9, "{:?}", b[1]);
        assert_eq!(g.rungs.len(), 1);
        assert_eq!(
            SatinGeometry::from_centerline(&Path::new(), 3.0),
            SatinGeometry::default()
        );
    }

    /// A closed wavy line in small steps (the edge of a shape traced from
    /// a picture, on a grid of 0.25 mm), as a border traced round it has.
    fn stepped_ring() -> Vec<Point> {
        let mut pts: Vec<Point> = Vec::new();
        for i in 0..720 {
            let t = f64::from(i) / 720.0 * std::f64::consts::TAU;
            let r = 21.0 + 3.0 * (5.0 * t).sin() + 1.5 * (11.0 * t).cos();
            let q = Point::new((r * t.cos() / 0.25).round() * 0.25, (r * t.sin() / 0.25).round() * 0.25);
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
        pts
    }

    /// The distance from `q` to the closed line `ring`.
    fn distance_to_ring(ring: &[Point], q: Point) -> f64 {
        nearest_on_ring(ring, q).1.distance(q)
    }

    /// The report of 2026-12-09: a border round a logo had rough edges.
    /// The rails of a closed line are at half the width from it, also where
    /// it has small steps and bends tighter than half the width, and no two
    /// rungs cross.
    #[test]
    fn a_closed_line_has_rails_at_half_the_width_from_it() {
        let ring = stepped_ring();
        let line = Path::polygon(&ring);
        let g = SatinGeometry::from_closed_centerline(&line, 3.0, LineBorder::DEFAULT_TURN).expect("one ring each way");
        for rail in [&g.rail_a, &g.rail_b] {
            for q in rail.points() {
                let d = distance_to_ring(&ring, q);
                assert!((d - 1.5).abs() < 0.02, "a rail point {d:.3} mm from the line");
            }
        }
        // The rails of the old way were up to 0.6 mm off.
        let old = SatinGeometry::from_centerline(&line, 3.0);
        let off = old
            .rail_a
            .points()
            .chain(old.rail_b.points())
            .map(|q| (distance_to_ring(&ring, q) - 1.5).abs())
            .fold(0.0, f64::max);
        assert!(off > 0.3, "{off}");
        assert!(g.rungs.len() > 60, "{}", g.rungs.len());
        for (i, r) in g.rungs.iter().enumerate() {
            assert!(
                (r.0.distance(r.1) - 3.0).abs() < 0.5,
                "rung {i} is {:.2} mm",
                r.0.distance(r.1)
            );
            for s in &g.rungs[i + 1..] {
                let cross = Point::crossing(r.0, r.1, s.0, s.1);
                assert!(
                    !cross.is_some_and(|(u, v)| (1e-6..1.0 - 1e-6).contains(&u) && (1e-6..1.0 - 1e-6).contains(&v)),
                    "rungs cross"
                );
            }
        }
    }

    /// The rails are on the sides of `from_centerline` and start across
    /// from the start of the line; a corner is a mitre.
    #[test]
    fn a_closed_line_keeps_its_sides_and_mitres_its_corners() {
        let p = Point::new;
        for square in [
            vec![p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)],
            vec![p(0.0, 0.0), p(0.0, 20.0), p(20.0, 20.0), p(20.0, 0.0)],
        ] {
            let line = Path::polygon(&square);
            let g = SatinGeometry::from_closed_centerline(&line, 4.0, LineBorder::DEFAULT_TURN).unwrap();
            let old = SatinGeometry::from_centerline(&line, 4.0);
            let (a, oa) = (g.rail_a.points().next().unwrap(), old.rail_a.points().next().unwrap());
            assert!(a.distance(oa) < 2.01, "{a:?} {oa:?}");
            let outside_a = |g: &SatinGeometry| region_area(&g.rail_a) > region_area(&g.rail_b);
            assert_eq!(outside_a(&g), outside_a(&old));
            // The inside rail has sharp corners (at 2 mm from the line);
            // the outside rail goes round them, as far as the mitre.
            let inside = if region_area(&g.rail_b) < region_area(&g.rail_a) {
                &g.rail_b
            } else {
                &g.rail_a
            };
            assert!(inside.points().any(|q| q.distance(p(2.0, 2.0)) < 1e-6));
            // At a corner away from the start, a rung goes from the mitre
            // point of the outside rail to the corner of the inside rail.
            // The stitches do not all go into the inside corner: no other
            // rung ends there.
            let at = |r: &(Point, Point), q: Point| r.0.distance(q) < 0.01 || r.1.distance(q) < 0.01;
            assert!(g.rungs.iter().any(|r| at(r, p(18.0, 18.0)) && at(r, p(22.0, 22.0))));
            assert_eq!(g.rungs.iter().filter(|r| at(r, p(18.0, 18.0))).count(), 1);
            let outside = if std::ptr::eq(inside, &g.rail_a) {
                &g.rail_b
            } else {
                &g.rail_a
            };
            assert!(outside.points().any(|q| q.distance(p(22.0, 22.0)) < 1e-6));
        }
    }

    fn region_area(path: &Path) -> f64 {
        let pts: Vec<Point> = path.points().collect();
        emb_geom::region::ring_signed_area(&pts).abs()
    }

    /// Before a corner, the stitches start to turn a length of the side
    /// away (the owner's request of 2026-12-10): the rung before the rung
    /// of the corner is `turn` times the extra length of the outside rail
    /// from the inside corner, so along the turn the outside goes at most
    /// 1 + 1 / `turn` times as far as the inside. With 0, the stitches turn
    /// at the corner: more than one rung goes into the inside corner.
    #[test]
    fn a_closed_line_turns_its_stitches_before_a_corner() {
        let p = Point::new;
        let line = Path::polygon(&[p(0.0, 0.0), p(30.0, 0.0), p(30.0, 30.0), p(0.0, 30.0)]);
        let (inside, outside) = (p(28.0, 28.0), p(32.0, 32.0));
        let near = |q: Point| q.distance(inside) < q.distance(outside);
        let at = |r: &(Point, Point), q: Point| r.0.distance(q) < 0.01 || r.1.distance(q) < 0.01;
        for turn in [0.5, LineBorder::DEFAULT_TURN, 3.0] {
            let g = SatinGeometry::from_closed_centerline(&line, 4.0, turn).unwrap();
            let k = g.rungs.iter().position(|r| at(r, inside) && at(r, outside)).unwrap();
            // At a right angle, the outside rail is longer by the width.
            let spread = turn * 4.0;
            for r in [&g.rungs[k - 1], &g.rungs[k + 1]] {
                let (i, o) = if near(r.0) { (r.0, r.1) } else { (r.1, r.0) };
                let (di, d_o) = (i.distance(inside), o.distance(outside));
                assert!(di > spread - 0.01, "{turn}: {r:?}");
                assert!(d_o / di < 1.0 + 1.0 / turn + 0.01, "{turn}: {r:?}");
            }
        }
        let g = SatinGeometry::from_closed_centerline(&line, 4.0, 0.0).unwrap();
        assert!(g.rungs.iter().filter(|r| at(r, inside)).count() > 1);
    }

    /// The owner's report of 2026-12-17: the border inside a fill with a
    /// point of 26.6° (a fill made from a sketch) sewed with
    /// `from_centerline`, its stitches along the edges and spikes at the
    /// point. The rung along the bisector of the point, from the inside
    /// rail to the mitre of the outside rail, is 3.2 mm, longer than three
    /// widths: with no rung there, the rails did not go side by side round
    /// the point. Now the column goes round it, and no two rungs cross.
    #[test]
    fn a_closed_line_with_a_sharp_point_has_offset_rails() {
        let p = Point::new;
        let line = Path::polygon(&[p(-7.609, 5.75), p(-18.991, 5.75), p(4.7, -41.632), p(4.7, -18.868)]);
        let g = SatinGeometry::from_closed_centerline(&line, 1.0, LineBorder::DEFAULT_TURN).expect("a band");
        let corner = g
            .rungs
            .iter()
            .find(|r| r.0.distance(r.1) > 3.0)
            .expect("a rung along the bisector of the point");
        assert!(corner.0.distance(corner.1) < 3.3, "{corner:?}");
        for (i, r) in g.rungs.iter().enumerate() {
            for s in &g.rungs[i + 1..] {
                let cross = Point::crossing(r.0, r.1, s.0, s.1);
                assert!(
                    !cross.is_some_and(|(u, v)| (1e-6..1.0 - 1e-6).contains(&u) && (1e-6..1.0 - 1e-6).contains(&v)),
                    "rungs cross: {r:?} {s:?}"
                );
            }
        }
        // Triangles with points from 20° to 60°.
        for deg in [20.0, 26.6, 45.0, 60.0] {
            let h = 10.0 / emb_geom::math::tan(emb_geom::math::to_radians(deg) / 2.0);
            let tri = Path::polygon(&[p(-10.0, 0.0), p(10.0, 0.0), p(0.0, -h)]);
            assert!(
                SatinGeometry::from_closed_centerline(&tri, 1.0, LineBorder::DEFAULT_TURN).is_some(),
                "a point of {deg}°"
            );
        }
    }

    /// A line that starts at a corner: the rails start across it, on its
    /// bisector, so the corner has a rung (from the nearest points, the
    /// rung of the corner went back round the start of the rails and was
    /// not used: a triangle of 60° got no band). The stitches turn before
    /// that corner as before the others.
    #[test]
    fn a_closed_line_that_starts_at_a_corner_starts_across_it() {
        let p = Point::new;
        let h = 10.0 * emb_geom::math::tan(emb_geom::math::to_radians(60.0));
        let tri = [p(-10.0, 0.0), p(10.0, 0.0), p(0.0, -h)];
        let g =
            SatinGeometry::from_closed_centerline(&Path::polygon(&tri), 1.0, LineBorder::DEFAULT_TURN).expect("a band");
        // The bisector of the first corner goes through the middle of the
        // triangle.
        let mid = p(0.0, -h / 3.0);
        let off_bisector = |q: Point| {
            let d = (mid - tri[0]).normalized().unwrap();
            let v = q - tri[0];
            (v.x * d.y - v.y * d.x).abs()
        };
        for rail in [&g.rail_a, &g.rail_b] {
            let first = rail.points().next().unwrap();
            assert!(off_bisector(first) < 1e-6, "{first:?}");
            assert!(first.distance(tri[0]) < 1.1, "{first:?}");
        }
        // The rung after the start and the rung before the end are a
        // length of the side away from the corner: the stitches turn.
        let inside = |r: &(Point, Point)| {
            if r.0.distance(mid) < r.1.distance(mid) {
                r.0
            } else {
                r.1
            }
        };
        let corner_in = tri[0] + (mid - tri[0]).normalized().unwrap() * 1.0;
        for r in [&g.rungs[0], &g.rungs[g.rungs.len() - 1]] {
            assert!(inside(r).distance(corner_in) > 1.0, "{r:?}");
        }
    }

    /// The audit of 2026-12-11: a part of a closed line narrower than the
    /// width (a tab out, a slot in, a spike) has one rail round it and not
    /// the other, so the stitches fanned across it (9 to 12 mm). Such a
    /// line gets no band of rails: the column along the line sews it.
    #[test]
    fn a_closed_line_with_a_narrow_tab_is_not_a_band() {
        let p = Point::new;
        let tab_out = vec![
            p(0.0, 0.0),
            p(9.8, 0.0),
            p(9.8, -6.0),
            p(10.2, -6.0),
            p(10.2, 0.0),
            p(20.0, 0.0),
            p(20.0, 20.0),
            p(0.0, 20.0),
        ];
        let slot_in = vec![
            p(0.0, 0.0),
            p(9.8, 0.0),
            p(9.8, 6.0),
            p(10.2, 6.0),
            p(10.2, 0.0),
            p(20.0, 0.0),
            p(20.0, 20.0),
            p(0.0, 20.0),
        ];
        let spike = vec![
            p(0.0, 0.0),
            p(10.0, 0.0),
            p(10.0, -10.0),
            p(10.0, 0.0),
            p(20.0, 0.0),
            p(20.0, 20.0),
            p(0.0, 20.0),
        ];
        for (name, ring, width) in [("tab", tab_out, 3.0), ("slot", slot_in, 3.0), ("spike", spike, 2.0)] {
            let line = Path::polygon(&ring);
            assert!(
                SatinGeometry::from_closed_centerline(&line, width, LineBorder::DEFAULT_TURN).is_none(),
                "{name}"
            );
        }
        // A wide tab (6 mm, twice the width) keeps its band.
        let wide = vec![
            p(0.0, 0.0),
            p(7.0, 0.0),
            p(7.0, -6.0),
            p(13.0, -6.0),
            p(13.0, 0.0),
            p(20.0, 0.0),
            p(20.0, 20.0),
            p(0.0, 20.0),
        ];
        assert!(SatinGeometry::from_closed_centerline(&Path::polygon(&wide), 3.0, LineBorder::DEFAULT_TURN).is_some());
    }

    /// A border keeps its corner turn in a file; a border with the default
    /// does not write it, and a border of an older file gets the default.
    #[test]
    fn a_border_keeps_its_corner_turn() {
        let mut b = LineBorder::new(3.0, ColumnPattern::Satin);
        let text = serde_json::to_string(&b).unwrap();
        assert!(!text.contains("corner_turn"), "{text}");
        let old: LineBorder = serde_json::from_str(r#"{"width_mm": 3.0}"#).unwrap();
        assert_eq!(old.corner_turn, LineBorder::DEFAULT_TURN);
        b.corner_turn = 2.5;
        let back: LineBorder = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back.corner_turn, 2.5);
    }

    #[test]
    fn only_a_closed_line_that_is_one_ring_each_way_has_offset_rails() {
        let p = Point::new;
        // Open.
        let open = Path::new()
            .move_to(p(0.0, 0.0))
            .line_to(p(20.0, 0.0))
            .line_to(p(20.0, 20.0));
        assert!(SatinGeometry::from_closed_centerline(&open, 3.0, LineBorder::DEFAULT_TURN).is_none());
        // A line that crosses itself (a figure eight).
        let eight = Path::polygon(&[p(0.0, 0.0), p(20.0, 20.0), p(20.0, 0.0), p(0.0, 20.0)]);
        assert!(SatinGeometry::from_closed_centerline(&eight, 3.0, LineBorder::DEFAULT_TURN).is_none());
        // Too narrow: moved in, there is nothing left.
        let thin = Path::polygon(&[p(0.0, 0.0), p(30.0, 0.0), p(30.0, 2.0), p(0.0, 2.0)]);
        assert!(SatinGeometry::from_closed_centerline(&thin, 3.0, LineBorder::DEFAULT_TURN).is_none());
        // Moved in, a waist splits it in two.
        let waist = Path::polygon(&[
            p(0.0, 0.0),
            p(20.0, 0.0),
            p(20.0, 9.5),
            p(30.0, 9.5),
            p(30.0, 0.0),
            p(50.0, 0.0),
            p(50.0, 20.0),
            p(30.0, 20.0),
            p(30.0, 10.5),
            p(20.0, 10.5),
            p(20.0, 20.0),
            p(0.0, 20.0),
        ]);
        assert!(SatinGeometry::from_closed_centerline(&waist, 3.0, LineBorder::DEFAULT_TURN).is_none());
    }

    /// A column made from a shape goes on to the ends of the shape beyond
    /// its first and last angle lines: to the corners of a flat end, to the
    /// corners of a slanted end, and to near the point of a pointed end.
    /// An end less than `END_GAP_MM` beyond a line stays as it is.
    #[test]
    fn a_column_from_a_shape_goes_on_to_its_ends() {
        let rails = |g: &SatinGeometry| {
            let a: Vec<Point> = g.rail_a.points().collect();
            let b: Vec<Point> = g.rail_b.points().collect();
            (a, b)
        };
        let ends = |g: &SatinGeometry| {
            let (a, b) = rails(g);
            [(a[0], b[0]), (a[a.len() - 1], b[b.len() - 1])]
        };
        let lines = |xs: &[f64], h: f64| -> Vec<(Point, Point)> {
            xs.iter().map(|&x| (Point::new(x, 0.0), Point::new(x, h))).collect()
        };
        // A bar 40 x 2: the column goes on to the corners of both ends.
        let bar = Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(40.0, 2.0)));
        let g = SatinGeometry::from_outline_to_ends(&bar, &lines(&[5.0, 20.0, 35.0], 2.0)).unwrap();
        let [(a0, b0), (a1, b1)] = ends(&g);
        assert_eq!((a0, b0), (Point::new(0.0, 0.0), Point::new(0.0, 2.0)));
        assert_eq!((a1, b1), (Point::new(40.0, 0.0), Point::new(40.0, 2.0)));
        assert_eq!(g.rungs.len(), 5);
        // The user's lines of the turning tool stay the ends.
        let user = SatinGeometry::from_outline(&bar, &lines(&[5.0, 20.0, 35.0], 2.0)).unwrap();
        assert_eq!(ends(&user)[0].0, Point::new(5.0, 0.0));
        // Ends 0.3 mm beyond the lines stay as they are.
        let near = SatinGeometry::from_outline_to_ends(&bar, &lines(&[0.3, 20.0, 39.7], 2.0)).unwrap();
        assert_eq!(
            near,
            SatinGeometry::from_outline(&bar, &lines(&[0.3, 20.0, 39.7], 2.0)).unwrap()
        );
        // A slanted end (20° from square): the column ends on its corners.
        let slant = Path::polygon(&[
            Point::new(0.0, 0.0),
            Point::new(40.0, 0.0),
            Point::new(40.0 - 2.0 * 0.364, 2.0),
            Point::new(0.0, 2.0),
        ]);
        let g = SatinGeometry::from_outline_to_ends(&slant, &lines(&[5.0, 20.0, 35.0], 2.0)).unwrap();
        let (a1, b1) = ends(&g)[1];
        assert!(a1.distance(Point::new(40.0, 0.0)) < 1e-9, "{a1:?}");
        assert!(b1.distance(Point::new(40.0 - 2.0 * 0.364, 2.0)) < 1e-9, "{b1:?}");
        // A pointed end 3 mm long: the column ends `END_TIP_MM` from the point.
        let point = Path::polygon(&[
            Point::new(0.0, 0.0),
            Point::new(30.0, 0.0),
            Point::new(33.0, 1.0),
            Point::new(30.0, 2.0),
            Point::new(0.0, 2.0),
        ]);
        let g = SatinGeometry::from_outline_to_ends(&point, &lines(&[0.2, 15.0, 29.0], 2.0)).unwrap();
        let (a1, b1) = ends(&g)[1];
        let tip = Point::new(33.0, 1.0);
        for e in [a1, b1] {
            assert!((tip.x - e.x - END_TIP_MM).abs() < 1e-6, "{e:?}");
        }
        assert!(a1.distance(b1) > 0.0);
    }

    #[test]
    fn outline_and_angle_lines_make_a_turning_column() {
        // A 40 x 10 rectangle; angle lines across its two short ends.
        let outline = Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(40.0, 10.0)));
        let lines = [
            (Point::new(1.0, 0.0), Point::new(1.0, 10.0)),
            (Point::new(20.0, 0.0), Point::new(20.0, 10.0)),
            (Point::new(39.0, 0.0), Point::new(39.0, 10.0)),
        ];
        let g = SatinGeometry::from_outline(&outline, &lines).unwrap();
        let a: Vec<Point> = g.rail_a.points().collect();
        let b: Vec<Point> = g.rail_b.points().collect();
        assert_eq!(a.first(), Some(&Point::new(1.0, 0.0)));
        assert_eq!(a.last(), Some(&Point::new(39.0, 0.0)));
        assert!(a.iter().all(|p| p.y == 0.0), "rail A is the top side: {a:?}");
        assert!(b.iter().all(|p| p.y == 10.0), "rail B is the bottom side: {b:?}");
        assert_eq!(g.rungs.len(), 3);
        assert!(SatinGeometry::from_outline(&outline, &lines[..1]).is_none());
    }

    #[test]
    fn running_params_default_when_new_fields_are_missing() {
        let p: RunningParams = serde_json::from_str(r#"{"stitch_length_mm":2.0,"repeats":3}"#).unwrap();
        assert_eq!((p.style, p.pass), (RunStyle::Run, RunPass::Once));
        let s: SatinParams = serde_json::from_str(r#"{"spacing_mm":0.5}"#).unwrap();
        assert_eq!(s.split_mm, SATIN_SPLIT_MM);
        assert_eq!(s.pattern, ColumnPattern::Satin);
        assert!(p.border.is_none());
    }

    #[test]
    fn fill_types_round_trip_and_tatami_is_not_written() {
        let json = serde_json::to_string(&FillParams::default()).unwrap();
        assert!(!json.contains("pattern"), "{json}");
        for pattern in FillPattern::all() {
            let p = FillParams::default().with_pattern(pattern);
            let back: FillParams = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
            assert_eq!(back, p);
        }
        let radial = r#"{"pattern":{"type":"radial","center":[1.0,2.0]}}"#;
        let p: FillParams = serde_json::from_str(radial).unwrap();
        assert_eq!(
            p.pattern,
            FillPattern::Radial {
                center: Some(Point::new(1.0, 2.0))
            }
        );
        let s: SatinParams = serde_json::from_str(r#"{"liquid":true}"#).unwrap();
        assert!(s.liquid);
        assert!(
            !serde_json::to_string(&SatinParams::default())
                .unwrap()
                .contains("liquid")
        );
    }

    #[test]
    fn a_part_of_an_accordion_has_the_factors_of_its_place() {
        let whole = Accordion {
            points: vec![(0.0, 1.0), (0.3, 3.0), (0.6, 1.5), (0.8, 4.0), (1.0, 2.0)],
        };
        for (from, to) in [(0.0, 0.5), (0.5, 1.0), (0.2, 0.9), (0.9, 0.2)] {
            let part = whole.part(from, to);
            for k in 0..=100 {
                let t = f64::from(k) / 100.0;
                let (a, b) = (part.factor(t), whole.factor(from + t * (to - from)));
                assert!((a - b).abs() < 1e-9, "{from} to {to} at {t}: {a} {b}");
            }
        }
    }

    #[test]
    fn effects_are_not_written_when_off_and_accordion_profiles() {
        let s = serde_json::to_string(&SatinParams::default()).unwrap();
        for key in [
            "auto_jump",
            "spacing_at",
            "accordion",
            "jagged",
            "hand",
            "pull_percent",
            "pull_b",
        ] {
            assert!(!s.contains(key), "{key} in {s}");
        }
        let f = serde_json::to_string(&FillParams::default()).unwrap();
        assert!(!f.contains("trapunto") && !f.contains("hand"), "{f}");
        let p: SatinParams = serde_json::from_str(r#"{"spacing_at":0.2,"auto_jump":true}"#).unwrap();
        assert_eq!((p.spacing_at, p.auto_jump), (0.2, true));
        let (_, fade) = &Accordion::presets()[0];
        assert_eq!(fade.factor(0.0), 1.0);
        assert_eq!(fade.factor(0.5), 3.5);
        assert_eq!(fade.factor(2.0), 6.0);
        assert_eq!(
            Accordion {
                points: vec![(0.0, 0.2)]
            }
            .factor(0.5),
            1.0,
            "never denser than set"
        );
        let u: Underlay = serde_json::from_str(r#"{"mode":"double"}"#).unwrap();
        assert_eq!(u, Underlay::Double);
    }

    #[test]
    fn column_types_round_trip_and_satin_is_not_written() {
        let json = serde_json::to_string(&SatinParams::default()).unwrap();
        assert!(!json.contains("pattern"), "{json}");
        let json = serde_json::to_string(&RunningParams::default()).unwrap();
        assert!(!json.contains("border"), "{json}");
        for pattern in ColumnPattern::ALL {
            let p = RunningParams {
                border: Some(LineBorder::new(3.0, pattern)),
                ..RunningParams::default()
            };
            let back: RunningParams = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
            assert_eq!(back, p);
        }
        let raised = r#"{"pattern":{"type":"raised","layers":3}}"#;
        let s: SatinParams = serde_json::from_str(raised).unwrap();
        assert_eq!(s.pattern, ColumnPattern::Raised { layers: 3 });
    }

    #[test]
    fn revisions_are_unique() {
        let a = fresh_revision();
        let b = fresh_revision();
        assert!(b > a);
    }

    #[test]
    fn params_default_when_missing() {
        let json = r#"{"id":1,"thread":0,"kind":{"type":"running","path":[{"M":[0,0]},{"L":[10,0]}]}}"#;
        let o: DesignObject = serde_json::from_str(json).unwrap();
        let ObjectKind::Running { params, .. } = &o.kind else {
            panic!()
        };
        assert_eq!(*params, RunningParams::default());
        assert_eq!(o.control_bbox().unwrap().width(), 10.0);
    }

    #[test]
    fn underlay_serialized_form() {
        let u = Underlay::Custom(vec![UnderlayLayer::CENTER_WALK, UnderlayLayer::edge_walk(0.3)]);
        let json = serde_json::to_string(&u).unwrap();
        assert_eq!(
            json,
            r#"{"mode":"custom","layers":[{"type":"center_walk"},{"type":"edge_walk","inset_mm":0.3}]}"#
        );
        assert_eq!(serde_json::to_string(&Underlay::Auto).unwrap(), r#"{"mode":"auto"}"#);
        assert_eq!(serde_json::to_string(&Underlay::Heavy).unwrap(), r#"{"mode":"heavy"}"#);
    }

    /// P25 Milestone 5: the limits of the corners. The standard limits make
    /// the rails of before; a longer mitre goes farther out, a shorter one is
    /// cut off; damaged values make no wrong points.
    #[test]
    fn corner_limits_change_the_corner_only() {
        let p = Point::new;
        let open = Path::new()
            .move_to(p(-6.0, 14.0))
            .line_to(p(0.0, 0.0))
            .line_to(p(6.0, 14.0));
        let closed = Path::polygon(&[p(-20.0, 40.0), p(0.0, 0.0), p(20.0, 40.0)]);
        let border = |corner, limits| LineBorder {
            corner,
            limits,
            ..LineBorder::new(4.0, ColumnPattern::Satin)
        };
        let mitre = |mitre| CornerLimits {
            mitre,
            ..CornerLimits::default()
        };
        let top = |g: &SatinGeometry| {
            g.rail_a
                .points()
                .chain(g.rail_b.points())
                .map(|q| q.y)
                .fold(f64::INFINITY, f64::min)
        };
        for line in [&open, &closed] {
            let at = |m: f64| top(&border(Corner::Mitre, mitre(m)).geometry(line));
            let (cut, standard, long) = (at(1.0), at(2.0), at(5.0));
            assert!((cut + 2.0).abs() < 0.05, "cut off at half the width: {cut}");
            assert!(cut > standard + 0.5 && standard > long + 0.3, "{cut} {standard} {long}");
        }
        assert_eq!(
            border(Corner::Mitre, CornerLimits::default()).geometry(&open),
            SatinGeometry::from_centerline(&open, 4.0)
        );
        assert_eq!(
            border(Corner::Cap, CornerLimits::default()).geometry(&open),
            SatinGeometry::from_centerline_capped(&open, 4.0)
        );
        // A blunt corner is a corner from a smaller angle.
        let blunt = Path::new()
            .move_to(p(-10.0, 4.0))
            .line_to(p(0.0, 0.0))
            .line_to(p(10.0, 4.0));
        let from = |angle_deg| {
            let l = CornerLimits {
                angle_deg,
                ..CornerLimits::default()
            };
            border(Corner::Cap, l).geometry(&blunt).rungs.len()
        };
        assert!(from(30.0) > from(45.0));
        for bad in [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0] {
            let l = CornerLimits {
                angle_deg: bad,
                mitre: bad,
                lap_percent: bad,
            };
            assert!((0.0..=8.0).contains(&l.lap_mm(4.0)) && l.corner_cos().is_finite());
            for c in [Corner::Mitre, Corner::Cap, Corner::Lap] {
                for line in [&open, &closed] {
                    let g = border(c, l).geometry(line);
                    assert!(
                        g.rail_a
                            .points()
                            .chain(g.rail_b.points())
                            .all(|q| q.x.abs() < 60.0 && q.y.abs() < 60.0)
                    );
                }
            }
        }
    }

    /// Copy Properties and styles leave the center of the pattern of the
    /// other fill, and a type that sews as satin keeps the stamps.
    #[test]
    fn a_center_and_stamps_stay_with_their_fill() {
        let spiral = |x: f64| {
            let mut p = FillParams::default().with_pattern(FillPattern::Spiral);
            p.set_center(Some(Point::new(x, 0.0)));
            p.spacing_mm = x;
            p
        };
        let p = spiral(1.0).for_another(&spiral(9.0));
        assert_eq!((p.center(), p.spacing_mm), (Some(Point::new(9.0, 0.0)), 1.0));
        let none = FillParams::default();
        assert_eq!(spiral(1.0).for_another(&none).center(), None);

        let stamp = crate::StampPlacement {
            stamp: crate::Stamp::builtin("Heart").unwrap(),
            center: Point::ZERO,
            size_mm: 10.0,
            angle_deg: 0.0,
        };
        let stamped = FillParams {
            stamps: vec![stamp],
            ..FillParams::default()
        };
        let satin = stamped.with_pattern(FillPattern::Columns {
            column: ColumnPattern::Satin,
        });
        assert_eq!((satin.stamps.len(), satin.stamps_on_satin), (1, true));
        assert!(stamped.with_pattern(FillPattern::Spiral).stamps.is_empty());
    }
}
