//! Curved fill types (P5 Milestone 2): contour, offset, spiral, island
//! coil, radial, maze and Florentine.
//!
//! Not a port. Each type follows what public embroidery documentation says
//! it looks like, and common digitizing practice:
//!
//! - Offset: rings inside the edge, the first half a row in, then one row
//!   apart, sewn from the edge to the middle. Holes get rings too.
//! - Spiral: as offset, but each ring blends into the next ring while it
//!   goes round, so the line is one continuous spiral. Where the inside
//!   splits into parts or has holes, the rest is sewn as offset rings.
//! - Maze: a spiral two rows apart to the middle, then a second spiral back
//!   out between its rows. The line is open and ends near its start.
//! - Island coil: rings of coil loops, each ring as wide as the spacing.
//! - Contour: the outline is cut into two sides at its first and last
//!   points along the fill angle. Each line keeps a fraction of the way
//!   from one side to the other, as on a contour column.
//! - Radial: lines from a center point (by default the middle of the box
//!   round the shape) to the edge. A line starts where it
//!   is one spacing from its neighbors, so the lines do not crowd at the
//!   center: line `k` with `2^z` as its largest power-of-two factor starts
//!   at `spacing · n / (2π · 2^z)` for `n` lines.
//! - Florentine: tatami rows that bend like a guide line. The shape is
//!   sheared so that the guide becomes straight, filled with tatami, and
//!   sheared back, so the rows keep the tatami pattern.
//!
//! Only `sqrt`, `sin`, `cos` and `atan2` from `emb_geom::math` are used (ADR 0003).

use emb_geom::math::{cos, sin, sin_cos_deg};
use emb_geom::region::Region;
use emb_geom::{Path, Point, Polyline, Transform};
use emb_model::{ColumnPattern, FillParams, FillPattern, PatternLayout, SatinGeometry, SatinParams, Underlay};

use crate::density::Rows;
use crate::fill::{Tatami, sew_tatami};
use crate::object::FILL_STAGGERS;
use crate::running;
use crate::travel::{Sewer, Shape, Travel};

/// Smallest row spacing that the generator accepts, in mm.
const MIN_SPACING_MM: f64 = 0.2;
/// Most rings of an offset, spiral or maze fill.
const MAX_LEVELS: usize = 1000;
/// Most lines of a radial fill.
const MAX_RAYS: usize = 1 << 13;
/// Coil rings are this fraction of the spacing wide, so they do not touch.
const COIL_WIDTH: f64 = 0.85;
/// The guide of a Florentine fill and the edge of the shape are sampled this often, in mm.
const WARP_STEP_MM: f64 = 0.5;

/// Sews the top stitching of a fill of any type but tatami.
pub fn sew(shape: &Shape, p: &FillParams, entry: Point, sewer: &mut Sewer) {
    let spacing = p.spacing_mm.max(MIN_SPACING_MM);
    let len = p.stitch_length_mm.max(running::MIN_SETTING_MM);
    if let Some(whole) = rows_of_whole(p).filter(|w| covers(w, shape)) {
        return sew_part(shape, &whole, p, entry, sewer);
    }
    let layout = p.active_layout();
    match &p.pattern {
        FillPattern::Tatami => {}
        FillPattern::Offset | FillPattern::Spiral | FillPattern::Maze if has_own_rings(&layout) => {
            own_rings(shape, p, &layout, spacing, len, entry, sewer);
        }
        FillPattern::Offset => {
            let levels = Rows::of(p).pick(levels(shape, spacing, 0.5, 1.0));
            for l in loops_of(&levels, entry, len) {
                sew_line(sewer, &l);
            }
        }
        FillPattern::Spiral => {
            for l in spiral(&Rows::of(p).pick(levels(shape, spacing, 0.5, 1.0)), entry, len) {
                sew_line(sewer, &l);
            }
        }
        FillPattern::Maze => {
            let inward = spiral(&levels(shape, spacing, 0.5, 2.0), entry, len);
            let at = inward.last().and_then(|l| l.last().copied()).unwrap_or(entry);
            let mut outer = levels(shape, spacing, 1.5, 2.0);
            outer.reverse();
            for l in inward.iter().chain(spiral(&outer, at, len).iter()) {
                sew_line(sewer, l);
            }
        }
        FillPattern::IslandCoil => island_coil(shape, spacing, len, sewer),
        FillPattern::Contour if p.even_density => {
            crate::even::contour(shape, &middles(shape, p.angle_deg), spacing, len, entry, sewer);
        }
        FillPattern::Contour => contour(shape, p, spacing, len, sewer),
        FillPattern::Radial { center } if p.even_density => {
            let pts = shape.rings().flatten().copied();
            if let Some(c) = center.or(emb_geom::BBox::from_points(pts).map(|b| b.center())) {
                crate::even::radial(shape, c, spacing, len, entry, sewer);
            }
        }
        FillPattern::Radial { center } => radial(shape, *center, spacing, len, sewer),
        FillPattern::Florentine { guide } if p.even_density => {
            crate::rings::guided(shape, std::slice::from_ref(guide), p, spacing, len, entry, sewer);
        }
        FillPattern::Florentine { guide } => florentine(shape, p, guide, entry, sewer),
        FillPattern::Tartan { sett, color } => crate::tartan::tartan(shape, p, sett, *color, entry, sewer),
        FillPattern::Meander { tile } => crate::meander::meander(shape, *tile, p.angle_deg, spacing, len, entry, sewer),
        FillPattern::Circular { center } => crate::rings::circular(shape, *center, p, spacing, len, entry, sewer),
        FillPattern::Guided { guides } => crate::rings::guided(shape, guides, p, spacing, len, entry, sewer),
        FillPattern::Columns { .. }
        | FillPattern::Square
        | FillPattern::DoubleSquare { .. }
        | FillPattern::String
        | FillPattern::CrossStitch { .. }
        | FillPattern::Stipple { .. }
        | FillPattern::FlexiSplit { .. }
        | FillPattern::Laydown { .. }
        | FillPattern::Mesh { .. } => crate::textures::sew(shape, p, entry, sewer),
        // Sewn as tatami rows (`object::fill_runs`).
        FillPattern::ProgramSplit { .. } | FillPattern::UserSplit { .. } | FillPattern::Gradient { .. } => {}
        FillPattern::Motif { motif, more, .. } => {
            crate::motifs::fill(shape, p, motif, more.second.as_ref(), more.whole, sewer);
        }
    }
}

/// The shape whose rows a part of a fill sews (`FillParams::whole`), if its
/// density changes.
fn rows_of_whole(p: &FillParams) -> Option<Shape> {
    let (outer, holes) = p.whole.as_deref()?;
    if !p.has_curve_profile() || matches!(Rows::of(p), Rows::All) {
        return None;
    }
    let flat = |q: &Path| q.flatten(crate::object::FLATTEN_TOL_MM);
    let holes: Vec<Polyline> = holes.iter().flat_map(flat).collect();
    let whole = Shape::new(&flat(outer), &holes);
    let cut = with_hole(&whole, p);
    Some(cut.unwrap_or(whole)).filter(|s| !s.is_empty())
}

/// `false` if `shape` goes out of `whole` (a part that the user made larger):
/// the rows of the whole do not cover it.
fn covers(whole: &Shape, shape: &Shape) -> bool {
    let area = |r: &[Region]| r.iter().map(Region::area).sum::<f64>();
    let out = emb_geom::region::difference(&shape.regions, &whole.regions);
    area(&out) <= (area(&shape.regions) * 0.002).max(0.5)
}

/// Sews the rows of the whole fill that are in its part `shape`.
fn sew_part(shape: &Shape, whole: &Shape, p: &FillParams, entry: Point, sewer: &mut Sewer) {
    let travel = Travel::new(whole);
    let mut all = Sewer::new(&travel, crate::object::TRAVEL_LEN_MM);
    let own = FillParams {
        whole: None,
        ..p.clone()
    };
    // (Not from the entry of the part: all parts have the same rows.)
    let first = whole.rings().flatten().next().copied().unwrap_or(entry);
    sew(whole, &own, first, &mut all);
    let mut parts = Vec::new();
    for (run, travel) in all.finish_with_travel() {
        let mut from = 0;
        for r in travel {
            if r.start > from {
                parts.extend(clip(&run[from..=r.start], shape));
            }
            from = from.max(r.end);
        }
        if from + 1 < run.len() {
            parts.extend(clip(&run[from..], shape));
        }
    }
    let near = 2.0 * p.spacing_mm.max(MIN_SPACING_MM) + p.stitch_length_mm;
    sewer.track_sewn();
    crate::rings::sew_nearest(parts, entry, near, sewer);
}

/// Goes to the start of `line` the shortest way, then sews it.
pub(crate) fn sew_line(sewer: &mut Sewer, line: &[Point]) {
    if let Some((&first, rest)) = line.split_first() {
        sewer.step_to(first);
        sewer.stitch(rest.iter().copied());
    }
}

/// The regions of one inset level, as (outer ring, holes).
type Level = Vec<(Vec<Point>, Vec<Vec<Point>>)>;

/// The rings of the shape moved in by `(first + k · every) · spacing`, for
/// k = 0, 1, ...: for each level, the regions as (outer, holes).
fn levels(shape: &Shape, spacing: f64, first: f64, every: f64) -> Vec<Level> {
    let mut out = Vec::new();
    for k in 0..MAX_LEVELS {
        let inset = shape.inset(spacing * (first + every * k as f64));
        if inset.is_empty() {
            break;
        }
        out.push(
            inset
                .regions
                .iter()
                .map(|r| (r.outer.clone(), r.holes.clone()))
                .collect(),
        );
    }
    out
}

/// The rings of the pattern have a place, a size or a turn of their own.
fn has_own_rings(l: &PatternLayout) -> bool {
    l.center.is_some() || l.size_percent != 100.0 || l.turn_deg != 0.0
}

/// Offset, spiral and maze with a layout of their own (ADR 0320): the
/// outline of the shape, at the size and the turn of the layout with its
/// middle on the center, is one ring. The other rings are inside and outside
/// of it, one row apart, so the density is the same in all of the shape. The
/// parts of the rings in the shape sew.
fn own_rings(
    shape: &Shape,
    p: &FillParams,
    l: &PatternLayout,
    spacing: f64,
    len: f64,
    entry: Point,
    sewer: &mut Sewer,
) {
    let outers: Vec<Vec<Point>> = shape.regions.iter().map(|r| r.outer.clone()).collect();
    let Some(middle) = emb_model::layout::middle_of(&outers) else {
        return;
    };
    let center = crate::rings::not_too_far(l.center.unwrap_or(middle), middle);
    let k = l.size_percent / 100.0;
    let t = Transform::translate(-middle.x, -middle.y)
        .then(Transform::rotate_deg(l.turn_deg))
        .then(Transform::scale(k, k))
        .then(Transform::translate(center.x, center.y));
    let core = Shape {
        regions: outers
            .iter()
            .map(|o| Region::new(o.iter().map(|q| t.apply(*q)).collect(), Vec::new()))
            .collect(),
    };
    // Rings go outward as far as the farthest point of the shape.
    let near = |q: Point| {
        if core.regions.iter().any(|r| r.contains(q)) {
            return 0.0;
        }
        core.rings()
            .flat_map(|r| (0..r.len()).map(|i| q.distance_to_segment(r[i], r[(i + 1) % r.len()])))
            .fold(f64::INFINITY, f64::min)
    };
    let reach = outers.iter().flatten().map(|q| near(*q)).fold(0.0, f64::max);
    if !reach.is_finite() {
        return;
    }
    // Pattern and shape do not meet: only the rings that come to the shape.
    let clear = if emb_geom::region::intersection(&shape.regions, &core.regions).is_empty() {
        let edge = |r: &[Point], q: Point| {
            (0..r.len())
                .map(|i| q.distance_to_segment(r[i], r[(i + 1) % r.len()]))
                .fold(f64::INFINITY, f64::min)
        };
        let to_core = outers.iter().flatten().map(|q| near(*q)).fold(f64::INFINITY, f64::min);
        let from_core = core.rings().flatten().flat_map(|q| outers.iter().map(|r| edge(r, *q)));
        from_core.fold(to_core, f64::min)
    } else {
        0.0
    };
    let rings = |first: f64, every: f64| {
        let spacing = spacing.max((reach - clear) / (MAX_LEVELS as f64 / 2.0));
        let outside = (reach / (spacing * every)).ceil() as i64;
        let mut out: Vec<Level> = Vec::new();
        for i in (-outside..).take(MAX_LEVELS) {
            let inset = core.inset(spacing * (first + every * i as f64));
            if inset.is_empty() || (clear > 0.0 && spacing * (first + every * (i - 2) as f64) > -clear) {
                break;
            }
            out.push(inset.regions.into_iter().map(|r| (r.outer, r.holes)).collect());
        }
        out
    };
    let lines = match p.pattern {
        FillPattern::Offset => loops_of(&Rows::of(p).pick(rings(0.5, 1.0)), entry, len),
        FillPattern::Spiral => spiral(&Rows::of(p).pick(rings(0.5, 1.0)), entry, len),
        _ => {
            let inward = spiral(&rings(0.5, 2.0), entry, len);
            let at = inward.last().and_then(|l| l.last().copied()).unwrap_or(entry);
            let mut outer = rings(1.5, 2.0);
            outer.reverse();
            inward.into_iter().chain(spiral(&outer, at, len)).collect()
        }
    };
    let mut parts = Vec::new();
    for line in &lines {
        let mut pieces = clip(line, shape);
        // A ring that is cut starts at any of its points: the part before
        // that point goes on in the part after it.
        if line.first() == line.last()
            && pieces.len() > 1
            && pieces[0].first() == line.first()
            && pieces[pieces.len() - 1].last() == line.last()
        {
            let first = pieces.remove(0);
            if let Some(last) = pieces.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
        parts.extend(pieces);
    }
    sewer.track_sewn();
    crate::rings::sew_nearest(parts, entry, 2.0 * spacing + len, sewer);
}

/// The shape with the round hole in the middle of its pattern (ADR 0320).
/// `None`: no hole.
pub(crate) fn with_hole(shape: &Shape, p: &FillParams) -> Option<Shape> {
    let l = p.active_layout();
    if l.hole_mm <= 0.0 {
        return None;
    }
    let outers: Vec<Vec<Point>> = shape.regions.iter().map(|r| r.outer.clone()).collect();
    let center = match (&p.pattern, l.center) {
        (_, Some(c)) => c,
        (FillPattern::Radial { .. } | FillPattern::Circular { .. }, None) => {
            emb_geom::BBox::from_points(outers.iter().flatten().copied())?.center()
        }
        _ => emb_model::layout::middle_of(&outers)?,
    };
    let disc: Vec<Point> = (0..HOLE_POINTS)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(HOLE_POINTS);
            center + Point::new(cos(a), sin(a)) * (l.hole_mm / 2.0)
        })
        .collect();
    let mut regions = emb_geom::region::difference(&shape.regions, &[Region::new(disc, Vec::new())]);
    regions.retain(|r| r.area() > 1e-6);
    Some(Shape { regions })
}

/// The points of the edge of a hole.
const HOLE_POINTS: u32 = 72;

/// A closed ring as needle points about `len` apart, starting at the
/// ring point nearest to `at` and ending there again.
fn ring_from(ring: &[Point], at: Point, len: f64) -> Vec<Point> {
    let mut pts = ring.to_vec();
    pts.dedup();
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 3 {
        return pts;
    }
    let start = nearest(&pts, at);
    pts.rotate_left(start);
    running::running_points(
        &Polyline {
            points: pts,
            closed: true,
        },
        len,
    )
}

fn nearest(pts: &[Point], at: Point) -> usize {
    (0..pts.len())
        .min_by(|&i, &j| pts[i].distance(at).total_cmp(&pts[j].distance(at)))
        .unwrap_or(0)
}

/// All rings of all levels as closed loops, from the edge to the middle;
/// each loop starts near the end of the loop before it.
fn loops_of(levels: &[Level], entry: Point, len: f64) -> Vec<Vec<Point>> {
    let mut at = entry;
    let mut out = Vec::new();
    for level in levels {
        let mut rings: Vec<&Vec<Point>> = level.iter().flat_map(|(o, h)| std::iter::once(o).chain(h)).collect();
        while !rings.is_empty() {
            // The ring with the point nearest to the needle next.
            let i = (0..rings.len())
                .min_by(|&i, &j| {
                    let d = |r: &Vec<Point>| r[nearest(r, at)].distance(at);
                    d(rings[i]).total_cmp(&d(rings[j]))
                })
                .unwrap_or(0);
            let l = ring_from(rings.remove(i), at, len);
            if let Some(&last) = l.last() {
                at = last;
            }
            out.push(l);
        }
    }
    out
}

/// A closed ring, from its point nearest to `at`, with the length along it.
struct Loop {
    pts: Vec<Point>,
    at: Vec<f64>,
}

impl Loop {
    fn new(ring: &[Point], from: Point) -> Loop {
        let mut pts = ring.to_vec();
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        let start = nearest(&pts, from);
        pts.rotate_left(start);
        pts.push(pts[0]);
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        Loop { pts, at }
    }

    fn len(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    fn point(&self, s: f64) -> Point {
        let s = s.clamp(0.0, self.len());
        let i = self.at.partition_point(|&l| l <= s).clamp(1, self.pts.len() - 1);
        let seg = self.at[i] - self.at[i - 1];
        let t = if seg > 0.0 { (s - self.at[i - 1]) / seg } else { 0.0 };
        self.pts[i - 1].lerp(self.pts[i], t)
    }
}

/// A spiral through the levels while each level is one ring with no
/// holes: each turn blends from its ring to the next ring. The rest are
/// separate loops. Returns the lines in sew order.
fn spiral(levels: &[Level], entry: Point, len: f64) -> Vec<Vec<Point>> {
    let single = |k: usize| levels.get(k).is_some_and(|l| l.len() == 1 && l[0].1.is_empty());
    let mut line: Vec<Point> = Vec::new();
    let mut at = entry;
    let mut k = 0;
    while single(k) && single(k + 1) {
        let a = Loop::new(&levels[k][0].0, at);
        let b = Loop::new(&levels[k + 1][0].0, a.pts[0]);
        if a.len() <= 0.0 || b.len() <= 0.0 {
            break;
        }
        // Enough points for the longer ring of the two (a maze goes outward).
        let n = ((a.len().max(b.len()) / len).ceil() as usize).max(8);
        for i in 0..n {
            let t = i as f64 / n as f64;
            line.push(a.point(t * a.len()).lerp(b.point(t * b.len()), t));
        }
        at = b.pts[0];
        k += 1;
    }
    let mut out = Vec::new();
    if !line.is_empty() {
        // The last turn goes round the last ring of the spiral.
        let last = ring_from(&levels[k][0].0, at, len);
        at = last.last().copied().unwrap_or(at);
        line.extend(last);
        line.dedup();
        out.push(line);
        k += 1;
    }
    out.extend(loops_of(levels.get(k..).unwrap_or(&[]), at, len));
    out
}

fn ring_path(ring: &[Point]) -> Option<Path> {
    let (&first, rest) = ring.split_first()?;
    Some(
        rest.iter()
            .fold(Path::new().move_to(first), |p, q| p.line_to(*q))
            .close(),
    )
}

fn island_coil(shape: &Shape, spacing: f64, len: f64, sewer: &mut Sewer) {
    let params = SatinParams {
        spacing_mm: len,
        pull_compensation_mm: 0.0,
        underlay: Underlay::None,
        ..SatinParams::with_pattern(ColumnPattern::Coil)
    };
    let mut at = sewer.needle().unwrap_or_default();
    for level in levels(shape, spacing, 0.5, 1.0) {
        for (outer, holes) in &level {
            for ring in std::iter::once(outer).chain(holes) {
                let Some(path) = ring_path(ring) else { continue };
                let g = SatinGeometry::from_centerline(&path, spacing * COIL_WIDTH);
                if let Some(pts) = crate::satin::satin(&g, &params, at, None) {
                    at = pts.last().copied().unwrap_or(at);
                    sew_line(sewer, &pts);
                }
            }
        }
    }
}

/// The parts of `line` inside the shape. A stitch whose middle is outside
/// is cut out; the cut ends are on the edge.
pub(crate) fn clip(line: &[Point], shape: &Shape) -> Vec<Vec<Point>> {
    let inside = |p: Point| shape.regions.iter().any(|r| r.contains(p));
    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    for w in line.windows(2) {
        // Cut the stitch where it crosses an edge.
        let mut ts: Vec<f64> = vec![0.0, 1.0];
        for ring in shape.rings() {
            for i in 0..ring.len() {
                if let Some(t) = cross(w[0], w[1], ring[i], ring[(i + 1) % ring.len()]) {
                    ts.push(t);
                }
            }
        }
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        for tw in ts.windows(2) {
            let (a, b) = (w[0].lerp(w[1], tw[0]), w[0].lerp(w[1], tw[1]));
            if inside(a.midpoint(b)) {
                if cur.last() != Some(&a) {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur = vec![a];
                }
                cur.push(b);
            } else if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Where segment `p`–`q` crosses segment `a`–`b`, as a fraction of `p`–`q`.
fn cross(p: Point, q: Point, a: Point, b: Point) -> Option<f64> {
    let r = q - p;
    let s = b - a;
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (a - p).cross(s) / den;
    let u = (a - p).cross(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Point pairs across the region, from its first to its last point along the
/// angle.
fn across(region: &Region, angle_deg: f64) -> Option<Vec<(Point, Point)>> {
    let (s, c) = sin_cos_deg(angle_deg);
    let (a, b) = crate::textures::halves(&region.outer, Point::new(c, s))?;
    let poly = |v: &[Point]| v[1..].iter().fold(Path::new().move_to(v[0]), |p, q| p.line_to(*q));
    let g = SatinGeometry {
        rail_a: poly(&a),
        rail_b: poly(&b),
        rungs: Vec::new(),
    };
    Some(crate::satin::Column::new(&g)?.pairs(0.2))
}

/// The middle line of each region of a contour fill, and the most width.
fn middles(shape: &Shape, angle_deg: f64) -> Vec<(Vec<Point>, f64)> {
    (shape.regions.iter())
        .map(|region| {
            let pairs = across(region, angle_deg).unwrap_or_default();
            let width = pairs.iter().map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            (pairs.iter().map(|(a, b)| a.midpoint(*b)).collect(), width)
        })
        .collect()
}

fn contour(shape: &Shape, p: &FillParams, spacing: f64, len: f64, sewer: &mut Sewer) {
    for region in &shape.regions {
        let Some(pairs) = across(region, p.angle_deg) else {
            continue;
        };
        for (i, mut line) in Rows::of(p)
            .pick(crate::column::contour_lines(&pairs, spacing, len))
            .into_iter()
            .enumerate()
        {
            if i % 2 == 1 {
                line.reverse();
            }
            for piece in clip(&line, shape) {
                sew_line(sewer, &piece);
            }
        }
    }
}

/// The largest power of two that divides `k` (for k > 0).
fn power_of_two_factor(k: usize) -> usize {
    1 << k.trailing_zeros()
}

fn radial(shape: &Shape, center: Option<Point>, spacing: f64, len: f64, sewer: &mut Sewer) {
    let pts: Vec<Point> = shape.rings().flatten().copied().collect();
    let Some(bbox) = emb_geom::BBox::from_points(pts.iter().copied()) else {
        return;
    };
    let c = center.unwrap_or(bbox.center());
    let reach = pts.iter().map(|p| p.distance(c)).fold(0.0, f64::max) + 1.0;
    let want = (std::f64::consts::TAU * reach / spacing).ceil().max(8.0) as usize;
    let n = want.next_power_of_two().min(MAX_RAYS);
    for k in 0..n {
        let th = std::f64::consts::TAU * k as f64 / n as f64;
        let u = Point::new(cos(th), sin(th));
        let inner = if k == 0 {
            0.0
        } else {
            spacing * n as f64 / (std::f64::consts::TAU * power_of_two_factor(k) as f64)
        };
        if inner >= reach {
            continue;
        }
        let ray = [c + u * inner, c + u * reach];
        let mut pieces = clip(&ray, shape);
        if k % 2 == 1 {
            // Every second line is sewn toward the center.
            pieces.reverse();
            for p in &mut pieces {
                p.reverse();
            }
        }
        for piece in pieces {
            let line = Polyline {
                points: piece,
                closed: false,
            };
            sew_line(sewer, &running::running_points(&line, len));
        }
    }
}

/// The guide as a height over its chord: points (x, y) in the frame of the
/// chord (x along it), sorted by x, with the parts that turn back left out.
struct Guide {
    origin: Point,
    along: Point,
    side: Point,
    xs: Vec<f64>,
    ys: Vec<f64>,
}

impl Guide {
    fn new(guide: &[Point]) -> Option<Guide> {
        let (first, last) = (*guide.first()?, *guide.last()?);
        let along = (last - first).normalized()?;
        let side = Point::new(-along.y, along.x);
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for p in guide {
            let x = (*p - first).dot(along);
            if xs.last().is_none_or(|&l| x > l + 1e-6) {
                xs.push(x);
                ys.push((*p - first).dot(side));
            }
        }
        (xs.len() >= 2).then_some(Guide {
            origin: first,
            along,
            side,
            xs,
            ys,
        })
    }

    /// The height of the guide at `x`; constant past its ends.
    fn y(&self, x: f64) -> f64 {
        let i = self.xs.partition_point(|&l| l <= x);
        if i == 0 {
            return self.ys[0];
        }
        if i >= self.xs.len() {
            return self.ys[self.ys.len() - 1];
        }
        let t = (x - self.xs[i - 1]) / (self.xs[i] - self.xs[i - 1]);
        self.ys[i - 1] + t * (self.ys[i] - self.ys[i - 1])
    }

    /// Shears `p` so that the guide becomes straight.
    fn flat(&self, p: Point) -> Point {
        let x = (p - self.origin).dot(self.along);
        p - self.side * self.y(x)
    }

    fn bent(&self, p: Point) -> Point {
        let x = (p - self.origin).dot(self.along);
        p + self.side * self.y(x)
    }
}

/// Points along a closed ring, no more than `step` apart.
pub(crate) fn densify(ring: &[Point], step: f64) -> Vec<Point> {
    let mut out = Vec::new();
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let n = (a.distance(b) / step).ceil().max(1.0) as usize;
        out.extend((0..n).map(|k| a.lerp(b, k as f64 / n as f64)));
    }
    out
}

fn florentine(shape: &Shape, p: &FillParams, guide: &[Point], entry: Point, sewer: &mut Sewer) {
    let rows = |angle_deg: f64| Tatami {
        spacing_mm: p.spacing_mm.max(MIN_SPACING_MM),
        angle_deg,
        stitch_len_mm: p.stitch_length_mm,
        pull_comp_mm: p.pull_compensation_mm,
        staggers: FILL_STAGGERS,
        split: crate::fill::RowSplit {
            accordion: p.active_accordion().cloned(),
            share: p.active_share().copied(),
            ..crate::fill::RowSplit::default()
        },
    };
    let Some(g) = Guide::new(guide) else {
        // No guide: straight rows at the fill angle.
        sew_tatami(shape, &rows(p.angle_deg), entry, None, sewer);
        return;
    };
    let line = |r: &[Point]| Polyline {
        points: densify(r, WARP_STEP_MM).into_iter().map(|q| g.flat(q)).collect(),
        closed: true,
    };
    let (outers, holes): (Vec<Polyline>, Vec<Polyline>) = (
        shape.regions.iter().map(|r| line(&r.outer)).collect(),
        shape
            .regions
            .iter()
            .flat_map(|r| r.holes.iter().map(|h| line(h)))
            .collect(),
    );
    let flat = Shape::new(&outers, &holes);
    let travel = Travel::new(&flat);
    let mut flat_sewer = Sewer::new(&travel, crate::object::TRAVEL_LEN_MM);
    let angle = emb_geom::math::to_degrees(emb_geom::math::atan2(g.along.y, g.along.x));
    if p.active_share().is_some() {
        // The rows of a layer of a blend do not hide the travel below them.
        flat_sewer.track_sewn();
    }
    sew_tatami(&flat, &rows(angle), g.flat(entry), None, &mut flat_sewer);
    for (run, travel) in flat_sewer.finish_with_travel() {
        let pts: Vec<Point> = run.into_iter().map(|q| g.bent(q)).collect();
        sew_line(sewer, &pts);
        sewer.mark_travel(pts.len(), &travel);
    }
}

#[cfg(test)]
mod tests {
    use emb_model::FillPattern;

    use super::*;

    fn square(size: f64) -> Shape {
        let pts = vec![
            Point::new(0.0, 0.0),
            Point::new(size, 0.0),
            Point::new(size, size),
            Point::new(0.0, size),
        ];
        Shape::new(
            &[Polyline {
                points: pts,
                closed: true,
            }],
            &[],
        )
    }

    fn sewn(shape: &Shape, pattern: FillPattern) -> Vec<Vec<Point>> {
        let travel = Travel::new(shape);
        let mut sewer = Sewer::new(&travel, 3.0);
        let p = FillParams::default().with_pattern(pattern);
        sew(shape, &p, Point::ZERO, &mut sewer);
        sewer.finish()
    }

    fn inside(shape: &Shape, runs: &[Vec<Point>]) -> bool {
        let grown = shape.inset(-0.05);
        runs.iter()
            .flatten()
            .all(|q| grown.regions.iter().any(|r| r.contains(*q)))
    }

    #[test]
    fn every_type_stays_inside_and_covers_the_middle() {
        let shape = square(20.0);
        let curved = FillPattern::all().into_iter().filter(|p| {
            matches!(
                p,
                FillPattern::Contour
                    | FillPattern::Offset
                    | FillPattern::Spiral
                    | FillPattern::IslandCoil
                    | FillPattern::Radial { .. }
                    | FillPattern::Maze
                    | FillPattern::Florentine { .. }
                    | FillPattern::Tartan { .. }
                    | FillPattern::Meander { .. }
                    | FillPattern::Circular { .. }
                    | FillPattern::Guided { .. }
            )
        });
        for pattern in curved {
            let runs = sewn(&shape, pattern.clone());
            let pts: Vec<Point> = runs.iter().flatten().copied().collect();
            assert!(pts.len() > 50, "{pattern:?}: {}", pts.len());
            assert!(inside(&shape, &runs), "{pattern:?}");
            // Some needle point within 1.5 mm of the middle.
            let mid = Point::new(10.0, 10.0);
            let near = pts.iter().map(|q| q.distance(mid)).fold(f64::INFINITY, f64::min);
            assert!(near < 1.5, "{pattern:?}: {near}");
        }
    }

    /// An own layout keeps the rings one row apart in all of the shape, and
    /// a hole has no stitches in it (P31, ADR 0320).
    #[test]
    fn own_rings_cover_the_shape_and_leave_the_hole_free() {
        let shape = square(30.0);
        for pattern in [FillPattern::Offset, FillPattern::Spiral, FillPattern::Maze] {
            let mut p = FillParams::default().with_pattern(pattern.clone());
            p.spacing_mm = 1.0;
            p.layout = PatternLayout {
                center: Some(Point::new(8.0, 8.0)),
                size_percent: 40.0,
                turn_deg: 30.0,
                hole_mm: 6.0,
            };
            let cut = with_hole(&shape, &p).expect("a hole");
            let travel = Travel::new(&cut);
            let mut sewer = Sewer::new(&travel, 3.0);
            sew(&cut, &p, Point::ZERO, &mut sewer);
            let runs = sewer.finish();
            assert!(inside(&cut, &runs), "{pattern:?}");
            let near = |q: Point| {
                runs.iter()
                    .flat_map(|r| r.windows(2))
                    .map(|w| q.distance_to_segment(w[0], w[1]))
                    .fold(f64::INFINITY, f64::min)
            };
            for i in 0..29 {
                for j in 0..29 {
                    let q = Point::new(1.0 + f64::from(i), 1.0 + f64::from(j));
                    let from = q.distance(Point::new(8.0, 8.0));
                    if from < 2.0 {
                        assert!(near(q) > 0.8, "{pattern:?} {q:?}");
                    } else if from > 4.0 {
                        assert!(near(q) < 1.2, "{pattern:?} {q:?}: {}", near(q));
                    }
                }
            }
        }
    }

    #[test]
    fn spiral_is_one_line() {
        let runs = sewn(&square(20.0), FillPattern::Spiral);
        assert_eq!(runs.len(), 1);
        // No stitch longer than the stitch length (and a little for corners).
        assert!(runs[0].windows(2).all(|w| w[0].distance(w[1]) < 3.0));
    }

    #[test]
    fn offset_rings_are_a_row_apart() {
        let shape = square(20.0);
        let runs = sewn(&shape, FillPattern::Offset);
        let pts: Vec<Point> = runs.iter().flatten().copied().collect();
        // Rings at 0.2, 0.6, 1.0 ... mm from the left edge (x along y = 10).
        let mut xs: Vec<i64> = pts
            .iter()
            .filter(|q| (q.y - 10.0).abs() < 2.0 && q.x < 5.0)
            .map(|q| (q.x * 10.0).round() as i64)
            .collect();
        xs.sort_unstable();
        xs.dedup();
        assert!(xs.starts_with(&[2, 6, 10]), "{xs:?}");
    }

    #[test]
    fn maze_ends_near_its_start() {
        let runs = sewn(&square(30.0), FillPattern::Maze);
        let (first, last) = (runs[0][0], *runs.last().unwrap().last().unwrap());
        assert!(first.distance(last) < 6.0, "{first:?} {last:?}");
    }

    #[test]
    fn radial_lines_meet_at_the_center() {
        let c = Point::new(10.0, 10.0);
        let runs = sewn(&square(20.0), FillPattern::Radial { center: Some(c) });
        let pts: Vec<Point> = runs.iter().flatten().copied().collect();
        let near = pts.iter().filter(|q| q.distance(c) < 1.0).count();
        let far = pts.iter().filter(|q| q.distance(c) > 9.0).count();
        // Few lines reach the center; many reach the edge.
        assert!(near > 0 && near * 10 < far, "{near} {far}");
    }

    #[test]
    fn contour_lines_skip_holes() {
        let hole = Polyline {
            points: vec![
                Point::new(8.0, 8.0),
                Point::new(12.0, 8.0),
                Point::new(12.0, 12.0),
                Point::new(8.0, 12.0),
            ],
            closed: true,
        };
        let outer = Polyline {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(20.0, 0.0),
                Point::new(20.0, 20.0),
                Point::new(0.0, 20.0),
            ],
            closed: true,
        };
        let shape = Shape::new(&[outer], &[hole]);
        let runs = sewn(&shape, FillPattern::Contour);
        let pts: Vec<Point> = runs.iter().flatten().copied().collect();
        assert!(pts.len() > 100);
        // Stitches do not cross the hole (only travel along its edge).
        let crossing = runs
            .iter()
            .flat_map(|r| r.windows(2))
            .filter(|w| {
                let m = w[0].midpoint(w[1]);
                m.x > 8.2 && m.x < 11.8 && m.y > 8.2 && m.y < 11.8
            })
            .count();
        assert_eq!(crossing, 0);
    }

    #[test]
    fn florentine_rows_follow_the_guide() {
        let shape = square(30.0);
        // A guide that rises 6 mm in the middle.
        let guide = vec![Point::new(0.0, 15.0), Point::new(15.0, 9.0), Point::new(30.0, 15.0)];
        let runs = sewn(&shape, FillPattern::Florentine { guide });
        assert!(inside(&shape, &runs));
        // The longest stitches of each row are near the slope of the guide,
        // not horizontal: many stitches have a clear vertical part.
        let sloped = runs
            .iter()
            .flat_map(|r| r.windows(2))
            .filter(|w| {
                let d = w[1] - w[0];
                d.length() > 1.0 && (d.y / d.length()).abs() > 0.2
            })
            .count();
        assert!(sloped > 100, "{sloped}");
        let flat = sewn(&shape, FillPattern::Florentine { guide: Vec::new() });
        assert!(!flat.is_empty());
    }

    /// A center very far away (a damaged file) gives rows over the shape, at
    /// the density of the others.
    #[test]
    fn own_rings_with_a_center_very_far_away_cover_the_shape() {
        let shape = square(20.0);
        let mm = |x: f64| -> f64 {
            let mut p = FillParams::default().with_pattern(FillPattern::Spiral);
            p.set_center(Some(Point::new(x, 10.0)));
            let travel = Travel::new(&shape);
            let mut sewer = Sewer::new(&travel, 3.0);
            sew(&shape, &p, Point::ZERO, &mut sewer);
            let runs = sewer.finish();
            assert!(inside(&shape, &runs));
            let long = |l: &Vec<Point>| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
            runs.iter().map(long).sum()
        };
        let near = mm(9.0);
        for x in [1e5, 1e9, 1e12] {
            assert!((mm(x) / near - 1.0).abs() < 0.25, "{x}: {} {near}", mm(x));
        }
    }
}
