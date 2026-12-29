//! The rows of a motif fill (P5 Milestone 4; P31 Milestone 4, ADR 0323):
//! where each row is, how large its motifs are, and how the warp bends them.
//! The stitch engine sews these rows, and the handles of the layout
//! (`crate::layout`) are at one of their motifs.

use emb_geom::math::sin;
use emb_geom::{BBox, Point, math};
use serde::{Deserialize, Serialize};

use crate::motif::Motif;

/// Shortest motif repeat, mm.
pub const MIN_REPEAT_MM: f64 = 0.5;
/// Most motifs in one row, column or run, and most rows.
pub const MAX_REPEATS: usize = 20_000;

/// More settings of a motif fill (P31 Milestone 4).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MotifMore {
    /// The motif of the return rows (each second row); `None`: the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<Motif>,
    /// The sizes change a little, so that whole motifs and whole rows go
    /// from one side of the shape to the other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fit: bool,
    /// A motif that the edge of the shape would cut does not sew.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// The rows bend. `None`: the ball of before, if it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warp: Option<Warp>,
}

impl MotifMore {
    pub fn is_standard(&self) -> bool {
        *self == MotifMore::default()
    }
}

/// How the rows of a motif fill bend.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Warp {
    pub kind: WarpKind,
    /// How much, in percent.
    pub percent: f64,
    /// Perspective: the far side is at the last row, not at the first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpKind {
    /// As on a ball that you see from the front.
    Globe,
    /// As on a floor: the motifs get smaller to the far side.
    Perspective,
}

impl Warp {
    pub fn new(kind: WarpKind) -> Warp {
        let percent = match kind {
            WarpKind::Globe => 100.0,
            WarpKind::Perspective => 60.0,
        };
        Warp {
            kind,
            percent,
            flip: false,
        }
    }

    /// The amounts that the panel gives, in percent.
    pub fn range(kind: WarpKind) -> std::ops::RangeInclusive<f64> {
        match kind {
            WarpKind::Globe => 10.0..=100.0,
            WarpKind::Perspective => 10.0..=80.0,
        }
    }

    /// The amount that sews, 0 to 1.
    fn amount(&self) -> f64 {
        let max = Warp::range(self.kind).end() / 100.0;
        if self.percent.is_finite() {
            (self.percent / 100.0).clamp(0.0, max)
        } else {
            0.0
        }
    }
}

/// The sizes of a motif fill.
#[derive(Debug, Clone, Copy)]
pub struct MotifSizes<'a> {
    pub length_mm: f64,
    pub height_mm: f64,
    /// The distance of the rows.
    pub spacing_mm: f64,
    pub angle_deg: f64,
    pub stagger: f64,
    pub gradient: f64,
    pub globe: bool,
    pub more: &'a MotifMore,
    /// A motif has its middle here; it is the middle of the warp too.
    pub center: Option<Point>,
}

/// One row: its middle across the rows, the start of its first motif, and
/// the length and the height of its motifs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotifRow {
    pub v: f64,
    pub start: f64,
    /// No motif starts at or after this.
    pub end: f64,
    pub length: f64,
    pub height: f64,
    /// A return row.
    pub odd: bool,
}

/// The rows of a motif fill over a shape.
#[derive(Debug, Clone)]
pub struct MotifGrid {
    /// Along the rows, and across them.
    pub dir: Point,
    pub across: Point,
    pub rows: Vec<MotifRow>,
    /// The middle and the reach of the warp.
    center: Point,
    reach: f64,
    warp: Option<Warp>,
    /// The first and the last place of the shape across the rows.
    v: (f64, f64),
}

/// The lowest and the highest value of `f`.
fn span(pts: &[Point], f: impl Fn(&Point) -> f64) -> (f64, f64) {
    pts.iter()
        .map(f)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

impl MotifGrid {
    /// The rows over the outlines `pts` of a shape.
    pub fn new(pts: &[Point], s: &MotifSizes) -> Option<MotifGrid> {
        let middle = BBox::from_points(pts.iter().copied())?.center();
        let center = s.center.unwrap_or(middle);
        let reach = pts.iter().map(|q| q.distance(center)).fold(0.0, f64::max);
        let (sn, cs) = math::sin_cos_deg(s.angle_deg);
        let (dir, n) = (Point::new(cs, sn), Point::new(-sn, cs));
        let warp = s
            .more
            .warp
            .or(s.globe.then(|| Warp::new(WarpKind::Globe)))
            .filter(|w| w.amount() > 0.0);
        let globe = warp.is_some_and(|w| w.kind == WarpKind::Globe);
        // The area to lay rows over (u along the rows, v across them).
        let corners = [
            center + Point::new(-reach, -reach),
            center + Point::new(reach, -reach),
            center + Point::new(reach, reach),
            center + Point::new(-reach, reach),
        ];
        let cover: &[Point] = if globe { &corners } else { pts };
        let (u0, u1) = span(cover, |q| q.dot(dir));
        let (v0, v1) = span(cover, |q| q.dot(n));
        let mut grid = MotifGrid {
            dir,
            across: n,
            rows: Vec::new(),
            center,
            reach,
            warp,
            v: (v0, v1),
        };
        let spacing = s.spacing_mm.max(MIN_REPEAT_MM);
        let size_at = |v: f64| {
            let t = if v1 > v0 {
                ((v - v0) / (v1 - v0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // The panel gives 0.25 to 4; a wrong value in a file stays in a range that sews.
            1.0 + (s.gradient.clamp(0.05, 20.0) - 1.0) * t
        };
        // (middle, size, return row) of each row.
        let mut middles: Vec<(f64, f64, bool)> = Vec::new();
        let fit = s.more.fit;
        let far = |v: f64| grid.far(v);
        let step = |v: f64| spacing * (size_at(v) * far(v)).max(0.02);
        if fit {
            let (s0, s1) = span(pts, |q| q.dot(n));
            // The edges of the rows, then as many as come nearest to the
            // other side of the shape, made larger or smaller to end there.
            let mut edges = vec![s0];
            while edges[edges.len() - 1] < s1 && edges.len() < MAX_REPEATS {
                let last = edges[edges.len() - 1];
                edges.push(last + step(last));
            }
            if let [.., a, b] = edges[..]
                && edges.len() > 2
                && s1 - a < b - s1
            {
                edges.pop();
            }
            let last = edges[edges.len() - 1];
            let f = if last > s0 && s1 > s0 {
                (s1 - s0) / (last - s0)
            } else {
                1.0
            };
            let (first, end) = (step(s0) * f, (edges.len() >= 2).then(|| last - edges[edges.len() - 2]));
            let mut edges: Vec<f64> = edges.iter().map(|e| s0 + (e - s0) * f).collect();
            // A warp can need rows past the shape.
            let mut before = Vec::new();
            while globe && before.last().copied().unwrap_or(s0) > v0 && before.len() < MAX_REPEATS {
                before.push(before.last().copied().unwrap_or(s0) - first);
            }
            let odd = before.len();
            before.reverse();
            before.append(&mut edges);
            let end = end.unwrap_or(first).max(1e-3) * f;
            while globe && before[before.len() - 1] < v1 && before.len() < MAX_REPEATS {
                before.push(before[before.len() - 1] + end);
            }
            for (i, w) in before.windows(2).enumerate() {
                let v = (w[0] + w[1]) / 2.0;
                middles.push((v, (w[1] - w[0]) / spacing, (i + odd) % 2 == 1));
            }
        } else if let Some(c) = s.center {
            // Back to the first row, then on from the row of the center.
            let mut back = Vec::new();
            let mut v = c.dot(n);
            while v > v0 - step(v) && back.len() < MAX_REPEATS {
                v -= step(v - step(v));
                back.push(v);
            }
            let mut odd = back.len() % 2 == 1;
            back.reverse();
            let mut v = c.dot(n);
            while v < v1 + step(v) && back.len() < 2 * MAX_REPEATS {
                back.push(v);
                v += step(v);
            }
            for v in back {
                middles.push((v, size_at(v) * far(v), odd));
                odd = !odd;
            }
        } else {
            let mut v = v0 + step(v0) / 2.0;
            while v < v1 + spacing && middles.len() < MAX_REPEATS {
                middles.push((v, size_at(v) * far(v), middles.len() % 2 == 1));
                v += step(v);
            }
        }
        let cu = center.dot(dir);
        let mut rows = Vec::with_capacity(middles.len());
        for (v, g, odd) in middles {
            // The perspective makes the motifs shorter, not the row.
            let narrow = far(v);
            let mut l = (s.length_mm * g / narrow).max(MIN_REPEAT_MM);
            let height = s.height_mm * g;
            // The row before the perspective makes it narrow.
            let least = far(v - height).min(far(v + height));
            let (from, to) = if least < 1.0 {
                (cu + (u0 - cu).min(0.0) / least, cu + (u1 - cu).max(0.0) / least)
            } else {
                (u0, u1)
            };
            let stagger = |l: f64| if odd { s.stagger * l } else { 0.0 };
            let start = if fit {
                let (s0, s1) = span(pts, |q| q.dot(dir));
                if s1 > s0 {
                    l = (s1 - s0) / ((s1 - s0) / l).round().max(1.0);
                }
                from - l + (s0 - from + stagger(l)).rem_euclid(l)
            } else if s.center.is_some() {
                from - l + (cu - l / 2.0 - from + stagger(l)).rem_euclid(l)
            } else if from < u0 {
                // The perspective keeps a motif in the middle.
                from - l + (cu - l / 2.0 - from + stagger(l)).rem_euclid(l)
            } else {
                u0 - l + stagger(l).rem_euclid(l)
            };
            rows.push(MotifRow {
                v,
                start,
                end: to,
                length: l,
                height,
                odd,
            });
        }
        grid.rows = rows;
        Some(grid)
    }

    /// How large the perspective leaves the motifs at `v` (1: as they are).
    fn far(&self, v: f64) -> f64 {
        match self.warp {
            Some(w) if w.kind == WarpKind::Perspective && self.v.1 > self.v.0 => {
                let t = ((v - self.v.0) / (self.v.1 - self.v.0)).clamp(0.0, 1.0);
                1.0 - w.amount() * if w.flip { t } else { 1.0 - t }
            }
            _ => 1.0,
        }
    }

    pub fn is_warped(&self) -> bool {
        self.warp.is_some()
    }

    /// Where the warp puts the point `p`.
    pub fn warped(&self, p: Point) -> Point {
        match self.warp {
            None => p,
            Some(w) if w.kind == WarpKind::Globe => {
                let q = globe(p, self.center, self.reach);
                let a = w.amount();
                if a < 1.0 { p.lerp(q, a) } else { q }
            }
            Some(_) => {
                let (u, v) = (p.dot(self.dir), p.dot(self.across));
                let cu = self.center.dot(self.dir);
                self.dir * (cu + (u - cu) * self.far(v)) + self.across * v
            }
        }
    }

    /// The middle of the motif that is nearest to `p` (in a row that is no
    /// return row).
    pub fn motif_near(&self, p: Point) -> Option<Point> {
        let (u, v) = (p.dot(self.dir), p.dot(self.across));
        let row = (self.rows.iter().filter(|r| !r.odd)).min_by(|a, b| (a.v - v).abs().total_cmp(&(b.v - v).abs()))?;
        let k = ((u - row.start) / row.length - 0.5).round();
        let at = row.start + (k + 0.5) * row.length;
        Some(self.warped(self.dir * at + self.across * row.v))
    }
}

/// Moves `p` as on a ball of radius `r` round `c`.
fn globe(p: Point, c: Point, r: f64) -> Point {
    let d = p - c;
    let dist = d.length();
    if dist <= 0.0 || r <= 0.0 {
        return p;
    }
    let t = (dist / r).min(1.0);
    c + d * (r * sin(std::f64::consts::FRAC_PI_2 * t) / dist)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Point> {
        [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec()
    }

    fn sizes(more: &MotifMore) -> MotifSizes<'_> {
        MotifSizes {
            length_mm: 6.0,
            height_mm: 4.0,
            spacing_mm: 6.5,
            angle_deg: 0.0,
            stagger: 0.0,
            gradient: 1.0,
            globe: false,
            more,
            center: None,
        }
    }

    #[test]
    fn a_fit_ends_at_the_sides_of_the_shape() {
        for gradient in [1.0, 2.0] {
            let more = MotifMore {
                fit: true,
                ..Default::default()
            };
            let g = MotifGrid::new(
                &square(),
                &MotifSizes {
                    gradient,
                    ..sizes(&more)
                },
            )
            .unwrap();
            for r in &g.rows {
                let n = 40.0 / r.length;
                assert!((n - n.round()).abs() < 1e-9, "{r:?}");
                let k = r.start / r.length;
                assert!((k - k.round()).abs() < 1e-9, "{r:?}");
            }
            let (a, b) = (g.rows[0], g.rows[g.rows.len() - 1]);
            // The first row starts at the top, the last one ends at the bottom.
            assert!((a.v - a.height / 4.0 * 6.5 / 2.0).abs() < 1e-6, "{a:?}");
            assert!((b.v + b.height / 4.0 * 6.5 / 2.0 - 30.0).abs() < 1e-6, "{b:?}");
        }
    }

    #[test]
    fn a_center_has_a_motif_in_its_middle() {
        let c = Point::new(11.0, 8.0);
        for (warp, gradient) in [
            (None, 1.0),
            (None, 2.5),
            (Some(WarpKind::Globe), 1.0),
            (Some(WarpKind::Perspective), 1.0),
        ] {
            let more = MotifMore {
                warp: warp.map(Warp::new),
                ..Default::default()
            };
            let s = MotifSizes {
                center: Some(c),
                gradient,
                angle_deg: 20.0,
                ..sizes(&more)
            };
            let g = MotifGrid::new(&square(), &s).unwrap();
            assert!(g.motif_near(c).unwrap().distance(c) < 1e-9, "{warp:?}");
            // The rows cover the shape.
            let (v0, v1) = g.v;
            assert!(g.rows[0].v < v0 + 6.5 && g.rows[g.rows.len() - 1].v > v1 - 6.5 * gradient);
        }
    }

    /// A shape at another place has the same motifs.
    #[test]
    fn a_perspective_does_not_depend_on_the_place() {
        let more = MotifMore {
            warp: Some(Warp::new(WarpKind::Perspective)),
            ..Default::default()
        };
        let heights = |dy: f64| -> Vec<f64> {
            let shape: Vec<Point> = square().iter().map(|p| *p + Point::new(0.0, dy)).collect();
            let grid = MotifGrid::new(&shape, &sizes(&more)).unwrap();
            grid.rows.iter().map(|r| r.height).collect()
        };
        let first = heights(0.0);
        assert!(first.len() > 3 && first[0] < first[first.len() - 1]);
        // (20 rows of 6.5 mm.)
        for dy in [130.0, -130.0] {
            let other = heights(dy);
            assert_eq!(other.len(), first.len());
            assert!(
                first.iter().zip(&other).all(|(a, b)| (a - b).abs() < 1e-6),
                "{first:?} {other:?}"
            );
        }
    }

    #[test]
    fn a_perspective_is_small_at_the_far_side() {
        for flip in [false, true] {
            let more = MotifMore {
                warp: Some(Warp {
                    flip,
                    ..Warp::new(WarpKind::Perspective)
                }),
                ..Default::default()
            };
            let g = MotifGrid::new(&square(), &sizes(&more)).unwrap();
            let (a, b) = (g.rows[0].height, g.rows[g.rows.len() - 1].height);
            assert_eq!(a < b, !flip);
            // Each row covers the width of the shape.
            for r in g.rows.iter().filter(|r| r.v < 30.0) {
                let at = |u: f64| g.warped(Point::new(u, r.v)).x;
                assert!(at(r.start) <= 0.0 && at(r.end) >= 40.0 - 1e-9, "{r:?}");
            }
        }
    }
}
