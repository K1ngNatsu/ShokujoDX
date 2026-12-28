//! What the artwork readers and writers of P34 share (ADR 0361): arcs and
//! splines as cubic curves, pieces of lines as one path, and the limits for
//! damaged files.

use std::collections::HashMap;

use emb_geom::{Path, PathCmd, Point, math, text};
use emb_model::Rgb;

use crate::svg::{Painted, SvgImport, add_painted};

/// The most shapes and the most path commands of one drawing: a file with
/// more gives the first ones and a warning.
pub(crate) const MAX_SHAPES: usize = 200_000;
pub(crate) const MAX_CMDS: usize = 4_000_000;
/// The width of a line with no width in the file, in mm.
pub(crate) const HAIRLINE_MM: f64 = emb_model::vector::DEFAULT_STROKE_MM;

/// The drawing that a reader makes.
#[derive(Default)]
pub(crate) struct Drawing {
    pub out: SvgImport,
    vectors: bool,
    shapes: usize,
    cmds: usize,
    full: bool,
}

impl Drawing {
    pub fn new(vectors: bool) -> Drawing {
        Drawing {
            vectors,
            ..Drawing::default()
        }
    }

    /// `true` if the drawing takes no more shapes.
    pub fn is_full(&self) -> bool {
        self.full
    }

    /// `true` if it has no shapes.
    pub fn is_empty(&self) -> bool {
        self.shapes == 0
    }

    /// Adds a shape. A shape with a number that is not one is left out.
    pub fn add(&mut self, subs: Vec<Path>, fill: Option<Rgb>, stroke: Option<(Rgb, f64)>, name: Option<String>) {
        let subs: Vec<Path> = (subs.into_iter())
            .filter(|s| s.cmds.len() > 1 && s.points().all(Point::is_finite))
            .collect();
        if subs.is_empty() {
            return;
        }
        self.shapes += 1;
        self.cmds += subs.iter().map(|s| s.cmds.len()).sum::<usize>();
        if self.shapes > MAX_SHAPES || self.cmds > MAX_CMDS {
            self.full = true;
            return;
        }
        let name = name.or_else(|| Some(format!("path {}", self.shapes)));
        let painted = Painted {
            subs,
            fill,
            gradient: None,
            stroke: stroke.map(|(c, w)| {
                (
                    c,
                    if w.is_finite() && w > 0.0 {
                        w.max(0.05)
                    } else {
                        HAIRLINE_MM
                    },
                )
            }),
            name,
        };
        add_painted(&mut self.out, painted, self.vectors);
    }

    /// The import, with a warning if the file has too many shapes.
    pub fn finish(mut self) -> SvgImport {
        if self.full {
            self.out.warnings.push(text::fill(
                "The file has more than {} shapes: the others are not imported.",
                &[&(self.shapes.min(MAX_SHAPES + 1) - 1)],
            ));
        }
        self.out
    }
}

/// Adds the arc `center + u·cos a + v·sin a`, from the angle `a0` over
/// `sweep` (radians), to `path`. An empty path starts at the start of the
/// arc; else a line goes there if the path is not there.
pub(crate) fn arc_to(mut path: Path, center: Point, u: Point, v: Point, a0: f64, sweep: f64) -> Path {
    use std::f64::consts::{FRAC_PI_2, TAU};
    if !(a0.is_finite() && sweep.is_finite()) {
        return path;
    }
    let sweep = sweep.clamp(-TAU, TAU);
    let at = |a: f64| center + u * math::cos(a) + v * math::sin(a);
    let along = |a: f64| v * math::cos(a) - u * math::sin(a);
    let start = at(a0);
    path = match path.points().last() {
        None => path.move_to(start),
        Some(p) if p.distance(start) > 1e-6 => path.line_to(start),
        Some(_) => path,
    };
    let n = (sweep.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0);
    let step = sweep / n;
    let k = 4.0 / 3.0 * math::tan(step / 4.0);
    for i in 0..n as usize {
        let (a, b) = (a0 + step * i as f64, a0 + step * (i + 1) as f64);
        path = path.cubic_to(at(a) + along(a) * k, at(b) - along(b) * k, at(b));
    }
    path
}

/// A whole ellipse with the half axes `u` and `v`.
pub(crate) fn ellipse(center: Point, u: Point, v: Point) -> Path {
    arc_to(Path::new(), center, u, v, 0.0, std::f64::consts::TAU).close()
}

/// The angle from `a0` to `a1` (radians), counterclockwise: more than 0 and
/// at most a full turn.
pub(crate) fn turn(a0: f64, a1: f64) -> f64 {
    let t = (a1 - a0).rem_euclid(std::f64::consts::TAU);
    if t < 1e-9 { std::f64::consts::TAU } else { t }
}

/// The arc from `a` over `b` to `c`, as a center and the start and sweep
/// angles. `None` if the points are on a line.
pub(crate) fn arc_through(a: Point, b: Point, c: Point) -> Option<(Point, f64, f64, f64)> {
    let (ab, ac) = (b - a, c - a);
    let d = 2.0 * ab.cross(ac);
    if d.abs() < 1e-9 * (ab.length() * ac.length()).max(1e-12) {
        return None;
    }
    let (p, q) = (ab.length_sq(), ac.length_sq());
    let center = a + Point::new(ac.y * p - ab.y * q, ab.x * q - ac.x * p) * (1.0 / d);
    let ang = |p: Point| math::atan2(p.y - center.y, p.x - center.x);
    let sweep = if d > 0.0 {
        turn(ang(a), ang(c))
    } else {
        -turn(ang(c), ang(a))
    };
    Some((center, center.distance(a), ang(a), sweep))
}

/// The segment from `a` to `b` with the bulge of a DXF file (the tangent of
/// a quarter of the angle of the arc; more than 0: counterclockwise).
pub(crate) fn bulge_to(path: Path, a: Point, b: Point, bulge: f64) -> Path {
    let chord = b - a;
    if bulge.abs() < 1e-9 || !bulge.is_finite() || chord.length() < 1e-12 {
        return path.line_to(b);
    }
    // The middle of the arc: on the right of the chord for a bulge of more
    // than 0 (y up).
    let top = a.midpoint(b) - chord.perp() * (bulge / 2.0);
    match arc_through(a, top, b) {
        Some((c, r, a0, sweep)) => arc_to(path, c, Point::new(r, 0.0), Point::new(0.0, r), a0, sweep),
        None => path.line_to(b),
    }
}

/// A spline of a file: the degree, the knots, the control points and their
/// weights (none: all 1).
pub(crate) struct Spline {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub points: Vec<Point>,
    pub weights: Vec<f64>,
}

impl Spline {
    /// The spline as cubic curves: exact for a degree up to 3 with no
    /// weights, else with four curves for each piece. `None` if the numbers
    /// do not go together.
    pub fn path(&self) -> Option<Path> {
        let (p, n) = (self.degree, self.points.len());
        let sound = (1..=10).contains(&p)
            && n > p
            && self.knots.len() == n + p + 1
            && self.knots.iter().all(|k| k.is_finite())
            && self.knots.windows(2).all(|w| w[0] <= w[1])
            && (self.weights.is_empty() || (self.weights.len() == n && self.weights.iter().all(|w| *w > 0.0)));
        if !sound {
            return None;
        }
        let rational = self.weights.iter().any(|w| (w - self.weights[0]).abs() > 1e-12);
        let parts = if p > 3 || rational { 4 } else { 1 };
        // The point at `u` with the polynomial of the piece `k`.
        let at = |k: usize, u: f64| -> Point {
            let mut d: Vec<(Point, f64)> = (0..=p)
                .map(|j| {
                    let i = j + k - p;
                    let w = self.weights.get(i).copied().unwrap_or(1.0);
                    (self.points[i] * w, w)
                })
                .collect();
            for r in 1..=p {
                for j in (r..=p).rev() {
                    let i = j + k - p;
                    let span = self.knots[i + p + 1 - r] - self.knots[i];
                    let a = if span > 0.0 { (u - self.knots[i]) / span } else { 0.0 };
                    d[j] = (d[j - 1].0 * (1.0 - a) + d[j].0 * a, d[j - 1].1 * (1.0 - a) + d[j].1 * a);
                }
            }
            d[p].0 * (1.0 / d[p].1)
        };
        let mut path = Path::new();
        for k in p..n {
            let (u0, u1) = (self.knots[k], self.knots[k + 1]);
            if u1 - u0 <= 1e-12 * (self.knots[n] - self.knots[p]).abs() {
                continue;
            }
            let step = (u1 - u0) / f64::from(parts);
            for q in 0..parts {
                let (a, b) = (u0 + step * f64::from(q), u0 + step * f64::from(q + 1));
                // The way at an end, from points near it: this rule is exact
                // for a cubic.
                let h = step * 1e-2;
                let slope = |u: f64, h: f64| (at(k, u + h) - at(k, u - h)) * (1.0 / (2.0 * h));
                let way = |u: f64| (slope(u, h) * 4.0 - slope(u, 2.0 * h)) * (1.0 / 3.0);
                let (pa, pb) = (at(k, a), at(k, b));
                if path.is_empty() {
                    path = path.move_to(pa);
                }
                path = path.cubic_to(pa + way(a) * (step / 3.0), pb - way(b) * (step / 3.0), pb);
            }
        }
        (!path.is_empty()).then_some(path)
    }
}

/// `path` in the other direction. It is one open subpath.
fn reversed(path: &Path) -> Path {
    let mut points = Vec::new();
    let mut out: Vec<PathCmd> = Vec::new();
    for c in &path.cmds {
        match *c {
            PathCmd::MoveTo(p) | PathCmd::LineTo(p) => points.push((p, None)),
            PathCmd::CubicTo(a, b, p) => points.push((p, Some((a, b)))),
            PathCmd::Close => {}
        }
    }
    for i in (0..points.len()).rev() {
        let p = points[i].0;
        out.push(match points.get(i + 1).and_then(|n| n.1) {
            _ if i + 1 == points.len() => PathCmd::MoveTo(p),
            Some((a, b)) => PathCmd::CubicTo(b, a, p),
            None => PathCmd::LineTo(p),
        });
    }
    Path { cmds: out }
}

/// The places of the ends of lines: two ends nearer than [`Places::NEAR_MM`]
/// are one place, also if a line of a grid goes between them.
#[derive(Default)]
struct Places {
    cells: HashMap<(i64, i64), Vec<usize>>,
    points: Vec<Point>,
    /// The pieces with an end at each place.
    pieces: Vec<Vec<usize>>,
}

impl Places {
    const NEAR_MM: f64 = 0.01;

    fn of(&mut self, p: Point) -> usize {
        let cell = |v: f64| (v / Self::NEAR_MM).floor() as i64;
        let (x, y) = (cell(p.x), cell(p.y));
        let near = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .copied()
            .filter(|i| self.points[*i].distance(p) < Self::NEAR_MM)
            .min_by(|a, b| self.points[*a].distance(p).total_cmp(&self.points[*b].distance(p)));
        near.unwrap_or_else(|| {
            self.points.push(p);
            self.pieces.push(Vec::new());
            self.cells.entry((x, y)).or_default().push(self.points.len() - 1);
            self.points.len() - 1
        })
    }

    /// The other piece at a place with two ends.
    fn next(&self, place: usize, i: usize) -> Option<usize> {
        match self.pieces[place].as_slice() {
            &[a, b] if a != b => Some(if a == i { b } else { a }),
            _ => None,
        }
    }
}

/// Joins open subpaths where two of them, and no more, have an end at one
/// place (nearer than 0.01 mm): the lines and arcs of a drawing become its
/// outlines. A path that comes back to its start is closed.
pub(crate) fn chain(subs: Vec<Path>) -> Vec<Path> {
    let mut places = Places::default();
    // A piece that is shorter than the distance of a place joins nothing. It
    // stays only if no other piece is there.
    let mut dots: Vec<usize> = Vec::new();
    let mut open: Vec<Option<(usize, usize)>> = Vec::with_capacity(subs.len());
    for (i, s) in subs.iter().enumerate() {
        let ends = (s.points().next()).zip(s.points().last());
        let Some((a, b)) = ends.filter(|(a, b)| !s.is_closed() && a.is_finite() && b.is_finite()) else {
            open.push(None);
            continue;
        };
        let (ka, kb) = (places.of(a), places.of(b));
        if ka == kb && s.points().all(|p| p.distance(a) < Places::NEAR_MM) {
            dots.push(i);
        } else {
            places.pieces[ka].push(i);
            places.pieces[kb].push(i);
        }
        open.push(Some((ka, kb)));
    }
    let mut used = vec![false; subs.len()];
    for i in dots {
        used[i] = open[i].is_some_and(|(a, _)| !places.pieces[a].is_empty());
    }
    let mut out = Vec::new();
    for i in 0..subs.len() {
        if used[i] {
            continue;
        }
        let Some((start, _)) = open[i] else {
            out.push(subs[i].clone());
            continue;
        };
        // Back to the start of the chain (or once round it).
        let (mut first, mut begin) = (i, start);
        while let Some(j) = places.next(begin, first).filter(|j| *j != i) {
            let Some((a, b)) = open[j] else { break };
            begin = if a == begin { b } else { a };
            first = j;
        }
        // Then along the chain.
        let mut path = Path::new();
        let (mut last, mut end) = (first, begin);
        loop {
            used[last] = true;
            let Some((a, b)) = open[last] else { break };
            let piece = if a == end {
                subs[last].clone()
            } else {
                reversed(&subs[last])
            };
            end = if a == end { b } else { a };
            let skip = usize::from(!path.is_empty());
            path.cmds.extend(piece.cmds.into_iter().skip(skip));
            match places.next(end, last).filter(|j| !used[*j]) {
                Some(j) => last = j,
                None => break,
            }
        }
        if begin == end && path.cmds.len() > 2 {
            path = path.close();
        }
        out.push(path);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn arcs_are_on_their_circle() {
        let c = p(3.0, 4.0);
        for (a0, sweep) in [(0.0, 6.0), (1.0, -4.5), (2.0, 0.3)] {
            let path = arc_to(Path::new(), c, p(5.0, 0.0), p(0.0, 5.0), a0, sweep);
            for q in path.flatten(0.001).iter().flat_map(|l| &l.points) {
                assert!((q.distance(c) - 5.0).abs() < 0.003, "{q:?}");
            }
        }
        // A bulge of 1 is a half circle, on the right of the way (y up).
        let half = bulge_to(Path::new().move_to(p(0.0, 0.0)), p(0.0, 0.0), p(10.0, 0.0), 1.0);
        let low = half.flatten(0.001)[0].points.iter().map(|q| q.y).fold(0.0, f64::min);
        assert!((low + 5.0).abs() < 0.01, "{low}");
    }

    #[test]
    fn a_spline_is_its_curve() {
        // One Bézier piece as a spline of degree 3.
        let pts = [p(0.0, 0.0), p(1.0, 5.0), p(6.0, 5.0), p(9.0, 0.0)];
        let s = Spline {
            degree: 3,
            knots: vec![0.0, 0.0, 0.0, 0.0, 2.0, 2.0, 2.0, 2.0],
            points: pts.to_vec(),
            weights: Vec::new(),
        };
        let path = s.path().unwrap();
        let PathCmd::CubicTo(a, b, c) = path.cmds[1] else {
            panic!()
        };
        assert!(a.distance(pts[1]) < 1e-6 && b.distance(pts[2]) < 1e-6 && c.distance(pts[3]) < 1e-9);
        // A quarter of a circle with weights.
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let s = Spline {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: vec![p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)],
            weights: vec![1.0, w, 1.0],
        };
        for q in s.path().unwrap().flatten(0.001).iter().flat_map(|l| &l.points) {
            assert!((q.length() - 10.0).abs() < 0.005, "{q:?}");
        }
        // Knots that do not go with the points.
        let bad = Spline {
            knots: vec![0.0; 3],
            ..s
        };
        assert!(bad.path().is_none());
    }

    #[test]
    fn pieces_become_outlines() {
        let line = |a: Point, b: Point| Path::new().move_to(a).line_to(b);
        // A triangle out of order and in both directions, and a T.
        let subs = vec![
            line(p(10.0, 0.0), p(5.0, 8.0)),
            line(p(0.0, 0.0), p(10.0, 0.0)),
            line(p(0.0, 0.0), p(5.0, 8.0)),
            line(p(20.0, 0.0), p(30.0, 0.0)),
            line(p(30.0, 0.0), p(40.0, 0.0)),
            line(p(30.0, 0.0), p(30.0, 9.0)),
        ];
        let out = chain(subs);
        assert_eq!(out.len(), 4, "{out:?}");
        assert!(out[0].is_closed());
        assert_eq!(
            out[0].flatten(0.1)[0].points.len(),
            3 + usize::from(out[0].flatten(0.1)[0].points.len() == 4)
        );
        assert!(out[1..].iter().all(|x| !x.is_closed()));
        // An open chain that starts in its middle.
        let out = chain(vec![
            line(p(2.0, 0.0), p(1.0, 0.0)),
            line(p(0.0, 0.0), p(1.0, 0.0)),
            line(p(2.0, 0.0), p(3.0, 5.0)),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].points().count(), 4);
    }

    /// The review of P34: the ends of a line and an arc at 1/8 inch (3.175 mm)
    /// have a small noise, and the edge of a cell of 0.01 mm went between
    /// them: the outline stayed open.
    #[test]
    fn ends_join_at_each_place() {
        let line = |a: Point, b: Point| Path::new().move_to(a).line_to(b);
        for x in [3.175, 9.525, 0.005, 0.01, -3.175] {
            for noise in [1e-15, -1e-15, 1e-9, -1e-9, 0.004] {
                let out = chain(vec![
                    line(p(x, 0.0), p(20.0, 0.0)),
                    line(p(20.0, 0.0), p(20.0, 9.0)),
                    line(p(20.0, 9.0), p(x + noise, noise)),
                ]);
                assert!(out.len() == 1 && out[0].is_closed(), "{x} {noise}: {out:?}");
            }
        }
        // A very short piece between two lines does not keep them apart.
        let out = chain(vec![
            line(p(0.0, 0.0), p(5.0, 0.0)),
            line(p(5.0, 0.0), p(5.0, 0.002)),
            line(p(5.0, 0.002), p(5.0, 7.0)),
        ]);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(chain(vec![line(p(5.0, 0.0), p(5.0, 0.002))]).len(), 1);
    }
}
