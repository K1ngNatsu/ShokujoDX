//! Open lines beside a line (P30 Milestone 5, ADR 0317): each point of the
//! result is at the distance from the line, so the result has no loops and
//! never turns inside out. A part of the line that turns tighter than the
//! distance gives nothing on its inside, and with a very large distance
//! nothing can be left.

use crate::region::Join;
use crate::{Path, Point, math};

/// A mitre corner goes out at most this many times the distance; a sharper
/// corner is round.
const LONGEST_MITRE: f64 = 4.0;
/// As [`LONGEST_MITRE`], for [`Join::ShortMiter`].
const SHORT_MITRE: f64 = 2.6;
/// The largest angle between two points of a round corner, in degrees.
const ROUND_STEP_DEG: f64 = 10.0;
/// How far a round corner can be from its circle, in mm.
const ROUND_MM: f64 = 0.01;
/// Points nearer than this are one point, in mm.
const SAME_MM: f64 = 1e-7;
/// A point can be this much too near the line (the flat parts of a curve).
const NEAR_MM: f64 = 1e-4;

/// Points nearer than this to the line of their neighbors go, in mm.
const FLAT_MM: f64 = 1e-6;

/// A piece of the line beside, before the loops go.
struct Piece {
    a: Point,
    b: Point,
    /// The distance from the line that its middle must have. `None`: a part
    /// of the edge of the area near the line, which only cuts the others.
    need: Option<f64>,
}

/// The lines beside the line `pts` at `distance` mm: on the right of its
/// direction (on the screen, Y down) if positive, on the left if negative.
/// `closed`: the line goes back to its first point, and the results that go
/// all round have the first point at the end again.
pub fn beside(pts: &[Point], closed: bool, distance: f64, join: Join) -> Vec<Vec<Point>> {
    let mut line: Vec<Point> = Vec::with_capacity(pts.len() + 1);
    for &p in pts {
        if line.last().is_none_or(|q| q.distance(p) > SAME_MM) {
            line.push(p);
        }
    }
    if closed && line.len() > 2 && line[0].distance(line[line.len() - 1]) <= SAME_MM {
        line.pop();
    }
    let closed = closed && line.len() > 2;
    if line.len() < 2 || !distance.is_finite() {
        return Vec::new();
    }
    if closed {
        line.push(line[0]);
    }
    if distance == 0.0 {
        return vec![line];
    }
    let mut pieces = raw(&line, closed, distance, join);
    // A piece also ends where it goes into the area near another part of the
    // line, from the other side or round an end of the line.
    for d in [distance, -distance] {
        pieces.extend(raw(&line, closed, d, Join::Round).into_iter().map(edge));
    }
    if !closed {
        let last = line.len() - 1;
        for (c, dir) in [(line[0], line[0] - line[1]), (line[last], line[last] - line[last - 1])] {
            pieces.extend(cap(c, dir, distance.abs()));
        }
    }
    without_swallowtails(chain(keep(split(pieces), &line), closed))
        .into_iter()
        .map(|l| without_loops(crate::path::simplify(&l, FLAT_MM)))
        .collect()
}

/// The number of chords for a turn of `turn` radians round a circle of
/// radius `r`.
fn chords(turn: f64, r: f64) -> usize {
    // The square of the angle of a chord that is `ROUND_MM` from its arc.
    let step = (8.0 * ROUND_MM / r.max(ROUND_MM)).sqrt();
    let step = step.min(math::to_radians(ROUND_STEP_DEG));
    (turn.abs() / step).ceil().clamp(1.0, 4000.0) as usize
}

fn edge(p: Piece) -> Piece {
    Piece { need: None, ..p }
}

/// The half circle round the end `c` of the line, on the side of `dir`.
fn cap(c: Point, dir: Point, r: f64) -> Vec<Piece> {
    let v = dir.normalized().unwrap_or(Point::new(1.0, 0.0)) * r;
    let steps = chords(std::f64::consts::PI, r);
    let at = |k: usize| {
        let a = std::f64::consts::PI * (k as f64 / steps as f64 - 0.5);
        let (s, co) = (math::sin(a), math::cos(a));
        c + Point::new(v.x * co - v.y * s, v.x * s + v.y * co)
    };
    (0..steps)
        .map(|k| Piece {
            a: at(k),
            b: at(k + 1),
            need: None,
        })
        .collect()
}

/// The line through `pts` as straight sides and curves that are at most `tol`
/// from it, with corners where it turns. Closed if its ends are one point.
pub fn fitted(pts: &[Point], tol: f64) -> Path {
    /// The cosine of the turn from which a point is a corner (20°).
    const CORNER_COS: f64 = 0.94;
    const CLOSE_MM: f64 = 1e-5;
    let corner = |a: Point, b: Point, c: Point| match ((b - a).normalized(), (c - b).normalized()) {
        (Some(u), Some(v)) => u.dot(v) < CORNER_COS,
        _ => false,
    };
    let mut path = Path::new();
    let n = pts.len();
    let closed = n > 3 && pts[0].distance(pts[n - 1]) <= CLOSE_MM;
    let mut pts = pts.to_vec();
    if closed {
        // The first point in the middle of a side: start at a corner.
        let ring = &pts[..n - 1];
        let k = ring.len();
        if let Some(at) = (0..k).find(|i| corner(ring[(i + k - 1) % k], ring[*i], ring[(i + 1) % k])) {
            let mut turned = [&ring[at..], &ring[..at]].concat();
            turned.push(ring[at]);
            pts = crate::path::simplify(&turned, FLAT_MM);
        }
    }
    let Some(&first) = pts.first() else { return path };
    path = path.move_to(first);
    let mut from = 0;
    for i in 1..pts.len() {
        if pts.get(i + 1).is_some_and(|next| !corner(pts[i - 1], pts[i], *next)) {
            continue;
        }
        if i - from == 1 {
            path = path.line_to(pts[i]);
        } else {
            crate::simplify::fit_points(&pts[from..=i], tol, &mut path);
        }
        from = i;
    }
    if closed { path.close() } else { path }
}

/// The sides of the line moved out, with its corners. It can cross itself.
fn raw(line: &[Point], closed: bool, d: f64, join: Join) -> Vec<Piece> {
    let n = line.len() - 1;
    let dir = |i: usize| (line[i + 1] - line[i]).normalized().unwrap_or(Point::new(1.0, 0.0));
    let r = d.abs();
    let mut out: Vec<Piece> = Vec::with_capacity(n * 2);
    let mut add = |a: Point, b: Point, need: f64| {
        if a.distance(b) > SAME_MM {
            out.push(Piece { a, b, need: Some(need) });
        }
    };
    for i in 0..n {
        let normal = dir(i).perp() * d;
        add(line[i] + normal, line[i + 1] + normal, r);
        let next = match i + 1 {
            k if k < n => k,
            _ if closed => 0,
            _ => break,
        };
        let c = line[i + 1];
        let (d0, d1) = (dir(i), dir(next));
        let (p, q) = (c + d0.perp() * d, c + d1.perp() * d);
        let cross = d0.x * d1.y - d0.y * d1.x;
        // The outside of the corner, or a turn back on itself.
        let outside = cross * d < 0.0 || (cross.abs() < 1e-12 && d0.dot(d1) < 0.0);
        if !outside {
            add(p, q, r);
            continue;
        }
        let cos_half = ((1.0 + d0.dot(d1)) / 2.0).max(0.0).sqrt();
        match join {
            Join::Miter | Join::ShortMiter
                if cos_half
                    * if join == Join::Miter {
                        LONGEST_MITRE
                    } else {
                        SHORT_MITRE
                    }
                    >= 1.0 =>
            {
                let m = (d0.perp() + d1.perp()).normalized().unwrap_or(d1.perp());
                let tip = c + m * (d / cos_half);
                add(p, tip, r);
                add(tip, q, r);
            }
            Join::Bevel => add(p, q, r * cos_half),
            _ => {
                let turn = math::atan2(cross, d0.dot(d1));
                // A turn back goes round the end of the line.
                let turn = if turn.abs() > std::f64::consts::PI - 1e-9 {
                    -std::f64::consts::PI * d.signum()
                } else {
                    turn
                };
                let steps = chords(turn, r);
                let mut last = p;
                for k in 1..=steps {
                    let a = turn * k as f64 / steps as f64;
                    let (s, co) = (math::sin(a), math::cos(a));
                    let v = d0.perp() * d;
                    let at = if k == steps {
                        q
                    } else {
                        c + Point::new(v.x * co - v.y * s, v.x * s + v.y * co)
                    };
                    // The chord is a little nearer than the arc.
                    add(last, at, r * math::cos(a / k as f64 / 2.0));
                    last = at;
                }
            }
        }
    }
    out
}

/// Splits the pieces where they cross.
fn split(pieces: Vec<Piece>) -> Vec<Piece> {
    // In the order of their left ends: only pieces that are above each other
    // are compared.
    let left = |p: &Piece| p.a.x.min(p.b.x);
    let right = |p: &Piece| p.a.x.max(p.b.x);
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|i, j| left(&pieces[*i]).total_cmp(&left(&pieces[*j])));
    let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); pieces.len()];
    for (k, &i) in order.iter().enumerate() {
        let p = &pieces[i];
        let end = right(p);
        for &j in &order[k + 1..] {
            let q = &pieces[j];
            if left(q) > end {
                break;
            }
            if p.need.is_none() && q.need.is_none() {
                continue;
            }
            if p.a.y.max(p.b.y) < q.a.y.min(q.b.y) || q.a.y.max(q.b.y) < p.a.y.min(p.b.y) {
                continue;
            }
            let (u, v) = (p.b - p.a, q.b - q.a);
            let det = u.x * v.y - u.y * v.x;
            if det.abs() < 1e-15 {
                continue;
            }
            let w = q.a - p.a;
            let s = (w.x * v.y - w.y * v.x) / det;
            let t = (w.x * u.y - w.y * u.x) / det;
            let on = -1e-9..=1.0 + 1e-9;
            if on.contains(&s) && on.contains(&t) {
                cuts[i].push(s);
                cuts[j].push(t);
            }
        }
    }
    let mut out = Vec::with_capacity(pieces.len());
    for (p, mut c) in pieces.into_iter().zip(cuts).filter(|(p, _)| p.need.is_some()) {
        c.sort_by(f64::total_cmp);
        let mut from = p.a;
        for s in c.into_iter().filter(|s| (1e-9..1.0 - 1e-9).contains(s)) {
            let at = p.a.lerp(p.b, s);
            if at.distance(from) > SAME_MM {
                out.push(Piece {
                    a: from,
                    b: at,
                    need: p.need,
                });
                from = at;
            }
        }
        out.push(Piece {
            a: from,
            b: p.b,
            need: p.need,
        });
    }
    out
}

/// The pieces that are not too near the line.
fn keep(pieces: Vec<Piece>, line: &[Point]) -> Vec<Piece> {
    // The sides of the line in the order of their left ends, so only the
    // sides near a piece are compared.
    let mut sides: Vec<(f64, Point, Point)> = line.windows(2).map(|s| (s[0].x.min(s[1].x), s[0], s[1])).collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    let widest = line.windows(2).map(|s| (s[1].x - s[0].x).abs()).fold(0.0, f64::max);
    pieces
        .into_iter()
        .filter(|p| {
            let Some(need) = p.need else { return false };
            let m = p.a.midpoint(p.b);
            let need = need - NEAR_MM;
            let from = sides.partition_point(|s| s.0 < m.x - need - widest);
            let to = sides.partition_point(|s| s.0 <= m.x + need);
            sides[from..to.max(from)].iter().all(|&(_, a, b)| {
                let far = m.y < a.y.min(b.y) - need || m.y > a.y.max(b.y) + need;
                far || m.distance_to_segment(a, b) >= need
            })
        })
        .collect()
}

/// Where the line turns as tight as the distance, the sides moved out go back
/// for a hair (a swallowtail) that is not too near the line. The hair goes,
/// and the parts before and after it are one again.
fn without_swallowtails(parts: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    const HAIR_MM: f64 = 3e-3;
    if parts.len() < 2 {
        return parts;
    }
    let length = |l: &[Point]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    let mut out: Vec<Vec<Point>> = Vec::new();
    for l in parts.into_iter().filter(|l| length(l) > HAIR_MM) {
        match out.last_mut() {
            Some(o) if o.last().is_some_and(|q| q.distance(l[0]) <= HAIR_MM) => o.extend(l),
            _ => out.push(l),
        }
    }
    out
}

/// The pieces that follow each other as lines.
fn chain(pieces: Vec<Piece>, closed: bool) -> Vec<Vec<Point>> {
    const JOIN_MM: f64 = 1e-5;
    let mut out: Vec<Vec<Point>> = Vec::new();
    for p in pieces {
        match out.last_mut() {
            Some(l) if l.last().is_some_and(|q| q.distance(p.a) <= JOIN_MM) => l.push(p.b),
            _ => out.push(vec![p.a, p.b]),
        }
    }
    // Round a closed line, the last part can go on in the first one.
    if closed
        && out.len() > 1
        && let (Some(end), Some(start)) = (out[out.len() - 1].last().copied(), out[0].first().copied())
        && end.distance(start) <= JOIN_MM
        && let Some(mut last) = out.pop()
    {
        last.extend(out[0].drain(1..));
        out[0] = last;
    }
    out
}

/// The line without its loops: the points of two sharp corners can go over
/// each other. The part that goes is the shorter one.
fn without_loops(mut l: Vec<Point>) -> Vec<Point> {
    let mut i = 0;
    'next: while i + 3 < l.len() {
        for j in (i + 2..l.len() - 1).rev() {
            let (a, b, c, d) = (l[i], l[i + 1], l[j], l[j + 1]);
            if a.distance(d) < NEAR_MM {
                continue;
            }
            let inner = |v: f64| (1e-9..=1.0 - 1e-9).contains(&v);
            let Some((s, _)) = Point::crossing(a, b, c, d).filter(|(s, t)| inner(*s) && inner(*t)) else {
                continue;
            };
            let at = a.lerp(b, s);
            let length = |p: &[Point]| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
            let round = l[0].distance(l[l.len() - 1]) < NEAR_MM;
            if round && length(&l[i + 1..=j]) > length(&l) / 2.0 {
                // The loop is the part with the first point.
                let mut keep = vec![at];
                keep.extend_from_slice(&l[i + 1..=j]);
                keep.push(at);
                l = keep;
                i = 0;
            } else {
                l.splice(i + 1..=j, [at]);
            }
            continue 'next;
        }
        i += 1;
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn far(line: &[Point], q: Point) -> f64 {
        line.windows(2)
            .map(|s| q.distance_to_segment(s[0], s[1]))
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_line_with_a_corner() {
        let line = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0)];
        // Right of the direction is down on the screen: the inside.
        let inside = beside(&line, false, 3.0, Join::Miter);
        assert_eq!(inside, [vec![p(0.0, 3.0), p(17.0, 3.0), p(17.0, 20.0)]]);
        let outside = beside(&line, false, -3.0, Join::Miter);
        assert_eq!((outside.len(), outside[0].len()), (1, 3));
        assert!(outside[0][1].distance(p(23.0, -3.0)) < 1e-9);
        let round = beside(&line, false, -3.0, Join::Round);
        assert!(round[0].len() > 8);
        let bevel = beside(&line, false, -3.0, Join::Bevel);
        assert_eq!(bevel[0], [p(0.0, -3.0), p(20.0, -3.0), p(23.0, 0.0), p(23.0, 20.0)]);
    }

    #[test]
    fn an_arc_does_not_turn_inside_out() {
        let arc: Vec<Point> = (0..=90)
            .map(|i| {
                let a = math::to_radians(f64::from(i) * 2.0);
                p(10.0 * math::cos(a), 10.0 * math::sin(a))
            })
            .collect();
        // The direction is clockwise on the screen: the inside is on the right.
        let small = beside(&arc, false, 4.0, Join::Round);
        assert_eq!(small.len(), 1);
        assert!(small[0].iter().all(|q| (q.length() - 6.0).abs() < 0.02));
        assert!(beside(&arc, false, 10.5, Join::Round).is_empty(), "past its center");
        let out = beside(&arc, false, -30.0, Join::Round);
        assert!(out[0].iter().all(|q| (q.length() - 40.0).abs() < 0.05));
    }

    /// Lines of all shapes with small and very large distances: no point is
    /// too near the line, and the result does not cross itself.
    #[test]
    fn wild_lines_and_distances() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        for case in 0..300 {
            let n = 2 + (next() * 14.0) as usize;
            let line: Vec<Point> = (0..n).map(|_| p(next() * 60.0, next() * 60.0)).collect();
            let d = [0.3, 2.0, 9.0, 40.0, 500.0][case % 5] * if case % 2 == 0 { 1.0 } else { -1.0 };
            let closed = case % 3 == 0;
            let join = [Join::Miter, Join::Round, Join::Bevel][case % 7 % 3];
            let mut whole = line.clone();
            if closed && n > 2 {
                whole.push(line[0]);
            }
            for l in beside(&line, closed, d, join) {
                let low = if join == Join::Bevel { 0.0 } else { d.abs() - 0.02 };
                for q in &l {
                    let f = far(&whole, *q);
                    assert!(
                        f >= low && f <= d.abs() * LONGEST_MITRE + 1e-3,
                        "case {case}: {f} for {d}"
                    );
                }
                for i in 0..l.len() - 1 {
                    for j in i + 2..l.len() - 1 {
                        let c = crate::spine::segments_cross(l[i], l[i + 1], l[j], l[j + 1]);
                        let ends = l[i].distance(l[j + 1]) < 1e-4 || l[i + 1].distance(l[j]) < 1e-4;
                        assert!(!c || ends, "case {case}: crosses at {i} and {j}");
                    }
                }
            }
        }
        assert!(beside(&[p(0.0, 0.0)], false, 1.0, Join::Round).is_empty());
        assert!(beside(&[p(0.0, 0.0), p(9.0, 0.0)], false, f64::NAN, Join::Round).is_empty());
    }

    #[test]
    fn round_a_closed_line() {
        let square = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)];
        let inside = beside(&square, true, 3.0, Join::Miter);
        assert_eq!(inside.len(), 1);
        assert!(inside[0][0].distance(inside[0][inside[0].len() - 1]) < 1e-6);
        assert!(beside(&square, true, 11.0, Join::Miter).is_empty());
    }

    #[test]
    fn the_result_as_curves() {
        let arc: Vec<Point> = (0..=360)
            .map(|i| {
                let a = math::to_radians(f64::from(i));
                p(30.0 * math::cos(a), 30.0 * math::sin(a))
            })
            .collect();
        let l = beside(&arc, true, 5.0, Join::Round);
        let path = fitted(&l[0], 0.01);
        assert!(path.is_closed() && path.cmds.len() < 24, "{}", path.cmds.len());
        for q in path.flatten(0.01).iter().flat_map(|l| &l.points) {
            assert!((q.length() - 25.0).abs() < 0.03);
        }
        let square = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 20.0), p(0.0, 20.0)];
        let l = beside(&square, true, -2.0, Join::Miter);
        assert_eq!(fitted(&l[0], 0.01).flatten(0.01)[0].points.len(), 4);
        assert!(fitted(&[], 0.01).is_empty());
    }
}
