//! Curved fills with even density (P31 Milestone 5, ADR 0324): contour,
//! radial, guided and Florentine fills whose rows are one spacing apart in
//! all of the shape.
//!
//! - Rows that follow one line (the middle line of a contour fill, a guide
//!   line): the lines at half a spacing, one and a half and so on from it.
//!   The distance is measured square to the line, so the rows never come
//!   closer together, as copies of the line that only move do.
//! - Rows between two guide lines: where the guides come together, fewer rows
//!   go on. The rows have an order (the middle one, the quarters, the
//!   eighths …), and a row sews where the way between the guides is wide
//!   enough for its place in that order.
//! - Radial: the lines have the same order round the center, and each line
//!   starts at the radius where the circle has room for it.

use emb_geom::math::{cos, sin};
use emb_geom::path::simplify;
use emb_geom::region::{self, Join, Region, offset, offset_lines};
use emb_geom::{Point, Polyline};

use crate::curves::{clip, densify};
use crate::object::FILL_STAGGERS;
use crate::rings::{extended, nearest_first, phased, sew_in_order};
use crate::travel::{Sewer, Shape};

/// A trim counts as this much travel, mm.
const TRIM_MM: f64 = 10.0;
/// The ways to sew a fill are compared for at most this many parts (the time).
const MAX_COMPARED: usize = 1000;
/// Most rows of a fill. With more, the spacing gets larger.
const MAX_ROWS: usize = 4000;
/// Guide lines are sampled this often, mm.
const STEP_MM: f64 = 0.5;
/// The line that the rows follow is this near to the line of the shape, mm.
const LINE_TOL_MM: f64 = 0.05;
/// Each row is this near to its exact place against the row before, mm.
const ROW_TOL_MM: f64 = 0.002;
/// Most points of the way on past the end of a guide line.
const MAX_POINTS: usize = 4000;

/// The place of row `k` in the order middle, quarters, eighths …: 1/2, 1/4,
/// 3/4, 1/8, 5/8 … So the first rows of the order are far apart, however many
/// there are.
fn place(k: usize) -> f64 {
    let (mut k, mut f, mut out) = (k, 0.5, 0.0);
    while k > 0 {
        if k & 1 == 1 {
            out += f;
        }
        k >>= 1;
        f /= 2.0;
    }
    out
}

/// How far the shape goes from `line`. (The farthest point can be between
/// two corners of the shape, so its edge is sampled.)
fn reach(shape: &Shape, line: &[Point]) -> f64 {
    let near = |q: Point| {
        line.windows(2)
            .map(|w| q.distance_to_segment(w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    };
    shape
        .rings()
        .flat_map(|r| densify(r, STEP_MM * 2.0))
        .map(near)
        .fold(0.0, f64::max)
        + STEP_MM
}

/// The parts of a closed line in the shape. A part that goes over the start
/// of the line is one part.
fn clip_ring(ring: &[Point], shape: &Shape) -> Vec<Vec<Point>> {
    let mut line = ring.to_vec();
    line.extend(ring.first());
    let mut parts = clip(&line, shape);
    if parts.len() > 1 && parts[0].first() == line.first() && parts[parts.len() - 1].last() == line.last() {
        let first = parts.remove(0);
        if let Some(last) = parts.last_mut() {
            last.extend(first.into_iter().skip(1));
        }
    }
    parts
}

/// A ring with no more points than it needs.
fn simplify_ring(ring: &[Point]) -> Vec<Point> {
    let mut line = ring.to_vec();
    line.extend(ring.first());
    let mut out = simplify(&line, ROW_TOL_MM);
    out.pop();
    if out.len() < 3 { ring.to_vec() } else { out }
}

/// The parts of the lines at `first`, `first + spacing` … from `line`, in the
/// shape.
fn parallels(shape: &Shape, line: &[Point], first: f64, spacing: f64) -> Vec<Vec<Point>> {
    let reach = reach(shape, line);
    if !reach.is_finite() {
        return Vec::new();
    }
    let spacing = spacing.max(reach / MAX_ROWS as f64);
    let center = [Polyline {
        points: simplify(line, LINE_TOL_MM),
        closed: false,
    }];
    let mut out = Vec::new();
    let mut d = first;
    let mut area = offset_lines(&center, first, Join::Round);
    while d < reach && !area.is_empty() {
        for r in &area {
            for ring in std::iter::once(&r.outer).chain(&r.holes) {
                out.extend(clip_ring(ring, shape));
            }
        }
        // Each row from the row before: a line with many corners far away
        // from a row has no work any more.
        let fine: Vec<Region> = (area.iter())
            .map(|r| {
                let ring = |r: &Vec<Point>| simplify_ring(r);
                Region::new(ring(&r.outer), r.holes.iter().map(ring).collect())
            })
            .collect();
        area = offset(&fine, spacing, Join::Round);
        d += spacing;
    }
    out
}

/// Needle points along the parts, moved a quarter of a stitch from one part
/// to the next. Each of `ways` has all parts, in the order of the rows. They
/// sew in that order or nearest first, from the entry or from the first or
/// the last row: the way with the least travel between the parts.
fn sew_parts(ways: impl IntoIterator<Item = Vec<Vec<Point>>>, spacing: f64, len: f64, entry: Point, sewer: &mut Sewer) {
    let near = 2.0 * spacing + len;
    let from = sewer.needle().unwrap_or(entry);
    let ends = |p: &Vec<Point>| (p[0], p[p.len() - 1]);
    let mut best: Option<(f64, Sewer)> = None;
    for parts in ways {
        let parts = needle_points(parts, spacing, len);
        let (Some(first), Some(last)) = (parts.first().map(ends), parts.last().map(ends)) else {
            continue;
        };
        let starts = [from, first.0, first.1, last.0, last.1];
        let mut orders: Vec<Vec<(usize, bool)>> = starts.iter().map(|at| nearest_first(&parts, *at)).collect();
        let n = parts.len();
        for back in [false, true] {
            let mut at = from;
            let row = |k: usize| {
                let i = if back { n - 1 - k } else { k };
                let (a, b) = ends(&parts[i]);
                let rev = b.distance(at) < a.distance(at);
                at = if rev { a } else { b };
                (i, rev)
            };
            orders.push((0..n).map(row).collect());
        }
        // The travel longer than a step to the next row. (With no needle in
        // the shape, the first part has none.)
        let mut least = f64::INFINITY;
        let mut found = None;
        for order in orders {
            let mut at = sewer.needle();
            let mut all = 0.0;
            for &(i, rev) in &order {
                let (a, b) = ends(&parts[i]);
                let (a, b) = if rev { (b, a) } else { (a, b) };
                all += at.map_or(0.0, |at| at.distance(a)).max(near) - near;
                at = Some(b);
            }
            if all < least {
                least = all;
                found = Some(order);
            }
        }
        // The real travel goes round the sewn rows.
        let Some(order) = found else { continue };
        let mut sewn = sewer.clone();
        sewn.track_sewn();
        sew_in_order(parts, &order, near, 5.0 * spacing, &mut sewn);
        let (long, runs) = sewn.path_mm();
        let cost = long + runs as f64 * TRIM_MM;
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, sewn));
        }
        if n > MAX_COMPARED {
            break;
        }
    }
    if let Some((_, sewn)) = best {
        *sewer = sewn;
    }
}

fn needle_points(parts: Vec<Vec<Point>>, spacing: f64, len: f64) -> Vec<Vec<Point>> {
    let staggers = FILL_STAGGERS as usize;
    parts
        .into_iter()
        // A shorter part is only a dot.
        .filter(|p| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() >= spacing.min(0.5))
        .enumerate()
        .map(|(k, p)| phased(&p, len, (k % staggers) as f64 / staggers as f64 * len))
        .filter(|p| p.len() > 1)
        .collect()
}

/// The rows of a fill along its middle line.
pub fn contour(shape: &Shape, middles: &[(Vec<Point>, f64)], spacing: f64, len: f64, entry: Point, sewer: &mut Sewer) {
    let mut parts = Vec::new();
    for (region, (line, width)) in shape.regions.iter().zip(middles) {
        if line.len() < 2 {
            continue;
        }
        let one = Shape {
            regions: vec![region.clone()],
        };
        // Straight on at the ends, so the rows do not turn round there.
        parts.extend(parallels(
            &one,
            &extended(line, width + spacing),
            spacing / 2.0,
            spacing,
        ));
    }
    sew_parts([parts], spacing, len, entry, sewer);
}

/// Lines from the center to the edge, as many as there is room for at each
/// radius.
pub fn radial(shape: &Shape, c: Point, spacing: f64, len: f64, entry: Point, sewer: &mut Sewer) {
    let reach = shape.rings().flatten().map(|p| p.distance(c)).fold(0.0, f64::max) + 1.0;
    let spacing = spacing.max(std::f64::consts::TAU * reach / (2 * MAX_ROWS) as f64);
    let step = spacing / std::f64::consts::TAU;
    let n = (reach / step).ceil() as usize;
    let mut rays: Vec<(f64, f64)> = (0..n).map(|k| (place(k), step * k as f64)).collect();
    rays.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = Vec::new();
    for (f, inner) in rays {
        let a = f * std::f64::consts::TAU;
        let u = Point::new(cos(a), sin(a));
        parts.extend(clip(&[c + u * inner, c + u * reach], shape));
    }
    sew_parts([parts], spacing, len, entry, sewer);
}

/// `true` if `p` is on the side of `line` that `side` points to.
fn on_side(p: Point, line: &[Point], side: Point) -> bool {
    let near = line.windows(2).min_by(|a, b| {
        p.distance_to_segment(a[0], a[1])
            .total_cmp(&p.distance_to_segment(b[0], b[1]))
    });
    near.is_some_and(|w| {
        let d = w[1] - w[0];
        d.cross(p - w[0]) * d.cross(side) > 0.0
    })
}

/// A guide line with its straight ways on past both its ends, all with the
/// same count of points: the ways on, the line, the ways on.
struct Extended {
    points: Vec<Point>,
    /// The first and the last point of the line itself.
    line: (usize, usize),
}

impl Extended {
    fn new(line: &[Point], ext: f64) -> Extended {
        let n = line.len();
        let steps = ((ext / CAP_STEP_MM).ceil() as usize).clamp(1, MAX_POINTS);
        let way = |from: Point, before: Point| {
            let d = (from - before).normalized().unwrap_or(Point::ZERO) * (ext / steps as f64);
            (1..=steps).map(move |i| from + d * i as f64)
        };
        let mut points: Vec<Point> = way(line[0], line[1]).collect();
        points.reverse();
        points.extend_from_slice(line);
        points.extend(way(line[n - 1], line[n - 2]));
        Extended {
            points,
            line: (steps, steps + n - 1),
        }
    }

    /// The points of the way on at the start, of the line, and of the way on
    /// at the end; the parts share their ends.
    fn parts(&self) -> [std::ops::RangeInclusive<usize>; 3] {
        let (a, b) = self.line;
        [0..=a, a..=b, b..=self.points.len() - 1]
    }
}

/// The way on past the end of a guide has a point this often, mm.
const CAP_STEP_MM: f64 = 1.0;

/// The area of the shape without `done`. (The edge of an area that is only
/// nearly the edge of the shape leaves slivers: they are no area.)
fn without(shape: &Shape, done: &[Region]) -> Shape {
    if done.is_empty() {
        return shape.clone();
    }
    let mut regions = region::difference(&shape.regions, done);
    regions.retain(|r| !offset(std::slice::from_ref(r), -0.1, Join::Miter).is_empty());
    Shape { regions }
}

/// Rows along the guide lines `lines` (in order across them, all in one
/// direction and with the same count of points; `side` points from the first
/// to the last).
///
/// Each place of the shape has the rows of one area only: between two guides,
/// between the straight ways on past their ends, or outside of the first or
/// the last guide. In the ring between two long arcs, the ways on go across
/// the ring again (the review of P31: three layers there).
pub fn guided(
    shape: &Shape,
    lines: &[Vec<Point>],
    side: Point,
    spacing: f64,
    len: f64,
    entry: Point,
    sewer: &mut Sewer,
) {
    let Some(b) = emb_geom::BBox::from_points(shape.rings().flatten().copied()) else {
        return;
    };
    let ext = Point::new(b.width(), b.height()).length() + len;
    if lines.len() == 1 {
        let parts = parallels(shape, &extended(&lines[0], ext), spacing / 2.0, spacing);
        return sew_parts([parts], spacing, len, entry, sewer);
    }
    let lines: Vec<Extended> = lines.iter().map(|l| Extended::new(l, ext)).collect();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return;
    };
    // The areas, the lines themselves first.
    let mut done: Vec<Region> = Vec::new();
    let mut areas: Vec<[Shape; 3]> = vec![Default::default(); lines.len() - 1];
    let mut ends: [Shape; 3] = Default::default();
    for part in [1, 0, 2] {
        // Of a guide itself.
        ends[part] = if part == 1 {
            shape.clone()
        } else {
            without(shape, &done)
        };
        for (area, w) in areas.iter_mut().zip(lines.windows(2)) {
            area[part] = without(shape, &done);
            let mut ring = w[0].points[w[0].parts()[part].clone()].to_vec();
            ring.extend(w[1].points[w[1].parts()[part].clone()].iter().rev());
            done = region::union(&done, &region::fill_nonzero(&[ring]));
        }
    }
    // The guides are rows; past the first and the last one, the rows follow
    // it at its outer side.
    let outside = without(shape, &done);
    let outer = |line: &Extended, side: Point| {
        if outside.is_empty() {
            return Vec::new();
        }
        let mut rows = parallels(&outside, &line.points, spacing, spacing);
        rows.retain(|p| on_side(p[p.len() / 2], &line.points, side));
        rows
    };
    let mut before = outer(first, side * -1.0);
    before.reverse();
    let after = outer(last, side);
    // Where the guides come together, rows end in the shape. Two rows cut in
    // the middle go there and back at both ends with less travel.
    let ways = [None, Some(len)].into_iter().map(|cut| {
        let mut parts = before.clone();
        for (i, l) in lines.iter().enumerate() {
            parts.extend(clip_parts(&l.points, 0, l, &ends));
            if let Some(next) = lines.get(i + 1) {
                between(l, next, &areas[i], spacing, cut, &mut parts);
            }
        }
        parts.extend(after.iter().cloned());
        parts
    });
    sew_parts(ways, spacing, len, entry, sewer);
}

/// The parts of the row `row` (its first point is point `from` of the
/// guides) in the areas of the three parts of the guides. A row that goes on
/// from one area into the next is one part.
fn clip_parts(row: &[Point], from: usize, of: &Extended, areas: &[Shape; 3]) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = Vec::new();
    for (r, area) in of.parts().into_iter().zip(areas) {
        let (a, b) = ((*r.start()).max(from), (*r.end()).min(from + row.len() - 1));
        if a >= b || area.is_empty() {
            continue;
        }
        let Some(line) = near_box(&row[a - from..=b - from], area) else {
            continue;
        };
        let mut new = clip(line, area);
        if let (Some(l), Some(f)) = (out.last_mut(), new.first())
            && l[l.len() - 1].distance(f[0]) < 1e-6
        {
            l.extend(new.remove(0).into_iter().skip(1));
        }
        out.append(&mut new);
    }
    out
}

/// The line without its ends that are away from the box of the shape: the
/// ways on past the guides are long. `None`: all of it is away.
fn near_box<'a>(line: &'a [Point], shape: &Shape) -> Option<&'a [Point]> {
    let b = emb_geom::BBox::from_points(shape.rings().flatten().copied())?.expand(1e-6);
    let near = |w: &[Point]| {
        w[0].x.min(w[1].x) <= b.max.x
            && w[0].x.max(w[1].x) >= b.min.x
            && w[0].y.min(w[1].y) <= b.max.y
            && w[0].y.max(w[1].y) >= b.min.y
    };
    let first = line.windows(2).position(near)?;
    let last = line.windows(2).rposition(near)?;
    Some(&line[first..last + 2])
}

/// The rows between two guides. `cut`: each row is cut near the middle of the
/// guides, a quarter of this length on from one row to the next, so the cuts
/// make no line.
fn between(
    a: &Extended,
    b: &Extended,
    areas: &[Shape; 3],
    spacing: f64,
    cut: Option<f64>,
    parts: &mut Vec<Vec<Point>>,
) {
    let (of, a, b) = (a, &a.points, &b.points);
    let n = a.len();
    // How many rows have room at each place: the way between the guides,
    // square to the middle of them.
    let mid = |i: usize| a[i].midpoint(b[i]);
    let room: Vec<f64> = (0..n)
        .map(|i| {
            let along = (mid((i + 1).min(n - 1)) - mid(i.saturating_sub(1))).normalized();
            let d = b[i] - a[i];
            along.map_or(d.length(), |u| u.cross(d).abs()) / spacing
        })
        .collect();
    let most = (room.iter().copied().fold(0.0, f64::max).ceil() as usize).min(MAX_ROWS);
    let mut rows: Vec<(f64, usize)> = (1..most).map(|k| (place(k), k)).collect();
    rows.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (first, last) = of.line;
    let long: f64 = a[first..=last].windows(2).map(|w| w[0].distance(w[1])).sum();
    let step = cut.map(|c| (c / 4.0 / (long / (last - first).max(1) as f64).max(1e-9)) as usize);
    for (nth, (f, k)) in rows.into_iter().enumerate() {
        let at = step.map(|s| ((first + last) / 2 + (nth % 4) * s).min(last));
        let mut row: Vec<Point> = Vec::new();
        for i in 0..=n {
            if at == Some(i) && row.len() > 1 && i < n && room[i] > k as f64 {
                row.push(a[i].lerp(b[i], f));
                parts.extend(clip_parts(&row, i + 1 - row.len(), of, areas));
                row.clear();
            }
            if i < n && room[i] > k as f64 {
                row.push(a[i].lerp(b[i], f));
            } else {
                if row.len() > 1 {
                    parts.extend(clip_parts(&row, i - row.len(), of, areas));
                }
                row.clear();
            }
        }
    }
}
