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
use emb_geom::region::{Join, Region, offset, offset_lines};
use emb_geom::{Point, Polyline};

use crate::curves::{clip, densify};
use crate::object::FILL_STAGGERS;
use crate::rings::{extended, phased, sampled, sew_nearest};
use crate::travel::{Sewer, Shape};

/// Most rows of a fill. With more, the spacing gets larger.
const MAX_ROWS: usize = 4000;
/// Guide lines are sampled this often, mm.
const STEP_MM: f64 = 0.5;
/// The line that the rows follow is this near to the line of the shape, mm.
const LINE_TOL_MM: f64 = 0.05;
/// Each row is this near to its exact place against the row before, mm.
const ROW_TOL_MM: f64 = 0.002;
/// Most points of a sampled guide line.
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
/// to the next, and sewn nearest first.
fn sew_parts(parts: Vec<Vec<Point>>, spacing: f64, len: f64, entry: Point, sewer: &mut Sewer) {
    let staggers = FILL_STAGGERS as usize;
    let parts = parts
        .into_iter()
        // A shorter part is only a dot.
        .filter(|p| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() >= spacing.min(0.5))
        .enumerate()
        .map(|(k, p)| phased(&p, len, (k % staggers) as f64 / staggers as f64 * len))
        .collect();
    sewer.track_sewn();
    sew_nearest(parts, entry, 2.0 * spacing + len, sewer);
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
    sew_parts(parts, spacing, len, entry, sewer);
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
    sew_parts(parts, spacing, len, entry, sewer);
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

/// Rows along the guide lines `lines` (in order across them, all in one
/// direction; `side` points from the first to the last).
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
    let lines: Vec<Vec<Point>> = lines.iter().map(|l| extended(l, ext)).collect();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return;
    };
    let mut parts = Vec::new();
    if lines.len() == 1 {
        parts = parallels(shape, first, spacing / 2.0, spacing);
    } else {
        // The guides are rows; past the first and the last one, the rows
        // follow it at its outer side.
        for l in &lines {
            parts.extend(clip(l, shape));
        }
        for (line, side) in [(first, side * -1.0), (last, side)] {
            parts.extend(
                parallels(shape, line, spacing, spacing)
                    .into_iter()
                    .filter(|p| on_side(p[p.len() / 2], line, side)),
            );
        }
        for w in lines.windows(2) {
            between(shape, &w[0], &w[1], spacing, &mut parts);
        }
    }
    sew_parts(parts, spacing, len, entry, sewer);
}

/// The rows between two guides.
fn between(shape: &Shape, a: &[Point], b: &[Point], spacing: f64, parts: &mut Vec<Vec<Point>>) {
    let long = |l: &[Point]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    let n = ((long(a).max(long(b)) / STEP_MM).ceil() as usize).clamp(8, MAX_POINTS);
    let (a, b) = (sampled(a, n), sampled(b, n));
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
    for (f, k) in rows {
        let mut row: Vec<Point> = Vec::new();
        for i in 0..=n {
            if i < n && room[i] > k as f64 {
                row.push(a[i].lerp(b[i], f));
            } else if row.len() > 1 {
                parts.extend(clip(&std::mem::take(&mut row), shape));
            } else {
                row.clear();
            }
        }
    }
}
