//! Vector objects (ADR 0024): artwork with no stitches, and the conversion
//! between vectors and embroidery objects.
//!
//! - To a fill: one fill object with all closed shapes and their holes
//!   (even-odd); open subpaths count as closed.
//! - To satin: an open subpath is the center line of a column. Each closed
//!   shape (with its holes, even-odd) becomes the satin that sews it with
//!   no stitch outside it and no stitch over another (owner report,
//!   2026-10-24: the old turning column along one straight axis went
//!   outside curved shapes, and a hole became a second column on top):
//!   - with no hole: a turning column along the spine of the shape
//!     (`emb_geom::spine`), with stitch angle lines square to the spine;
//!   - with one hole (an O): a ring column round the hole;
//!   - else, or when the column would not sew well (see `sews_well`): a
//!     fill with the satin stitch type, at the angle of the shortest
//!     stitches. The fill cuts the shape into sections.
//!
//!   The new objects go nearest first, so the needle does not go to and fro.
//! - To an outline: all subpaths as one running line.
//! - Back to a vector: the outline of an embroidery object, with its thread
//!   color as the fill (areas) or the stroke (lines).
//! - An embroidery object to another kind ([`rebuild`]): its outline
//!   converts as a vector does, so a fill with one hole becomes a ring
//!   column.

use emb_geom::path::simplify;
use emb_geom::{Path, Point, region, spine};
use serde::{Deserialize, Serialize};

use crate::gradient::Gradient;
use crate::{ColumnPattern, CurrentProperties, FillPattern, ObjectKind, Rgb, RunningParams, SatinGeometry};

/// The stroke width of a new vector, in mm.
pub const DEFAULT_STROKE_MM: f64 = 0.35;
/// Tolerance to flatten outlines for the conversion, in mm.
const FLATTEN_TOL_MM: f64 = 0.05;
/// Distance between the stitch angle lines of a turning column made from a
/// closed shape, in mm.
const ANGLE_LINE_STEP_MM: f64 = 2.5;
/// Shapes smaller than this make no satin, in mm².
const MIN_AREA_MM2: f64 = 0.01;
/// [`sews_well`] tests a stitch this often along the column, in mm.
const CHECK_STEP_MM: f64 = 0.5;
/// [`sews_well`]: at most this part of the stitches can go outside.
const MAX_BAD: f64 = 0.01;
/// [`sews_well`]: the widest stitch is at most this many times the median one.
const MAX_WIDTH_RATIO: f64 = 3.0;
/// [`sews_well`]: a turning column covers at least this part of the shape.
const MIN_COVER: f64 = 0.9;

/// The look of a vector object. Its colors are not threads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VectorStyle {
    /// The fill of the closed subpaths (even-odd), if any.
    pub fill: Option<Rgb>,
    /// The gradient of the fill (ADR 0360). `fill` is then its mean color,
    /// for all things that have one color, and for older programs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// The color of the lines, if any.
    pub stroke: Option<Rgb>,
    /// The width of the lines, in mm.
    pub stroke_mm: f64,
}

impl Default for VectorStyle {
    fn default() -> Self {
        VectorStyle {
            fill: None,
            gradient: None,
            stroke: None,
            stroke_mm: DEFAULT_STROKE_MM,
        }
    }
}

impl VectorStyle {
    /// A style with a fill and no stroke.
    pub fn filled(color: Rgb) -> VectorStyle {
        VectorStyle {
            fill: Some(color),
            ..VectorStyle::default()
        }
    }

    /// A style with a stroke and no fill.
    pub fn stroked(color: Rgb) -> VectorStyle {
        VectorStyle {
            stroke: Some(color),
            ..VectorStyle::default()
        }
    }
}

impl VectorStyle {
    /// The gradient that the fill shows: none for a shape with no fill, and
    /// none if the numbers of the gradient are wrong (a damaged file).
    pub fn shown_gradient(&self) -> Option<&Gradient> {
        self.gradient.as_ref().filter(|g| self.fill.is_some() && g.is_sound())
    }

    /// The style for another shape: a gradient of the shape `from` goes over
    /// the box of the shape `to` in the same way.
    pub fn for_another(&self, from: &Path, to: &Path) -> VectorStyle {
        let mut s = self.clone();
        if let Some(g) = &mut s.gradient
            && let (Some(a), Some(b)) = (from.control_bbox(), to.control_bbox())
        {
            let k = |a: f64, b: f64| if a > 1e-9 && b > 1e-9 { b / a } else { 1.0 };
            let (ca, cb) = (a.center(), b.center());
            g.transform(
                &emb_geom::Transform::translate(-ca.x, -ca.y)
                    .then(emb_geom::Transform::scale(
                        k(a.width(), b.width()),
                        k(a.height(), b.height()),
                    ))
                    .then(emb_geom::Transform::translate(cb.x, cb.y)),
            );
        }
        s
    }

    /// Gives the fill a gradient (with its mean color) or takes it away.
    pub fn set_gradient(&mut self, g: Option<Gradient>) {
        if let Some(g) = &g {
            self.fill = Some(g.mean_color());
        }
        self.gradient = g;
    }
}

/// What a vector becomes (Convert).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConvertTo {
    Fill,
    Satin,
    Outline,
}

impl ConvertTo {
    pub const ALL: [ConvertTo; 3] = [ConvertTo::Fill, ConvertTo::Satin, ConvertTo::Outline];

    pub fn name(self) -> &'static str {
        match self {
            ConvertTo::Fill => "Fill",
            ConvertTo::Satin => "Satin column",
            ConvertTo::Outline => "Outline",
        }
    }

    /// The vector color that the new objects take: the fill for areas, the
    /// stroke for lines (the other one if the first is not set).
    pub fn color(self, style: &VectorStyle) -> Option<Rgb> {
        match self {
            ConvertTo::Fill | ConvertTo::Satin => style.fill.or(style.stroke),
            ConvertTo::Outline => style.stroke.or(style.fill),
        }
    }
}

/// The embroidery objects made from the subpaths of a vector, with the
/// current properties. `width_mm` is the width of a satin column made from
/// an open subpath. Empty if nothing can be made.
pub fn from_vector(path: &Path, to: ConvertTo, current: &CurrentProperties, width_mm: f64) -> Vec<ObjectKind> {
    let subs = path.subpaths();
    match to {
        ConvertTo::Fill => {
            let closed: Vec<Path> = subs.into_iter().map(Path::closed).collect();
            let groups = region::nest(&closed);
            if groups.is_empty() {
                return Vec::new();
            }
            let outers: Vec<Path> = groups.iter().map(|(o, _)| o.clone()).collect();
            vec![ObjectKind::Fill {
                outer: Path::joined(&outers),
                holes: groups.into_iter().flat_map(|(_, h)| h).collect(),
                params: current.fill.clone(),
            }]
        }
        ConvertTo::Outline if subs.is_empty() => Vec::new(),
        ConvertTo::Outline => vec![ObjectKind::Running {
            path: Path::joined(&subs),
            params: current.running.clone(),
        }],
        ConvertTo::Satin => {
            let (closed, open): (Vec<Path>, Vec<Path>) = subs.into_iter().partition(Path::is_closed);
            let mut out: Vec<ObjectKind> = open
                .iter()
                .map(|s| ObjectKind::Satin {
                    geometry: SatinGeometry::from_centerline(s, width_mm),
                    params: current.satin.clone(),
                })
                .collect();
            for (outer, holes) in areas_of(&closed) {
                out.extend(satin_area(&outer, &holes, current));
            }
            nearest_first(out)
        }
    }
}

/// The closed shapes `closed` as outer shapes with their holes, by the
/// even-odd rule (as a fill sews them). Where a ring crosses another (a
/// hole that goes out of its outer ring), the areas that only one of them
/// covers (`region::even_odd_crossings`): `region::nest` made each ring an
/// outer shape, and the satins of the two overlapped (the audit of
/// 2026-12-07).
fn areas_of(closed: &[Path]) -> Vec<(Path, Vec<Path>)> {
    let rings: Vec<Vec<Point>> = closed
        .iter()
        .flat_map(|p| p.flatten(FLATTEN_TOL_MM))
        .map(|l| l.points)
        .collect();
    match region::even_odd_crossings(&rings) {
        Some(regions) => regions
            .into_iter()
            .map(|r| {
                (
                    Path::polygon(&r.outer),
                    r.holes.iter().map(|h| Path::polygon(h)).collect(),
                )
            })
            .collect(),
        None => region::nest(closed),
    }
}

/// Makes an embroidery object again as another kind, from its shape (the
/// owner's request of 2026-12-07): the area of a fill or a satin column, or
/// the path of a line, converts as the path of a vector does
/// ([`from_vector`]), with the current properties. Thus a fill with one hole
/// becomes a ring column, with its stitches across from edge to edge, and
/// not a satin fill with all its stitches at one angle.
///
/// `None` if the object does not convert to `to`: it is of that kind
/// already, it is a line and `to` is a satin (the outline type of a line
/// sews it as a column), it is a fill that no satin column sews well (it
/// would be a fill again, with the current settings in place of its own),
/// or it is another kind of object.
pub fn rebuild(kind: &ObjectKind, to: ConvertTo, current: &CurrentProperties) -> Option<Vec<ObjectKind>> {
    let path = match (kind, to) {
        (ObjectKind::Fill { .. }, ConvertTo::Satin | ConvertTo::Outline)
        | (ObjectKind::Satin { .. }, ConvertTo::Fill | ConvertTo::Outline) => area_outline(kind),
        (ObjectKind::Running { path, .. }, ConvertTo::Fill) => path.clone(),
        _ => return None,
    };
    // The areas are closed, so no column is made along a center line and
    // its width is not used.
    let made = from_vector(&path, to, current, 0.0);
    let column = made.iter().any(|k| matches!(k, ObjectKind::Satin { .. }));
    (!made.is_empty() && (column || to != ConvertTo::Satin)).then_some(made)
}

/// The line along the middle of a satin column, and the line of a line that
/// sews as a column, as a running line with the settings `line` (P26
/// Milestone 6, ADR 0286). `None` for other objects and for a column with no
/// length.
pub fn center_line(kind: &ObjectKind, line: &RunningParams) -> Option<ObjectKind> {
    let path = match kind {
        ObjectKind::Satin { geometry, params } => {
            let band = params.active_band().and_then(|b| geometry.band(&b));
            let geometry = band.as_ref().unwrap_or(geometry);
            let mut points = simplify(&geometry.middle(), FLATTEN_TOL_MM);
            let ring = geometry.is_ring();
            if ring {
                points.pop();
            }
            if points.len() < if ring { 3 } else { 2 } {
                return None;
            }
            match ring {
                true => Path::polygon(&points),
                false => (points[1..].iter()).fold(Path::new().move_to(points[0]), |p, q| p.line_to(*q)),
            }
        }
        ObjectKind::Running { path, params } if params.border.is_some() => path.clone(),
        _ => return None,
    };
    let params = RunningParams {
        border: None,
        ..line.clone()
    };
    Some(ObjectKind::Running { path, params })
}

/// The satin object for one closed shape and its holes (see the module
/// comment). `None` if the shape has no area.
fn satin_area(outer: &Path, holes: &[Path], current: &CurrentProperties) -> Option<ObjectKind> {
    let ring = |p: &Path| p.flatten(FLATTEN_TOL_MM).into_iter().next().map(|l| l.points);
    let outer_ring = ring(outer).filter(|r| r.len() >= 3)?;
    let hole_rings: Vec<Vec<Point>> = holes.iter().filter_map(ring).filter(|r| r.len() >= 3).collect();
    if region::ring_signed_area(&outer_ring).abs() < MIN_AREA_MM2 {
        return None;
    }
    let column = match hole_rings.as_slice() {
        [] => turning_column(outer, &outer_ring),
        [hole] => ring_column(&outer_ring, hole),
        _ => None,
    };
    if let Some(geometry) = column {
        return Some(ObjectKind::Satin {
            geometry,
            params: current.satin.clone(),
        });
    }
    let mut rings = vec![outer_ring];
    rings.extend(hole_rings);
    let mut params = current.fill.with_pattern(FillPattern::Columns {
        column: ColumnPattern::Satin,
    });
    params.angle_deg = shortest_angle(&rings);
    params.spacing_mm = current.satin.spacing_mm;
    params.pull_compensation_mm = current.satin.pull_compensation_mm;
    Some(ObjectKind::Fill {
        outer: outer.clone().closed(),
        holes: holes.iter().cloned().map(Path::closed).collect(),
        params,
    })
}

/// A turning satin column from a closed shape with no holes: stitch angle
/// lines square to its spine. `None` if the column would not sew well.
fn turning_column(outline: &Path, ring: &[Point]) -> Option<SatinGeometry> {
    let rings = [ring.to_vec()];
    let guide = spine::spine(ring)?;
    let lines = spine::cross_lines(&rings, &guide, 90.0, ANGLE_LINE_STEP_MM);
    if lines.len() < 2 {
        return None;
    }
    let shape = region::ring_signed_area(ring).abs();
    // The column goes on to the ends of the shape; else (if that does not
    // sew well) it ends at the first and the last line.
    [
        SatinGeometry::from_outline_to_ends(outline, &lines),
        SatinGeometry::from_outline(outline, &lines),
    ]
    .into_iter()
    .flatten()
    .find(|g| sews_well(g, &rings, Some(shape)))
}

/// A ring column round the hole of a shape with one hole: rail A is the
/// outline, rail B the hole, both the same way round, with stitch angle
/// lines to the nearest point of the hole. `None` if it would not sew well.
fn ring_column(outer: &[Point], hole: &[Point]) -> Option<SatinGeometry> {
    let mut hole = hole.to_vec();
    if region::ring_signed_area(outer).signum() != region::ring_signed_area(&hole).signum() {
        hole.reverse();
    }
    // Rail B starts at its point nearest to the start of rail A.
    let start = (0..hole.len())
        .min_by(|&i, &j| hole[i].distance(outer[0]).total_cmp(&hole[j].distance(outer[0])))
        .unwrap_or(0);
    hole.rotate_left(start);
    let nearest_on_hole = |p: Point| {
        (0..hole.len())
            .map(|i| {
                let (a, b) = (hole[i], hole[(i + 1) % hole.len()]);
                let d = b - a;
                let t = if d.length_sq() > 0.0 {
                    ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                a + d * t
            })
            .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
            .unwrap_or(hole[0])
    };
    let mut lines = Vec::new();
    let mut since = 0.0;
    for i in 1..outer.len() {
        since += outer[i].distance(outer[i - 1]);
        if since >= ANGLE_LINE_STEP_MM {
            lines.push((outer[i], nearest_on_hole(outer[i])));
            since = 0.0;
        }
    }
    let g = SatinGeometry {
        rail_a: Path::polygon(outer),
        rail_b: Path::polygon(&hole),
        rungs: lines,
    };
    sews_well(&g, &[outer.to_vec(), hole], None).then_some(g)
}

/// A rail as a polyline (a closed rail ends where it starts), with the
/// length along it at each point.
fn rail_points(path: &Path) -> Option<(Vec<Point>, Vec<f64>)> {
    let line = path.flatten(FLATTEN_TOL_MM).into_iter().next()?;
    let mut pts = line.points;
    if line.closed
        && let Some(&first) = pts.first()
    {
        pts.push(first);
    }
    pts.dedup();
    if pts.len() < 2 {
        return None;
    }
    let mut at = vec![0.0];
    for w in pts.windows(2) {
        at.push(at[at.len() - 1] + w[0].distance(w[1]));
    }
    Some((pts, at))
}

fn rail_at(pts: &[Point], at: &[f64], s: f64) -> Point {
    let s = s.clamp(0.0, at[at.len() - 1]);
    let i = at.partition_point(|&l| l <= s).clamp(1, pts.len() - 1);
    let seg = at[i] - at[i - 1];
    pts[i - 1].lerp(pts[i], if seg > 0.0 { (s - at[i - 1]) / seg } else { 0.0 })
}

fn rail_project(pts: &[Point], at: &[f64], p: Point) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for (i, w) in pts.windows(2).enumerate() {
        let d = w[1] - w[0];
        let t = if d.length_sq() > 0.0 {
            ((p - w[0]).dot(d) / d.length_sq()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dist = p.distance(w[0].lerp(w[1], t));
        if dist < best.0 {
            best = (dist, at[i] + t * (at[i + 1] - at[i]));
        }
    }
    best.1
}

/// Whether the column sews well: the stitches that the stitch engine makes
/// (points at the same fraction of the rails between two rungs) stay in the
/// shape (`rings`, even-odd), the widest stitch is at most [`MAX_WIDTH_RATIO`]
/// times the median one, and the column covers [`MIN_COVER`] of `area` (the
/// parts past the first and the last rung are not sewn).
fn sews_well(g: &SatinGeometry, rings: &[Vec<Point>], area: Option<f64>) -> bool {
    let (Some((a, at_a)), Some((b, at_b))) = (rail_points(&g.rail_a), rail_points(&g.rail_b)) else {
        return false;
    };
    let (la, lb) = (at_a[at_a.len() - 1], at_b[at_b.len() - 1]);
    // The rungs as lengths along the rails, as the stitch engine uses them.
    let mut inner: Vec<(f64, f64)> = g
        .rungs
        .iter()
        .map(|(pa, pb)| (rail_project(&a, &at_a, *pa), rail_project(&b, &at_b, *pb)))
        .collect();
    inner.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut rungs = vec![(0.0, 0.0)];
    for r in inner {
        let last = rungs[rungs.len() - 1];
        if r.0 > last.0 + 1e-6 && r.1 > last.1 + 1e-6 && r.0 < la - 1e-6 && r.1 < lb - 1e-6 {
            rungs.push(r);
        }
    }
    rungs.push((la, lb));
    // A pair along the outline (the edge of a flat end) is not outside.
    let on_outline = |p: Point| {
        rings
            .iter()
            .any(|r| (0..r.len()).any(|i| p.distance_to_segment(r[i], r[(i + 1) % r.len()]) < 1e-6))
    };
    let inside = |p: Point| rings.iter().filter(|r| region::ring_contains(r, p)).count() % 2 == 1 || on_outline(p);
    let crosses_edge = |p: Point, q: Point| {
        rings
            .iter()
            .any(|r| (0..r.len()).any(|i| spine::segments_cross(p, q, r[i], r[(i + 1) % r.len()])))
    };
    let (mut bad, mut total) = (0usize, 0usize);
    let mut widths: Vec<f64> = Vec::new();
    for w in rungs.windows(2) {
        let n = ((((w[1].0 - w[0].0) + (w[1].1 - w[0].1)) / 2.0 / CHECK_STEP_MM).ceil() as usize).max(1);
        for q in 0..n {
            let f = q as f64 / n as f64;
            let pa = rail_at(&a, &at_a, w[0].0 + f * (w[1].0 - w[0].0));
            let pb = rail_at(&b, &at_b, w[0].1 + f * (w[1].1 - w[0].1));
            total += 1;
            widths.push(pa.distance(pb));
            if pa.distance(pb) > 1e-6 && (!inside(pa.midpoint(pb)) || crosses_edge(pa, pb)) {
                bad += 1;
            }
        }
    }
    if total == 0 || bad as f64 > MAX_BAD * total as f64 {
        return false;
    }
    widths.sort_by(f64::total_cmp);
    let median = widths[widths.len() / 2];
    if widths[widths.len() - 1] > MAX_WIDTH_RATIO * median.max(0.5) {
        return false;
    }
    match area {
        Some(shape) => {
            let mut poly = a.clone();
            poly.extend(b.iter().rev());
            region::ring_signed_area(&poly).abs() >= MIN_COVER * shape
        }
        None => true,
    }
}

/// The fill angle of the shortest stitches across the shape (`rings`,
/// even-odd): the angle, in steps of 15°, with the shortest mean length of
/// the lines across the shape at that angle, by area (a long line counts
/// for the area that it covers).
fn shortest_angle(rings: &[Vec<Point>]) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for k in 0..12 {
        let deg = 15.0 * f64::from(k);
        let (s, c) = emb_geom::math::sin_cos_deg(deg);
        // Turned so that the lines at `deg` are level: u along them, v across.
        let turned: Vec<Vec<(f64, f64)>> = rings
            .iter()
            .map(|r| r.iter().map(|p| (p.x * c + p.y * s, -p.x * s + p.y * c)).collect())
            .collect();
        let (lo, hi) = turned
            .iter()
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.1), hi.max(p.1))
            });
        let (mut sum, mut count) = (0.0, 0.0);
        let mut v = lo + 0.5;
        let mut xs: Vec<f64> = Vec::new();
        while v < hi {
            xs.clear();
            for r in &turned {
                for i in 0..r.len() {
                    let (a, b) = (r[i], r[(i + 1) % r.len()]);
                    if (a.1 > v) != (b.1 > v) {
                        xs.push(a.0 + (v - a.1) * (b.0 - a.0) / (b.1 - a.1));
                    }
                }
            }
            xs.sort_by(f64::total_cmp);
            for c in xs.as_chunks::<2>().0 {
                sum += (c[1] - c[0]) * (c[1] - c[0]);
                count += c[1] - c[0];
            }
            v += 1.0;
        }
        if count > 0.0 && sum / count < best.0 - 1e-9 {
            best = (sum / count, deg);
        }
    }
    best.1
}

/// The objects in an order where each one is the nearest (by the middle of
/// its box) to the one before, from the first one.
fn nearest_first(mut kinds: Vec<ObjectKind>) -> Vec<ObjectKind> {
    let middle = |k: &ObjectKind| k.control_bbox().map_or(Point::ZERO, |b| b.center());
    let mut out = Vec::with_capacity(kinds.len());
    let Some(first) = kinds.first() else {
        return out;
    };
    let mut at = middle(first);
    while !kinds.is_empty() {
        let i = (0..kinds.len())
            .min_by(|&i, &j| {
                middle(&kinds[i])
                    .distance(at)
                    .total_cmp(&middle(&kinds[j]).distance(at))
            })
            .unwrap_or(0);
        let k = kinds.remove(i);
        at = middle(&k);
        out.push(k);
    }
    out
}

/// The outline of an embroidery object as a vector, in `color`: areas get
/// a fill, lines a stroke. `None` for stitch objects and vectors.
pub fn to_vector(kind: &ObjectKind, color: Rgb) -> Option<ObjectKind> {
    let (path, style) = match kind {
        ObjectKind::Running { path, .. } => (path.clone(), VectorStyle::stroked(color)),
        ObjectKind::Lettering(_) | ObjectKind::Fill { .. } | ObjectKind::Satin { .. } | ObjectKind::Applique { .. } => {
            (area_outline(kind), VectorStyle::filled(color))
        }
        ObjectKind::Stitches { .. }
        | ObjectKind::Vector { .. }
        | ObjectKind::CrossStitch(_)
        | ObjectKind::Bling(_)
        | ObjectKind::Sketch(_) => {
            return None;
        }
    };
    (!path.subpaths().is_empty()).then_some(ObjectKind::Vector { path, style })
}

/// The outline of an object as vectors in the color of its thread, as
/// [`to_vector`]: lettering with letters in threads of their own gives one
/// vector for each thread, in the order in which they first sew (ADR 0297).
pub fn object_vectors(o: &crate::DesignObject, color_of: &dyn Fn(crate::ThreadId) -> Rgb) -> Vec<ObjectKind> {
    if let ObjectKind::Lettering(l) = &o.kind
        && let Some(blocks) = l.color_blocks(o.thread)
    {
        let mut of_thread: Vec<(crate::ThreadId, Vec<Path>)> = Vec::new();
        for (t, letters) in &blocks {
            let paths = letters.iter().flat_map(|x| &x.parts).map(area_outline);
            match of_thread.iter_mut().find(|x| x.0 == *t) {
                Some(x) => x.1.extend(paths),
                None => of_thread.push((*t, paths.collect())),
            }
        }
        return of_thread
            .into_iter()
            .map(|(t, paths)| (Path::joined(&paths), VectorStyle::filled(color_of(t))))
            .filter(|(path, _)| !path.subpaths().is_empty())
            .map(|(path, style)| ObjectKind::Vector { path, style })
            .collect();
    }
    to_vector(&o.kind, color_of(o.thread)).into_iter().collect()
}

/// The outline of an area object as closed subpaths (even-odd).
pub fn area_outline(kind: &ObjectKind) -> Path {
    // Closed copies of the subpaths of the outlines and the holes.
    let closed = |paths: Vec<&Path>| -> Path {
        let subs: Vec<Path> = Path::joined(paths).subpaths().into_iter().map(Path::closed).collect();
        Path::joined(&subs)
    };
    match kind {
        ObjectKind::Fill { outer, holes, .. } => closed(std::iter::once(outer).chain(holes).collect()),
        ObjectKind::Applique { pieces, .. } => closed(
            pieces
                .iter()
                .flat_map(|pc| std::iter::once(&pc.outer).chain(&pc.holes))
                .collect(),
        ),
        ObjectKind::Satin { geometry, .. } => {
            let flat = |p: &Path| p.flatten(FLATTEN_TOL_MM).into_iter().next();
            match (flat(&geometry.rail_a), flat(&geometry.rail_b)) {
                // A ring column: two closed rails.
                (Some(a), Some(b)) if a.closed && b.closed => {
                    Path::joined([&Path::polygon(&a.points), &Path::polygon(&b.points)])
                }
                (Some(a), Some(b)) => {
                    let pts: Vec<Point> = a.points.iter().chain(b.points.iter().rev()).copied().collect();
                    Path::polygon(&pts)
                }
                _ => Path::new(),
            }
        }
        ObjectKind::Lettering(l) => {
            let parts: Vec<Path> = l.parts().map(area_outline).collect();
            Path::joined(&parts)
        }
        ObjectKind::Running { .. }
        | ObjectKind::Stitches { .. }
        | ObjectKind::Vector { .. }
        | ObjectKind::CrossStitch(_)
        | ObjectKind::Bling(_)
        | ObjectKind::Sketch(_) => Path::new(),
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::BBox;

    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A wavy band (a tester's thin line, the audit of P24): the middle line
    /// y = 1.5 sin(2 pi x / 5) for x from 0 to 20, 0.66 mm wide, with a point
    /// 1.5 mm out at each end (at (-1.5, 0) and (21.5, 0)).
    fn wave_band() -> Vec<Point> {
        use std::f64::consts::PI;
        let n: usize = 240;
        let mid = |k: usize| {
            let x = 20.0 * k as f64 / n as f64;
            Point::new(x, 1.5 * emb_geom::math::sin(2.0 * PI * x / 5.0))
        };
        let side = |s: f64| -> Vec<Point> {
            (0..=n)
                .map(|k| {
                    let (a, b) = (mid(k.saturating_sub(1)), mid((k + 1).min(n)));
                    let d = (b - a).normalized().unwrap();
                    mid(k) + Point::new(-d.y, d.x) * (0.33 * s)
                })
                .collect()
        };
        let mut ring = vec![Point::new(-1.5, 0.0)];
        ring.extend(side(1.0));
        ring.push(Point::new(21.5, 0.0));
        ring.extend(side(-1.0).into_iter().rev());
        ring
    }

    /// Convert to Satin of a thin wavy band: one column from point to point.
    /// (A tester's wavy line lost both ends: the column stopped 1.6 mm from
    /// each point.)
    #[test]
    fn a_thin_wavy_band_is_one_column_from_point_to_point() {
        let fill = ObjectKind::Fill {
            outer: Path::polygon(&wave_band()),
            holes: Vec::new(),
            params: crate::FillParams::default(),
        };
        let made = rebuild(&fill, ConvertTo::Satin, &CurrentProperties::default()).unwrap();
        let [ObjectKind::Satin { geometry, .. }] = made.as_slice() else {
            panic!("{made:?}")
        };
        let rail = |p: &Path| p.flatten(0.05).into_iter().next().unwrap().points;
        let (a, b) = (rail(&geometry.rail_a), rail(&geometry.rail_b));
        let ends = [a[0], a[a.len() - 1], b[0], b[b.len() - 1]];
        for tip in [p(-1.5, 0.0), p(21.5, 0.0)] {
            let near = ends.iter().map(|e| e.distance(tip)).fold(f64::INFINITY, f64::min);
            assert!(near < 0.4, "the column ends {near:.2} mm from {tip:?}");
        }
    }

    fn ring() -> Path {
        Path::joined([
            &Path::rect(BBox::new(p(0.0, 0.0), p(40.0, 40.0))),
            &Path::rect(BBox::new(p(10.0, 10.0), p(30.0, 30.0))),
        ])
    }

    #[test]
    fn closed_shapes_become_one_fill_with_holes() {
        let mut path = ring();
        // A second shape with no close command counts as closed.
        path.cmds.extend(
            Path::new()
                .move_to(p(50.0, 0.0))
                .line_to(p(60.0, 0.0))
                .line_to(p(60.0, 10.0))
                .cmds,
        );
        let kinds = from_vector(&path, ConvertTo::Fill, &CurrentProperties::default(), 3.0);
        assert_eq!(kinds.len(), 1, "one vector, one fill");
        let ObjectKind::Fill { outer, holes, .. } = &kinds[0] else {
            panic!()
        };
        assert_eq!(holes.len(), 1);
        let outers = outer.subpaths();
        assert_eq!(outers.len(), 2);
        assert!(outers.iter().all(Path::is_closed));
    }

    #[test]
    fn outline_is_one_line_and_open_paths_make_columns() {
        let line = Path::new().move_to(p(0.0, 0.0)).line_to(p(30.0, 0.0));
        let path = Path::joined([&ring(), &line]);
        let c = CurrentProperties::default();
        let out = from_vector(&path, ConvertTo::Outline, &c, 3.0);
        assert_eq!(out.len(), 1);
        assert!(matches!(&out[0], ObjectKind::Running { path, .. } if path.subpaths().len() == 3));
        let satin = from_vector(&line, ConvertTo::Satin, &c, 4.0);
        let ObjectKind::Satin { geometry, .. } = &satin[0] else {
            panic!()
        };
        let b = geometry
            .rail_a
            .control_bbox()
            .unwrap()
            .union(geometry.rail_b.control_bbox().unwrap());
        assert!(
            (b.height() - 4.0).abs() < 1e-6 && (b.width() - 30.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn a_closed_bar_becomes_a_turning_column_along_its_length() {
        let bar = Path::rect(BBox::new(p(0.0, 0.0), p(40.0, 6.0)));
        let kinds = from_vector(&bar, ConvertTo::Satin, &CurrentProperties::default(), 3.0);
        assert_eq!(kinds.len(), 1);
        let ObjectKind::Satin { geometry, .. } = &kinds[0] else {
            panic!()
        };
        assert!(geometry.rungs.len() >= 10);
        // The angle lines go across the bar (the short way).
        for (a, b) in &geometry.rungs {
            assert!((a.x - b.x).abs() < 1.0 && (a.y - b.y).abs() > 5.0, "{a:?} {b:?}");
        }
    }

    /// A C shape: a ring sector round (50, 50), radii 20 and 30, open on the right.
    fn c_shape() -> Path {
        let arc = |r: f64, from: f64, to: f64| -> Vec<Point> {
            (0..=56)
                .map(|i| {
                    let a = (from + (to - from) * f64::from(i) / 56.0).to_radians();
                    p(50.0 + r * a.cos(), 50.0 + r * a.sin())
                })
                .collect()
        };
        let mut pts = arc(30.0, 40.0, 320.0);
        pts.extend(arc(20.0, 320.0, 40.0));
        Path::polygon(&pts)
    }

    #[test]
    fn a_c_shape_becomes_a_turning_column_that_stays_inside() {
        let kinds = from_vector(&c_shape(), ConvertTo::Satin, &CurrentProperties::default(), 3.0);
        assert_eq!(kinds.len(), 1);
        let ObjectKind::Satin { geometry, .. } = &kinds[0] else {
            panic!("{:?}", kinds[0].type_name())
        };
        // The stitch angle lines go across the C (from the outer edge to
        // the inner edge), all round it.
        assert!(geometry.rungs.len() > 40, "{}", geometry.rungs.len());
        // (The lines at the very ends can meet the end edges.)
        let n = geometry.rungs.len();
        for (a, b) in &geometry.rungs[2..n - 2] {
            let r = |q: &Point| q.distance(p(50.0, 50.0));
            let (ra, rb) = (r(a), r(b));
            assert!(ra.max(rb) > 29.0 && ra.min(rb) < 21.0, "{a:?} {b:?}");
            let m = a.midpoint(*b);
            assert!((r(&m) - 25.0).abs() < 1.5, "{m:?}");
        }
    }

    #[test]
    fn a_shape_with_one_hole_becomes_a_ring_column() {
        // An O: two circles.
        let circle = |r: f64| {
            let pts: Vec<Point> = (0..72)
                .map(|i| {
                    let a = (5.0 * f64::from(i)).to_radians();
                    p(r * emb_geom::math::cos(a), r * emb_geom::math::sin(a))
                })
                .collect();
            Path::polygon(&pts)
        };
        let o = Path::joined([&circle(30.0), &circle(20.0)]);
        let kinds = from_vector(&o, ConvertTo::Satin, &CurrentProperties::default(), 3.0);
        // One object: the hole is not sewn over by a second column.
        assert_eq!(kinds.len(), 1);
        let ObjectKind::Satin { geometry, .. } = &kinds[0] else {
            panic!()
        };
        assert!(geometry.rail_a.is_closed() && geometry.rail_b.is_closed());
        for (a, b) in &geometry.rungs {
            assert!(
                (a.length() - 30.0).abs() < 0.5 && (b.length() - 20.0).abs() < 0.5,
                "{a:?} {b:?}"
            );
        }
    }

    #[test]
    fn a_fill_rebuilds_as_a_ring_column_and_back() {
        // A ring as a tatami fill (the owner's report of 2026-12-07: with the
        // satin fill type, all its stitches went at one angle).
        let circle = |r: f64| {
            let pts: Vec<Point> = (0..72)
                .map(|i| {
                    let a = (5.0 * f64::from(i)).to_radians();
                    p(r * emb_geom::math::cos(a), r * emb_geom::math::sin(a))
                })
                .collect();
            Path::polygon(&pts)
        };
        let c = CurrentProperties::default();
        let fill = ObjectKind::Fill {
            outer: circle(30.0),
            holes: vec![circle(24.0)],
            params: c.fill.clone(),
        };
        let made = rebuild(&fill, ConvertTo::Satin, &c).expect("a ring column");
        assert_eq!(made.len(), 1);
        let ObjectKind::Satin { geometry, .. } = &made[0] else {
            panic!("{}", made[0].type_name())
        };
        // Each stitch goes across the ring, from edge to edge: along a radius.
        assert!(geometry.rungs.len() > 20);
        for (a, b) in &geometry.rungs {
            assert!((a.cross(*b) / (a.length() * b.length())).abs() < 0.02, "{a:?} {b:?}");
        }
        // The column back to a fill and to an outline; a fill is a fill.
        let back = rebuild(&made[0], ConvertTo::Fill, &c).expect("a fill");
        assert!(matches!(&back[..], [ObjectKind::Fill { holes, .. }] if holes.len() == 1));
        assert!(matches!(
            rebuild(&fill, ConvertTo::Outline, &c).as_deref(),
            Some([ObjectKind::Running { .. }])
        ));
        assert!(rebuild(&fill, ConvertTo::Fill, &c).is_none());
        // A fill that no column sews well (an E) stays as it is.
        let e = Path::polygon(&[
            p(20.0, 15.0),
            p(80.0, 15.0),
            p(80.0, 30.0),
            p(40.0, 30.0),
            p(40.0, 42.0),
            p(70.0, 42.0),
            p(70.0, 57.0),
            p(40.0, 57.0),
            p(40.0, 70.0),
            p(80.0, 70.0),
            p(80.0, 85.0),
            p(20.0, 85.0),
        ]);
        let e_fill = ObjectKind::Fill {
            outer: e,
            holes: Vec::new(),
            params: c.fill.clone(),
        };
        assert!(rebuild(&e_fill, ConvertTo::Satin, &c).is_none());
        // A line makes a fill of its closed shape, and no satin.
        let line = ObjectKind::Running {
            path: circle(10.0),
            params: Default::default(),
        };
        assert!(rebuild(&line, ConvertTo::Satin, &c).is_none());
        assert!(matches!(
            rebuild(&line, ConvertTo::Fill, &c).as_deref(),
            Some([ObjectKind::Fill { .. }])
        ));
    }

    /// A fill whose hole goes out of its outer ring (a crescent drawn as a
    /// circle with a hole): its satins cover the area that the fill sews,
    /// and they do not overlap (two satins, one over the other, before).
    #[test]
    fn a_hole_out_of_its_ring_makes_satins_that_do_not_overlap() {
        let circle = |cx: f64, r: f64| {
            let pts: Vec<Point> = (0..72)
                .map(|i| {
                    let a = (5.0 * f64::from(i)).to_radians();
                    p(cx + r * emb_geom::math::cos(a), r * emb_geom::math::sin(a))
                })
                .collect();
            Path::polygon(&pts)
        };
        let c = CurrentProperties::default();
        let fill = ObjectKind::Fill {
            outer: circle(0.0, 20.0),
            holes: vec![circle(8.0, 18.0)],
            params: c.fill.clone(),
        };
        let made = rebuild(&fill, ConvertTo::Satin, &c).expect("satins");
        let regions: Vec<Vec<region::Region>> = made
            .iter()
            .map(|k| {
                let rings: Vec<Vec<Point>> = area_outline(k)
                    .flatten(FLATTEN_TOL_MM)
                    .into_iter()
                    .map(|l| l.points)
                    .collect();
                region::fill_nonzero(&rings)
            })
            .collect();
        let area = |rs: &[region::Region]| -> f64 {
            rs.iter()
                .map(|r| {
                    region::ring_signed_area(&r.outer).abs()
                        - r.holes.iter().map(|h| region::ring_signed_area(h).abs()).sum::<f64>()
                })
                .sum()
        };
        for (i, a) in regions.iter().enumerate() {
            for b in &regions[i + 1..] {
                let both = area(&region::intersection(a, b));
                assert!(both < 1.0, "{both} mm² of two satins overlap");
            }
        }
        // The crescent on the left and the part of the hole out of the
        // circle on the right, as the fill sews them.
        let rings: Vec<Vec<Point>> = area_outline(&fill)
            .flatten(FLATTEN_TOL_MM)
            .into_iter()
            .map(|l| l.points)
            .collect();
        let sewn = area(&region::even_odd_crossings(&rings).expect("the rings cross"));
        let covered: f64 = regions.iter().map(|r| area(r)).sum();
        assert!((covered - sewn).abs() < 0.02 * sewn, "{covered} of {sewn} mm²");
    }

    #[test]
    fn a_complex_shape_becomes_a_satin_fill() {
        // An E: no column sews it well.
        let e = Path::polygon(&[
            p(20.0, 15.0),
            p(80.0, 15.0),
            p(80.0, 30.0),
            p(40.0, 30.0),
            p(40.0, 42.0),
            p(70.0, 42.0),
            p(70.0, 57.0),
            p(40.0, 57.0),
            p(40.0, 70.0),
            p(80.0, 70.0),
            p(80.0, 85.0),
            p(20.0, 85.0),
        ]);
        let c = CurrentProperties::default();
        let kinds = from_vector(&e, ConvertTo::Satin, &c, 3.0);
        assert_eq!(kinds.len(), 1);
        let ObjectKind::Fill { params, .. } = &kinds[0] else {
            panic!("{}", kinds[0].type_name())
        };
        assert!(matches!(
            params.pattern,
            FillPattern::Columns {
                column: ColumnPattern::Satin
            }
        ));
        assert_eq!(params.spacing_mm, c.satin.spacing_mm);
    }

    #[test]
    fn new_objects_go_nearest_first() {
        let line = |x: f64| Path::new().move_to(p(x, 0.0)).line_to(p(x, 10.0));
        let path = Path::joined([&line(0.0), &line(50.0), &line(10.0), &line(40.0)]);
        let kinds = from_vector(&path, ConvertTo::Satin, &CurrentProperties::default(), 3.0);
        let xs: Vec<f64> = kinds
            .iter()
            .map(|k| k.control_bbox().unwrap().center().x.round())
            .collect();
        assert_eq!(xs, vec![0.0, 10.0, 40.0, 50.0]);
    }

    #[test]
    fn embroidery_back_to_vector() {
        let red = Rgb(200, 0, 0);
        let fill = from_vector(&ring(), ConvertTo::Fill, &CurrentProperties::default(), 3.0).remove(0);
        let Some(ObjectKind::Vector { path, style }) = to_vector(&fill, red) else {
            panic!()
        };
        assert_eq!(style, VectorStyle::filled(red));
        assert_eq!(path.subpaths().len(), 2);
        // And again to a fill: the same shape.
        let again = from_vector(&path, ConvertTo::Fill, &CurrentProperties::default(), 3.0);
        assert_eq!(again, vec![fill]);
        let line = ObjectKind::Running {
            path: Path::new().move_to(p(0.0, 0.0)).line_to(p(5.0, 0.0)),
            params: Default::default(),
        };
        assert!(
            matches!(to_vector(&line, red), Some(ObjectKind::Vector { style, .. }) if style == VectorStyle::stroked(red))
        );
        let column = from_vector(
            &Path::new().move_to(p(0.0, 0.0)).line_to(p(20.0, 0.0)),
            ConvertTo::Satin,
            &CurrentProperties::default(),
            4.0,
        )
        .remove(0);
        let Some(ObjectKind::Vector { path, .. }) = to_vector(&column, red) else {
            panic!()
        };
        let b = path.control_bbox().unwrap();
        assert!((b.width() - 20.0).abs() < 1e-6 && (b.height() - 4.0).abs() < 1e-6);
    }
}
