//! Motif stitching (P5 Milestone 4): motif run, motif column and motif
//! fill, with gradient motifs and the 3D warp of a motif fill.
//!
//! Not a port. The method follows what public embroidery documentation
//! says the stitches look like, and common practice:
//!
//! - A motif goes from its first reference point (0, 0) to its second
//!   (1, 0). To place it between two points `a` and `b`, its length is
//!   scaled to `|b - a|` and its height to the height setting; it turns
//!   with the line from `a` to `b`. Long stitches get needle points.
//! - Motif run: the line is cut into equal lengths, as near to the motif
//!   length (and the gap) as fits, so the motifs fill the line from end to
//!   end. Each motif goes from one cut to the next.
//! - Motif column: each motif is as high as the column is wide where it
//!   starts, and `aspect` times as long. The lengths are then scaled so the
//!   motifs fill the column from end to end.
//! - Motif fill: rows at the fill angle, one row spacing apart; every
//!   second row moves on by the stagger. A gradient changes the size of the
//!   motifs (and the row spacing) evenly from the first row to the last.
//!   The parts of motifs outside the shape are cut off.
//! - Warps ("globe" and perspective, `emb_model::motif_fill`): the rows are
//!   laid over the circle round the shape, then each point moves along its
//!   radius as on a ball seen from the front (`r' = R · sin(π/2 · r/R)`), so
//!   the middle grows and the edge gets smaller. In a perspective, the sides
//!   of the motifs go to one point behind the far side of the shape.
//! - Motifs that fit the curves of a run (P31 Milestone 4, ADR 0323): two
//!   motifs share one line between them, the bisector of their directions
//!   (a rib). Each motif bends between its two ribs, and it is less high on
//!   the side where they come together. So it stays on its side of the line.
//!
//! Only `sqrt`, `sin` and `cos` from `emb_geom::math` are used (ADR 0003).

use emb_geom::{Point, Polyline};
use emb_model::motif_fill::{MAX_REPEATS, MIN_REPEAT_MM};
use emb_model::{FillParams, Motif, MotifGrid, MotifRun};

use crate::curves::{clip, sew_line};
use crate::running;
use crate::travel::{Sewer, Shape};

/// Longest stitch in a motif column, in mm.
const COLUMN_STITCH_MM: f64 = 2.5;

/// The motif placed from `a` to `b`, `h` high across the line, as needle
/// points no more than `len` apart (from `a` to `b`).
pub fn place(m: &Motif, a: Point, b: Point, h: f64, len: f64) -> Vec<Point> {
    place_at(m, a, b, h, len, false)
}

/// As [`place`]; with `centered`, the middle of the motif height is on the
/// line from `a` to `b` (for columns and rows, where the motif must stay
/// inside a band), else its reference line is.
fn place_at(m: &Motif, a: Point, b: Point, h: f64, len: f64, centered: bool) -> Vec<Point> {
    let d = b - a;
    let Some(u) = d.normalized() else {
        return vec![a];
    };
    let n = Point::new(-u.y, u.x);
    let l = d.length();
    let scale = h / m.height();
    let shift = if centered {
        let (lo, hi) = m.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        });
        -(lo + hi) / 2.0
    } else {
        0.0
    };
    let pts: Vec<Point> = m
        .points
        .iter()
        // (No motif goes farther: `Motif::is_sound`; a damaged file can.)
        .map(|p| a + u * (p.x.clamp(-100.0, 100.0) * l) + n * ((p.y + shift) * scale))
        .collect();
    running::running_points(
        &Polyline {
            points: pts,
            closed: false,
        },
        len,
    )
}

/// A polyline with the length along it at each point.
struct Walk {
    pts: Vec<Point>,
    at: Vec<f64>,
}

impl Walk {
    fn new(line: &Polyline) -> Walk {
        let mut pts = line.points.clone();
        if line.closed && pts.len() > 1 && pts.first() != pts.last() {
            pts.push(pts[0]);
        }
        pts.dedup();
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        Walk { pts, at }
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

    /// The part of the line from `s0` to `s1`.
    fn part(&self, s0: f64, s1: f64) -> Vec<Point> {
        let mut v = vec![self.point(s0)];
        v.extend(
            self.pts
                .iter()
                .zip(&self.at)
                .filter(|(_, l)| **l > s0 + 1e-9 && **l < s1 - 1e-9)
                .map(|(p, _)| *p),
        );
        v.push(self.point(s1));
        v
    }
}

/// Needle points of a motif run along `line`.
pub fn run(line: &Polyline, r: &MotifRun, len: f64) -> Vec<Point> {
    let w = Walk::new(line);
    let total = w.len();
    if w.pts.len() < 2 || total <= 0.0 {
        return w.pts;
    }
    if r.fit_curves || r.end_percent != 100.0 {
        return run_sized(&w, r, len);
    }
    let repeat = r.length_mm.max(MIN_REPEAT_MM) + r.gap_mm.max(0.0);
    let n = ((total / repeat).round() as usize).clamp(1, MAX_REPEATS);
    // Scale the motif and the gap so that `n` repeats fill the line.
    let f = total / (n as f64 * repeat);
    let (ml, gap) = (r.length_mm.max(MIN_REPEAT_MM) * f, r.gap_mm.max(0.0) * f);
    let mut out = vec![w.point(0.0)];
    let mut s = 0.0;
    for _ in 0..n {
        let (a, b) = (w.point(s), w.point(s + ml));
        out.extend(place(&r.motif, a, b, r.height_mm, len).into_iter().skip(1));
        s += ml;
        if gap > 0.0 {
            let part = Polyline {
                points: w.part(s, s + gap),
                closed: false,
            };
            out.extend(running::running_points(&part, len).into_iter().skip(1));
            s += gap;
        }
    }
    out.dedup();
    out
}

/// A motif of a run: its place on the line (from, to, and to the end of the
/// gap after it).
#[derive(Clone, Copy)]
struct Cut {
    from: f64,
    to: f64,
    next: f64,
}

/// A chord shorter than this part of its line is cut in two.
const MIN_CHORD: f64 = 0.7;
/// The turn of the line that is a corner (its cosine).
const CORNER_COS: f64 = 0.7;

/// The places of the line where the motifs start again: its ends, and its
/// corners that are far enough from each other.
fn corners(w: &Walk, repeat: f64) -> Vec<f64> {
    let total = w.len();
    let mut at = vec![0.0];
    let room = 0.6 * repeat;
    for i in 1..w.pts.len() - 1 {
        let (Some(a), Some(b)) = (
            (w.pts[i] - w.pts[i - 1]).normalized(),
            (w.pts[i + 1] - w.pts[i]).normalized(),
        ) else {
            continue;
        };
        let s = w.at[i];
        if a.dot(b) < CORNER_COS && s - at[at.len() - 1] >= room && total - s >= room {
            at.push(s);
        }
    }
    at.push(total);
    at
}

/// The two ends of a motif lean along these (across its line, 1 mm high).
type Ribs = (Point, Point);

/// The line that two motifs with the directions `u` and `v` share.
fn rib(u: Point, v: Point) -> Point {
    let m = Point::new(-u.y - v.y, u.x + v.x);
    match m.normalized() {
        // As long as the height needs at the angle, at most half more.
        Some(m) => m * (1.0 / m.dot(Point::new(-u.y, u.x)).max(1.0 / 1.5)),
        None => u,
    }
}

/// A motif from `a` to `b` between two ribs, in needle points.
fn place_between(m: &Motif, a: Point, b: Point, (ra, rb): Ribs, h: f64, len: f64) -> Vec<Point> {
    let d = b - a;
    if d.normalized().is_none() {
        return vec![a];
    }
    let scale = h / m.height();
    let (mut lo, mut hi, mut up, mut down) = (0.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    for p in &m.points {
        lo = lo.min(p.x);
        hi = hi.max(p.x);
        up = up.max(p.y * scale);
        down = down.max(-p.y * scale);
    }
    // The ribs can meet on one side of the motif. There is no room behind
    // that place, so the motif keeps away from it.
    let room = |high: f64, side: f64| {
        let (ra, rb) = (ra * side, rb * side);
        let turn = ra.cross(rb);
        if turn.abs() < 1e-9 || high <= 0.0 {
            return 1.0;
        }
        // a + ra * t = b + rb * s
        let (t, s) = (d.cross(rb) / turn, d.cross(ra) / turn);
        if t.min(s) < -1e-9 {
            1.0
        } else {
            (0.75 * t.min(s).max(0.0) / high).min(1.0)
        }
    };
    let (up, down) = (room(up, 1.0), room(down, -1.0));
    let mut pts = vec![a];
    pts.extend(m.points.iter().map(|p| {
        // A motif that is longer than its repeat (a loop) is made to fit.
        let x = (p.x - lo) / (hi - lo);
        let y = p.y * scale * if p.y > 0.0 { up } else { down };
        a + d * x + ra.lerp(rb, x) * y
    }));
    pts.push(b);
    pts.dedup_by(|p, q| p.distance(*q) < 1e-9);
    running::running_points(
        &Polyline {
            points: pts,
            closed: false,
        },
        len,
    )
}

/// A motif run whose motifs grow or shrink, or fit the curves of the line.
fn run_sized(w: &Walk, r: &MotifRun, len: f64) -> Vec<Point> {
    let (cuts, motifs) = pieces(w, r, len);
    let mut out = vec![w.point(0.0)];
    for (c, m) in cuts.iter().zip(motifs) {
        out.extend(m.into_iter().skip(1));
        if c.next > c.to {
            let part = Polyline {
                points: w.part(c.to, c.next),
                closed: false,
            };
            out.extend(running::running_points(&part, len).into_iter().skip(1));
        }
    }
    out.dedup();
    out
}

/// The motifs of a run that grow, shrink or fit, each with its place.
fn pieces(w: &Walk, r: &MotifRun, len: f64) -> (Vec<Cut>, Vec<Vec<Point>>) {
    let total = w.len();
    let length = r.length_mm.max(MIN_REPEAT_MM);
    let gap = r.gap_mm.max(0.0);
    let repeat = length + gap;
    let size = |s: f64| 1.0 + (r.end_size() - 1.0) * s / total;
    let parts = if r.fit_curves {
        corners(w, repeat)
    } else {
        vec![0.0, total]
    };
    let mut cuts: Vec<Cut> = Vec::new();
    for part in parts.windows(2) {
        let (s0, s1) = (part[0], part[1]);
        let mut ends = vec![s0];
        while ends[ends.len() - 1] < s1 && ends.len() <= MAX_REPEATS {
            let last = ends[ends.len() - 1];
            ends.push(last + (repeat * size(last)).max(MIN_REPEAT_MM));
        }
        if let [.., a, b] = ends[..]
            && ends.len() > 2
            && s1 - a < b - s1
        {
            ends.pop();
        }
        let f = (s1 - s0) / (ends[ends.len() - 1] - s0);
        cuts.extend(ends.windows(2).map(|e| {
            let (from, next) = (s0 + (e[0] - s0) * f, s0 + (e[1] - s0) * f);
            let to = if gap > 0.0 {
                from + (next - from) * length / repeat
            } else {
                next
            };
            Cut { from, to, next }
        }));
    }
    if r.fit_curves {
        // Round a tight curve, one motif would go straight across.
        for _ in 0..3 {
            cuts = (cuts.into_iter())
                .flat_map(|c| {
                    let arc = c.to - c.from;
                    if arc < MIN_REPEAT_MM || w.point(c.from).distance(w.point(c.to)) >= MIN_CHORD * arc {
                        return vec![c];
                    }
                    let mid = (c.from + c.to) / 2.0;
                    let first = Cut {
                        to: mid,
                        next: mid,
                        ..c
                    };
                    vec![first, Cut { from: mid, ..c }]
                })
                .collect();
        }
    }
    let ends: Vec<(Point, Point)> = cuts.iter().map(|c| (w.point(c.from), w.point(c.to))).collect();
    // The direction of each motif; one with no length has that of the one
    // before it.
    let mut dirs: Vec<Point> = Vec::with_capacity(ends.len());
    for (a, b) in &ends {
        let before = dirs.last().copied().unwrap_or(Point::new(1.0, 0.0));
        dirs.push((*b - *a).normalized().unwrap_or(before));
    }
    let closed = w.pts[0].distance(w.pts[w.pts.len() - 1]) < 1e-6 && cuts.len() > 1;
    let n = cuts.len();
    let mut out = Vec::with_capacity(n);
    for (i, c) in cuts.iter().enumerate() {
        let (a, b) = ends[i];
        let g = size((c.from + c.to) / 2.0);
        let mut h = r.height_mm * g;
        let straight = Point::new(-dirs[i].y, dirs[i].x);
        let mut ribs = (straight, straight);
        if r.fit_curves {
            if i > 0 || closed {
                ribs.0 = rib(dirs[(i + n - 1) % n], dirs[i]);
            }
            if i + 1 < n || closed {
                ribs.1 = rib(dirs[i], dirs[(i + 1) % n]);
            }
            // A motif that is much shorter than its setting is less high.
            h *= (1.25 * a.distance(b) / (length * g)).min(1.0);
            out.push(place_between(&r.motif, a, b, ribs, h, len));
        } else {
            out.push(place(&r.motif, a, b, h, len));
        }
    }
    (cuts, out)
}

/// Needle points of a motif column through `pairs` (point pairs across the
/// column from its start to its end): each motif as high as the column is
/// wide, `aspect` times as long.
pub fn column(pairs: &[(Point, Point)], m: &Motif, aspect: f64) -> Vec<Point> {
    let mids: Vec<Point> = pairs.iter().map(|(a, b)| a.midpoint(*b)).collect();
    let widths: Vec<f64> = pairs.iter().map(|(a, b)| a.distance(*b)).collect();
    let w = Walk::new(&Polyline {
        points: mids.clone(),
        closed: false,
    });
    let total = w.len();
    if mids.len() < 2 || total <= 0.0 {
        return mids;
    }
    let width_at = |s: f64| {
        let i =
            w.at.partition_point(|&l| l <= s)
                .clamp(1, widths.len().min(w.at.len()) - 1);
        widths[i.min(widths.len() - 1)]
    };
    // The cuts: each motif as long as `aspect` times the width at its start.
    let mut cuts = vec![0.0];
    while cuts[cuts.len() - 1] < total && cuts.len() < MAX_REPEATS {
        let s = cuts[cuts.len() - 1];
        cuts.push(s + (aspect.max(0.1) * width_at(s)).max(MIN_REPEAT_MM));
    }
    // Drop a last cut that is less than half a motif on, then fit the rest.
    if cuts.len() > 2 {
        let (prev, last) = (cuts[cuts.len() - 2], cuts[cuts.len() - 1]);
        if total - prev < (last - prev) / 2.0 {
            cuts.pop();
        }
    }
    let f = total / cuts[cuts.len() - 1];
    let mut out = vec![w.point(0.0)];
    for c in cuts.windows(2) {
        let (s0, s1) = (c[0] * f, c[1] * f);
        let h = width_at((s0 + s1) / 2.0);
        out.extend(
            place_at(m, w.point(s0), w.point(s1), h, COLUMN_STITCH_MM, true)
                .into_iter()
                .skip(1),
        );
    }
    out.dedup();
    out
}

/// Sews a motif fill: the rows of [`MotifGrid`], the return rows with the
/// motif `second`. With `whole`, a motif that the edge of the shape cuts is
/// left out.
pub fn fill(shape: &Shape, p: &FillParams, motif: &Motif, second: Option<&Motif>, whole: bool, sewer: &mut Sewer) {
    let pts: Vec<Point> = shape.rings().flatten().copied().collect();
    let Some(grid) = p.motif_sizes().and_then(|s| MotifGrid::new(&pts, &s)) else {
        return;
    };
    let len = p.stitch_length_mm.max(running::MIN_SETTING_MM);
    let rows = crate::density::Rows::of(p);
    let all = matches!(rows, crate::density::Rows::All);
    let mut sewn: Vec<(bool, Vec<Vec<Point>>)> = Vec::with_capacity(grid.rows.len());
    for row in &grid.rows {
        let m = if row.odd { second.unwrap_or(motif) } else { motif };
        let l = row.length;
        let mut pieces: Vec<Vec<Point>> = Vec::new();
        let mut u = row.start;
        let mut k = 0;
        while u < row.end && k < MAX_REPEATS {
            let a = grid.dir * u + grid.across * row.v;
            let mut placed = place_at(m, a, a + grid.dir * l, row.height, len, true);
            if grid.is_warped() {
                for q in &mut placed {
                    *q = grid.warped(*q);
                }
            }
            let parts = clip(&placed, shape);
            if !whole || is_whole(&placed, &parts) {
                pieces.extend(parts);
            }
            u += l;
            k += 1;
        }
        // The density goes from the first to the last row in the shape.
        if all || !pieces.is_empty() {
            sewn.push((row.odd, pieces));
        }
    }
    for (nth, (odd, mut pieces)) in rows.pick(sewn).into_iter().enumerate() {
        // With rows left out, the needle still goes there and back.
        let back = if all { odd } else { nth % 2 == 1 };
        if back {
            pieces.reverse();
            for piece in &mut pieces {
                piece.reverse();
            }
        }
        for piece in pieces {
            sew_line(sewer, &piece);
        }
    }
}

/// The shape cut nothing off the line.
fn is_whole(line: &[Point], parts: &[Vec<Point>]) -> bool {
    let long = |l: &[Point]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    (long(line) - parts.iter().map(|p| long(p)).sum::<f64>()).abs() < 0.05
}

#[cfg(test)]
mod tests {
    use emb_model::FillPattern;

    use super::*;
    use crate::travel::Travel;

    fn peak() -> Motif {
        Motif::builtin("Peak").unwrap()
    }

    #[test]
    fn a_motif_turns_and_scales_with_its_points() {
        let pts = place(&peak(), Point::new(0.0, 0.0), Point::new(0.0, 10.0), 4.0, 100.0);
        // Going down the screen, the peak points to +x (the motif's up is to the left of the line).
        assert_eq!(pts.len(), 3);
        assert!(pts[1].distance(Point::new(4.0, 5.0)) < 1e-9, "{:?}", pts[1]);
        let fine = place(&peak(), Point::ZERO, Point::new(10.0, 0.0), 4.0, 1.0);
        assert!(fine.windows(2).all(|w| w[0].distance(w[1]) <= 1.0 + 1e-9));
    }

    #[test]
    fn a_motif_run_fills_the_line_from_end_to_end() {
        let line = Polyline {
            points: vec![Point::ZERO, Point::new(23.0, 0.0)],
            closed: false,
        };
        let r = MotifRun::new(peak());
        let pts = run(&line, &r, 10.0);
        // 23 mm at about 5 mm: 5 peaks of 4.6 mm.
        let tops = pts.iter().filter(|q| (q.y + 3.0).abs() < 1e-9).count();
        assert_eq!(tops, 5);
        assert_eq!(pts[0], Point::ZERO);
        assert!(pts[pts.len() - 1].distance(Point::new(23.0, 0.0)) < 1e-9);
        // A gap adds straight runs between the motifs.
        let gapped = run(&line, &MotifRun { gap_mm: 2.0, ..r }, 10.0);
        let tops = gapped.iter().filter(|q| (q.y + 3.0).abs() < 1e-9).count();
        assert_eq!(tops, 3);
    }

    #[test]
    fn a_motif_column_follows_the_width() {
        // A column 2 mm wide at the start and 6 mm at the end.
        let pairs: Vec<(Point, Point)> = (0..=100)
            .map(|i| {
                let x = f64::from(i) * 0.3;
                let w = 2.0 + 4.0 * f64::from(i) / 100.0;
                (Point::new(x, -w / 2.0), Point::new(x, w / 2.0))
            })
            .collect();
        let pts = column(&pairs, &peak(), 1.0);
        assert!(pts.iter().all(|q| q.y >= -3.0 - 1e-6 && q.y <= 3.0 + 1e-6));
        // Narrow motifs at the start, wide ones at the end.
        let near = pts.iter().filter(|q| q.x < 5.0).count();
        let far = pts.iter().filter(|q| q.x > 25.0).count();
        assert!(near > far, "{near} {far}");
        assert!((pts[pts.len() - 1].x - 30.0).abs() < 1e-6, "it ends at the end");
    }

    /// The test curves: a square, a star, a hairpin, circles from large to
    /// tiny, waves, a spiral and short lines; open, closed and backwards.
    fn curves() -> Vec<(String, Polyline)> {
        let p = Point::new;
        let line = |name: &str, points: Vec<Point>, closed| (name.to_string(), Polyline { points, closed });
        let ring = |r: f64| -> Vec<Point> {
            (0..60)
                .map(|i| {
                    let (s, c) = emb_geom::math::sin_cos_deg(f64::from(i) * 6.0);
                    p(r * c, r * s)
                })
                .collect()
        };
        let mut v = vec![
            line(
                "square",
                vec![p(0.0, 0.0), p(33.0, 0.0), p(33.0, 33.0), p(0.0, 33.0)],
                true,
            ),
            line("hairpin", vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 0.0)], false),
            line(
                "narrow hairpin",
                vec![p(0.0, 0.0), p(30.0, 0.0), p(30.5, 0.5), p(0.0, 9.0)],
                false,
            ),
            line(
                "zigzag",
                (0..20).map(|i| p(f64::from(i) * 1.3, f64::from(i % 2) * 4.0)).collect(),
                false,
            ),
            line(
                "spiral",
                (0..200)
                    .map(|i| {
                        let (s, c) = emb_geom::math::sin_cos_deg(f64::from(i) * 9.0);
                        p(c, s) * (2.0 + f64::from(i) * 0.2)
                    })
                    .collect(),
                false,
            ),
            line(
                "star",
                (0..10)
                    .map(|i| {
                        let (s, c) = emb_geom::math::sin_cos_deg(f64::from(i) * 36.0);
                        p(c, s) * if i % 2 == 0 { 20.0 } else { 8.0 }
                    })
                    .collect(),
                true,
            ),
        ];
        for r in [30.0, 8.0, 4.0, 2.0, 1.0, 0.4] {
            v.push(line(&format!("circle {r}"), ring(r), true));
        }
        for a in [1.0, 4.0, 10.0] {
            let wave = (0..300).map(|i| {
                let x = f64::from(i) * 0.2;
                p(x, a * emb_geom::math::sin(x * 0.6))
            });
            v.push(line(&format!("wave {a}"), wave.collect(), false));
        }
        for l in [0.01, 0.3, 1.0, 3.0] {
            v.push(line(&format!("short {l}"), vec![p(0.0, 0.0), p(l, 0.0)], false));
        }
        for (name, l) in v.clone() {
            let mut points = l.points;
            points.reverse();
            v.push((
                format!("{name} backwards"),
                Polyline {
                    points,
                    closed: l.closed,
                },
            ));
        }
        v
    }

    /// The parts of a run between the places where a motif starts.
    fn split(pts: &[Point], ends: &[Point]) -> Vec<Vec<Point>> {
        let mut out = vec![Vec::new()];
        let mut k = 0;
        for q in pts {
            out.last_mut().unwrap().push(*q);
            if ends.get(k).is_some_and(|e| e.distance(*q) < 1e-6) {
                out.push(vec![*q]);
                k += 1;
            }
        }
        out
    }

    /// How far the lines `a` and `b` go through each other (0: they only
    /// touch).
    fn overlap(a: &[Point], b: &[Point]) -> f64 {
        let mut most = 0.0_f64;
        for s in a.windows(2) {
            for t in b.windows(2) {
                let Some((u, v)) = Point::crossing(s[0], s[1], t[0], t[1]) else {
                    continue;
                };
                if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                    let past = |t: f64, l: f64| t.min(1.0 - t) * l;
                    most = most.max(past(u, s[0].distance(s[1])).min(past(v, t[0].distance(t[1]))));
                }
            }
        }
        most
    }

    /// The exit test of the milestone: no motif overlaps the next one, for
    /// each built-in motif on each test curve, also growing and with gaps.
    #[test]
    fn no_motif_overlaps_the_next_one_on_the_test_curves() {
        let all = emb_model::motif::builtin();
        let mut without = 0;
        for (name, line) in curves() {
            let w = Walk::new(&line);
            for (i, m) in all.iter().enumerate() {
                for (end, gap) in [(100.0, 0.0), (250.0, 0.0), (30.0, 1.5)] {
                    let r = MotifRun {
                        fit_curves: true,
                        end_percent: end,
                        gap_mm: gap,
                        height_mm: 3.0 + (i % 4) as f64,
                        ..MotifRun::new(m.clone())
                    };
                    let (cuts, motifs) = pieces(&w, &r, 50.0);
                    let closed = line.closed && cuts.len() > 2;
                    for k in 0..motifs.len() {
                        if k + 1 == motifs.len() && !closed {
                            continue;
                        }
                        let by = overlap(&motifs[k], &motifs[(k + 1) % motifs.len()]);
                        assert!(
                            by < 0.02,
                            "{} on {name}, {end} %, gap {gap}: motif {k}, {by} mm",
                            m.name
                        );
                    }
                    let run = run(&line, &r, 4.0);
                    assert!(run.iter().all(|q| q.is_finite()));
                    assert!(run[0].distance(w.pts[0]) < 1e-6);
                    assert!(run[run.len() - 1].distance(w.point(w.len())) < 1e-6, "{name}");
                }
                // The setting is what does it.
                let plain = run(&line, &MotifRun::new(m.clone()), 50.0);
                let n = (w.len() / 5.0).round().max(1.0);
                let ends: Vec<Point> = (1..n as usize).map(|k| w.point(w.len() * k as f64 / n)).collect();
                let parts = split(&plain, &ends);
                without += usize::from(parts.windows(2).any(|p| overlap(&p[0], &p[1]) > 0.02));
            }
        }
        assert!(without > 100, "{without}");
    }

    #[test]
    fn motifs_grow_along_the_line_and_end_at_its_end() {
        let line = Polyline {
            points: vec![Point::ZERO, Point::new(60.0, 0.0)],
            closed: false,
        };
        let r = MotifRun {
            end_percent: 300.0,
            ..MotifRun::new(peak())
        };
        let pts = run(&line, &r, 100.0);
        let tops: Vec<f64> = pts.iter().filter(|q| q.y < -0.1).map(|q| -q.y).collect();
        assert!(tops.len() > 3 && tops.windows(2).all(|t| t[1] > t[0]), "{tops:?}");
        assert!(tops[0] < 4.5 && tops[tops.len() - 1] > 6.5, "{tops:?}");
        assert!(pts[pts.len() - 1].distance(Point::new(60.0, 0.0)) < 1e-9);
    }

    /// The number of motifs that is nearest to their size: 5 mm each.
    #[test]
    fn motifs_that_fit_have_about_their_size() {
        for (length, motifs) in [(21.0, 4), (22.0, 4), (23.0, 5), (24.0, 5)] {
            let line = Polyline {
                points: vec![Point::ZERO, Point::new(length, 0.0)],
                closed: false,
            };
            let r = MotifRun {
                fit_curves: true,
                ..MotifRun::new(peak())
            };
            let tops = run(&line, &r, 100.0).iter().filter(|q| q.y < -0.1).count();
            assert_eq!(tops, motifs, "{length} mm");
        }
    }

    /// The motifs of a frame start at its corners.
    #[test]
    fn motifs_that_fit_start_at_the_corners() {
        let (_, square) = curves().swap_remove(0);
        let r = MotifRun {
            fit_curves: true,
            ..MotifRun::new(peak())
        };
        let pts = run(&square, &r, 100.0);
        for c in &square.points {
            assert!(pts.iter().any(|q| q.distance(*c) < 1e-9), "{c:?}");
        }
    }

    fn fill_runs(pattern: FillPattern) -> Vec<Vec<Point>> {
        let shape = Shape::new(
            &[Polyline {
                points: vec![
                    Point::new(0.0, 0.0),
                    Point::new(40.0, 0.0),
                    Point::new(40.0, 40.0),
                    Point::new(0.0, 40.0),
                ],
                closed: true,
            }],
            &[],
        );
        let travel = Travel::new(&shape);
        let mut sewer = Sewer::new(&travel, 3.0);
        let p = FillParams {
            angle_deg: 0.0,
            ..FillParams::default().with_pattern(pattern)
        };
        crate::curves::sew(&shape, &p, Point::ZERO, &mut sewer);
        sewer.finish()
    }

    fn motif_fill(gradient: f64, globe: bool) -> FillPattern {
        FillPattern::Motif {
            motif: peak(),
            length_mm: 6.0,
            height_mm: 4.0,
            stagger: 0.5,
            gradient,
            globe,
            more: Default::default(),
        }
    }

    #[test]
    fn motif_fill_rows_cover_the_shape_and_stay_inside() {
        let runs = fill_runs(motif_fill(1.0, false));
        let pts: Vec<Point> = runs.iter().flatten().copied().collect();
        assert!(
            pts.iter()
                .all(|q| q.x > -0.05 && q.x < 40.05 && q.y > -0.05 && q.y < 40.05)
        );
        // 6 or 7 rows of peaks, 6 mm apart.
        let tops = pts.iter().filter(|q| q.y > 35.0).count();
        assert!(tops > 5);
        // A gradient makes the last rows larger: fewer needle points there.
        let grad: Vec<Point> = fill_runs(motif_fill(2.0, false)).into_iter().flatten().collect();
        let (top, bottom) = (
            grad.iter().filter(|q| q.y < 10.0).count(),
            grad.iter().filter(|q| q.y > 30.0).count(),
        );
        assert!(top > bottom, "{top} {bottom}");
    }

    #[test]
    fn the_globe_makes_the_middle_larger() {
        let flat: Vec<Point> = fill_runs(motif_fill(1.0, false)).into_iter().flatten().collect();
        let ball: Vec<Point> = fill_runs(motif_fill(1.0, true)).into_iter().flatten().collect();
        let middle = |v: &[Point]| v.iter().filter(|q| q.distance(Point::new(20.0, 20.0)) < 8.0).count();
        let edge = |v: &[Point]| v.iter().filter(|q| q.distance(Point::new(20.0, 20.0)) > 16.0).count();
        // Fewer, larger motifs in the middle; more, smaller ones at the edge.
        assert!(middle(&ball) < middle(&flat), "{} {}", middle(&ball), middle(&flat));
        assert!(edge(&ball) > edge(&flat), "{} {}", edge(&ball), edge(&flat));
    }

    /// Only Whole Motifs: a motif that the edge of the shape cuts does not
    /// sew.
    #[test]
    fn only_whole_motifs_sew() {
        let runs = |whole| {
            let FillPattern::Motif { motif, more, .. } = motif_fill(1.0, false) else {
                unreachable!()
            };
            fill_runs(FillPattern::Motif {
                motif,
                length_mm: 7.0,
                height_mm: 5.0,
                stagger: 0.5,
                gradient: 1.0,
                globe: false,
                more: emb_model::MotifMore { whole, ..more },
            })
        };
        // The tops of the motifs: with parts, more needle points at the two
        // edges that cut them.
        let at_edge = |v: &[Vec<Point>]| v.iter().flatten().filter(|q| q.x < 0.1 || q.x > 39.9).count();
        let (all, whole) = (runs(false), runs(true));
        assert!(at_edge(&all) > 4, "{}", at_edge(&all));
        assert!(
            at_edge(&whole) < at_edge(&all) / 2,
            "{} {}",
            at_edge(&whole),
            at_edge(&all)
        );
        let n = |v: &[Vec<Point>]| v.iter().flatten().count();
        assert!(n(&whole) > n(&all) / 2);
    }
}
