//! The E stitch and the blanket stitch over the edge of appliqué fabric
//! (P29 Milestone 3, ADR 0303).
//!
//! A line goes along the edge (the spine), and at equal steps a prong goes
//! into the fabric and back. A corner has a needle point of the spine and a
//! prong along its middle, so the edge of the fabric is held there too. A
//! prong does not cross the prongs from the other side of a corner or of a
//! narrow part: it is shorter there. Between two needle points of the spine
//! that are far apart on a curve there are more, so the line follows it.
//!
//! The blanket stitch is the same with more thread, as one that is made by
//! hand: each step of the spine sews three times and each prong two times.

use emb_geom::{Point, math};

/// The limits of a step and of a prong, mm.
pub const STEP_MM: std::ops::RangeInclusive<f64> = 0.8..=10.0;
pub const PRONG_MM: std::ops::RangeInclusive<f64> = 0.5..=10.0;
/// The spine turns more than this at a corner, degrees.
const CORNER_DEG: f64 = 35.0;
/// The tangent of a curve is measured this far from the needle point, mm.
const TANGENT_MM: f64 = 0.4;
/// The end of a prong is nearer to its own needle point than to any other
/// part of the spine, but for this part of its length.
const OWN_PART: f64 = 0.985;
/// A place with no room for a prong of this length gets none, mm.
const SHORTEST_MM: f64 = 0.6;
/// More needle points than this on one line: the steps are longer (a wrong
/// value in a file must not make millions of stitches).
const MAX_NODES: usize = 20_000;
/// A stitch of the spine is not farther than this from the edge, mm, if its
/// parts are not shorter than [`SHORTEST_PART_MM`].
const OFF_CURVE_MM: f64 = 0.1;
const SHORTEST_PART_MM: f64 = 0.8;

/// A line with the length up to each of its points.
struct Spine {
    points: Vec<Point>,
    at: Vec<f64>,
    closed: bool,
}

impl Spine {
    fn new(points: &[Point], closed: bool) -> Option<Spine> {
        let mut pts: Vec<Point> = Vec::with_capacity(points.len() + 1);
        for p in points {
            if p.is_finite() && pts.last().is_none_or(|q| q.distance(*p) > 1e-6) {
                pts.push(*p);
            }
        }
        if closed && pts.len() > 2 {
            while pts.len() > 2 && pts[0].distance(pts[pts.len() - 1]) <= 1e-6 {
                pts.pop();
            }
            pts.push(pts[0]);
        }
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        (pts.len() >= 2 && at[at.len() - 1] > 0.1).then_some(Spine {
            points: pts,
            at,
            closed,
        })
    }

    fn length(&self) -> f64 {
        self.at[self.at.len() - 1]
    }

    /// The point at the length `s` (round again on a closed line).
    fn point(&self, s: f64) -> Point {
        let len = self.length();
        let s = if self.closed {
            s.rem_euclid(len)
        } else {
            s.clamp(0.0, len)
        };
        let i = self.at.partition_point(|a| *a <= s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.at[i - 1], self.at[i]);
        let t = if b > a {
            ((s - a) / (b - a)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.points[i - 1].lerp(self.points[i], t)
    }

    /// The needle points between the lengths `a` and `b` that a line needs to
    /// follow the curve there: none on a straight part.
    fn between(&self, a: f64, b: f64) -> Vec<Point> {
        let most = ((b - a) / SHORTEST_PART_MM).floor().clamp(1.0, 100.0) as usize;
        let parts = |n: usize| (0..=n).map(move |k| a + (b - a) * k as f64 / n as f64);
        let follows = |n: usize| {
            let at: Vec<f64> = parts(n).collect();
            at.windows(2).all(|w| {
                let (p, q) = (self.point(w[0]), self.point(w[1]));
                let first = self.at.partition_point(|s| *s <= w[0]);
                (self.at[first..].iter().zip(&self.points[first..]))
                    .take_while(|(s, _)| **s < w[1])
                    .all(|(_, x)| x.distance_to_segment(p, q) <= OFF_CURVE_MM)
            })
        };
        let n = (1..most).find(|n| follows(*n)).unwrap_or(most);
        parts(n).skip(1).take(n - 1).map(|s| self.point(s)).collect()
    }

    /// The direction before and after the length `s`.
    fn directions(&self, s: f64) -> (Option<Point>, Option<Point>) {
        let p = self.point(s);
        let near = TANGENT_MM.min(self.length() / 8.0);
        let ends = (!self.closed && s <= 1e-9, !self.closed && s >= self.length() - 1e-9);
        let before = (p - self.point(s - near)).normalized().filter(|_| !ends.0);
        let after = (self.point(s + near) - p).normalized().filter(|_| !ends.1);
        (before, after)
    }

    /// The parts of the line within `reach` of `p`.
    fn near(&self, p: Point, reach: f64) -> Vec<(Point, Point)> {
        (self.points.windows(2))
            .filter(|w| p.distance_to_segment(w[0], w[1]) <= reach)
            .map(|w| (w[0], w[1]))
            .collect()
    }

    /// The lengths of the corners: the points where the line turns by more
    /// than [`CORNER_DEG`].
    fn corners(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        let last = self.points.len() - 1;
        let range = if self.closed { 0..last } else { 1..last };
        for i in range {
            let (Some(a), Some(b)) = self.directions(self.at[i]) else {
                continue;
            };
            let sharp = a.dot(b) < math::cos(math::to_radians(CORNER_DEG));
            // Two points of one round corner are one corner: the first.
            if sharp && out.last().is_none_or(|s| self.at[i] - s > 2.0 * TANGENT_MM) {
                out.push(self.at[i]);
            }
        }
        if out.len() > 1 && self.closed && out[0] + self.length() - out[out.len() - 1] <= 2.0 * TANGENT_MM {
            out.pop();
        }
        out
    }
}

/// The needle points of an edge stitch along `points` (a ring if `closed`):
/// the fabric is on the side `side` (1 or −1) of the normal
/// `direction.perp()`. The first point of the line has a needle point.
/// `None`: no line.
pub fn edge_stitch(
    points: &[Point],
    closed: bool,
    side: f64,
    step: f64,
    prong: f64,
    blanket: bool,
) -> Option<Vec<Point>> {
    let number = |v: f64, r: std::ops::RangeInclusive<f64>, usual: f64| {
        if v.is_finite() {
            v.clamp(*r.start(), *r.end())
        } else {
            usual
        }
    };
    let (step, prong) = (number(step, STEP_MM, 3.0), number(prong, PRONG_MM, 3.0));
    let spine = Spine::new(points, closed)?;
    let step = step.max(spine.length() / MAX_NODES as f64);
    // The places that must have a needle point: both ends and the corners.
    let mut fixed = vec![0.0];
    for c in spine.corners() {
        if c > 0.3 * step && c < spine.length() - 0.3 * step {
            fixed.push(c);
        }
    }
    fixed.push(spine.length());
    let mut nodes: Vec<f64> = Vec::new();
    for w in fixed.windows(2) {
        let n = ((w[1] - w[0]) / step).round().max(1.0) as usize;
        nodes.extend((0..n).map(|k| w[0] + (w[1] - w[0]) * k as f64 / n as f64));
    }
    if !closed {
        nodes.push(spine.length());
    }
    let mut out: Vec<Point> = Vec::new();
    let put = |out: &mut Vec<Point>, p: Point| {
        if out.last() != Some(&p) {
            out.push(p);
        }
    };
    // From the needle point at `from` (`None`: the first one) to that at `to`.
    let along = |out: &mut Vec<Point>, from: Option<f64>, to: f64| {
        let p = spine.point(to);
        let Some(from) = from else {
            put(out, p);
            return;
        };
        let way = spine.between(from, to);
        let there = |out: &mut Vec<Point>| {
            way.iter().for_each(|q| put(out, *q));
            put(out, p);
        };
        there(out);
        if blanket {
            way.iter().rev().for_each(|q| put(out, *q));
            put(out, spine.point(from));
            there(out);
        }
    };
    let mut before = None;
    for &s in &nodes {
        let p = spine.point(s);
        along(&mut out, before.replace(s), s);
        if let Some(tip) = tip(&spine, s, side, prong) {
            for _ in 0..if blanket { 2 } else { 1 } {
                put(&mut out, tip);
                put(&mut out, p);
            }
        }
    }
    if closed {
        along(&mut out, before, spine.length());
    }
    (out.len() >= 2).then_some(out)
}

/// The end of the prong at the length `s` of the spine; `None` where the
/// fabric is too narrow for one.
fn tip(spine: &Spine, s: f64, side: f64, prong: f64) -> Option<Point> {
    let p = spine.point(s);
    let (before, after) = spine.directions(s);
    let (a, b) = (before.or(after)?, after.or(before)?);
    let (na, nb) = (a.perp() * side, b.perp() * side);
    // At a corner: along its middle. A line that turns back has no middle.
    let dir = (na + nb).normalized().unwrap_or(nb);
    // The distance of the end from the sides of its own corner, as a part
    // of the length of the prong.
    let own = dir.dot(nb).abs().max(0.05);
    let inside_corner = a.cross(b) * side > 0.0;
    let own = if inside_corner { own } else { 1.0 };
    let near = spine.near(p, 2.0 * prong);
    let free = |l: f64| {
        let end = p + dir * l;
        near.iter()
            .all(|(a, b)| end.distance_to_segment(*a, *b) >= OWN_PART * own * l)
    };
    if free(prong) {
        return Some(p + dir * prong);
    }
    let (mut lo, mut hi) = (SHORTEST_MM.min(prong), prong);
    if !free(lo) {
        return None;
    }
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if free(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    // A little shorter: it does not touch the prong from the other side.
    Some(p + dir * (0.9 * lo))
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;

    use super::*;

    fn square(size: f64) -> Vec<Point> {
        [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec()
    }

    fn circle(r: f64) -> Vec<Point> {
        Path::ellipse(Point::ZERO, r, r).flatten(0.05)[0].points.clone()
    }

    /// The side of the inside of a ring.
    fn inside(ring: &[Point]) -> f64 {
        let n = (ring[1] - ring[0]).perp().normalized().unwrap();
        let probe = ring[0].midpoint(ring[1]) + n * 1e-3;
        if emb_geom::region::ring_contains(ring, probe) {
            1.0
        } else {
            -1.0
        }
    }

    #[test]
    fn a_square_has_a_prong_at_each_corner_and_step() {
        let ring = square(30.0);
        for ring in [ring.clone(), ring.iter().rev().copied().collect()] {
            let pts = edge_stitch(&ring, true, inside(&ring), 3.0, 3.0, false).unwrap();
            // 40 needle points on the spine, and two stitches for each prong.
            assert_eq!(pts.len(), 1 + 40 * 3);
            assert_eq!(pts[0], pts[pts.len() - 1]);
            // The needle points of the spine are on the edge at 3 mm.
            for k in 0..40 {
                let (p, tip, back) = (pts[k * 3], pts[k * 3 + 1], pts[k * 3 + 2]);
                assert_eq!(p, back);
                assert!((p.distance(pts[k * 3 + 3]) - 3.0).abs() < 1e-9);
                // The prong goes into the square, 3 mm or less.
                assert!(tip.x > 0.0 && tip.x < 30.0 && tip.y > 0.0 && tip.y < 30.0, "{tip:?}");
                assert!(
                    p.distance(tip) <= 3.0 + 1e-9 && p.distance(tip) > 1.8,
                    "{}",
                    p.distance(tip)
                );
            }
            // At a corner: along its middle.
            let tip = pts[1] - pts[0];
            assert!((tip.x.abs() - tip.y.abs()).abs() < 1e-6 && (tip.length() - 3.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_blanket_stitch_has_the_same_places_with_more_thread() {
        let ring = square(30.0);
        let e = edge_stitch(&ring, true, inside(&ring), 3.0, 3.0, false).unwrap();
        let b = edge_stitch(&ring, true, inside(&ring), 3.0, 3.0, true).unwrap();
        let places = |v: &[Point]| {
            let mut v: Vec<(i64, i64)> = v.iter().map(|p| ((p.x * 1e6) as i64, (p.y * 1e6) as i64)).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        assert_eq!(places(&e), places(&b));
        // Three times along and four times across, against once and twice.
        assert_eq!((e.len() - 1, b.len() - 1), (40 * 3, 40 * 7));
        assert_eq!(b[b.len() - 1], b[0]);
    }

    /// The line stays on a curve also with a long step, in both stitches; a
    /// short step has no more needle points than before.
    #[test]
    fn the_line_follows_a_curve() {
        for (r, step) in [(10.0, 8.0), (6.0, 5.0), (30.0, 10.0), (3.0, 3.0)] {
            let ring = circle(r);
            for blanket in [false, true] {
                let side = inside(&ring);
                let pts = edge_stitch(&ring, true, side, step, 2.0, blanket).unwrap();
                let on_edge = |p: Point| (p.length() - r).abs() < 0.06;
                let mut worst = 0.0f64;
                for w in pts.windows(2).filter(|w| on_edge(w[0]) && on_edge(w[1])) {
                    worst = worst.max(r - w[0].midpoint(w[1]).length());
                    assert!(w[0].distance(w[1]) > 0.75, "{r} {step}: {w:?}");
                }
                assert!(worst < 0.16, "{r} {step} {blanket}: {worst}");
            }
        }
        let ring = circle(40.0);
        let pts = edge_stitch(&ring, true, inside(&ring), 3.0, 2.0, false).unwrap();
        assert_eq!((pts.len() - 1) % 3, 0, "only the steps and their prongs");
    }

    #[test]
    fn prongs_do_not_cross() {
        // A small circle (from outside and inside), a star, a thin strip.
        let star: Vec<Point> = (0..10)
            .map(|i| {
                let r = if i % 2 == 0 { 20.0 } else { 8.0 };
                let a = math::to_radians(36.0 * f64::from(i));
                Point::new(r * math::cos(a), r * math::sin(a))
            })
            .collect();
        let strip = [(0.0, 0.0), (40.0, 0.0), (40.0, 4.0), (0.0, 4.0)].map(|(x, y)| Point::new(x, y));
        for (name, ring) in [("circle", circle(4.0)), ("star", star), ("strip", strip.to_vec())] {
            for side in [1.0, -1.0] {
                let pts = edge_stitch(&ring, true, side, 2.5, 3.0, false).unwrap();
                let prongs: Vec<(Point, Point)> = (pts.windows(3))
                    .filter(|w| w[0] == w[2])
                    .map(|w| (w[0], w[1]))
                    .collect();
                assert!(prongs.len() > 8, "{name}");
                for (i, a) in prongs.iter().enumerate() {
                    for b in &prongs[i + 1..] {
                        assert!(!crosses(*a, *b), "{name} {side}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    fn crosses(a: (Point, Point), b: (Point, Point)) -> bool {
        let side = |s: (Point, Point), p: Point| (s.1 - s.0).cross(p - s.0);
        side(a, b.0) * side(a, b.1) < -1e-9 && side(b, a.0) * side(b, a.1) < -1e-9
    }

    #[test]
    fn an_open_line_has_prongs_at_both_ends() {
        let line = [Point::ZERO, Point::new(12.0, 0.0)];
        let pts = edge_stitch(&line, false, 1.0, 3.0, 2.0, false).unwrap();
        assert_eq!(pts.len(), 5 * 3);
        assert_eq!(pts[pts.len() - 1], line[1]);
        assert!((pts[1].y.abs() - 2.0).abs() < 1e-9 && pts[1].x.abs() < 1e-9);
    }

    #[test]
    fn wrong_values_make_no_endless_stitches() {
        let ring = square(1000.0);
        for (step, prong) in [
            (0.0, 0.0),
            (-1.0, f64::NAN),
            (f64::NAN, 1e300),
            (1e-300, -5.0),
            (f64::INFINITY, 3.0),
        ] {
            let pts = edge_stitch(&ring, true, 1.0, step, prong, true).unwrap();
            assert!(
                pts.len() < 40_000 && pts.iter().all(|p| p.is_finite()),
                "{step} {prong}"
            );
        }
        assert!(edge_stitch(&[], true, 1.0, 3.0, 3.0, false).is_none());
        assert!(edge_stitch(&[Point::ZERO; 5], true, 1.0, 3.0, 3.0, false).is_none());
    }
}
