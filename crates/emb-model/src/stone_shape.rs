//! The shapes of rhinestones (P34 Milestone 2, ADR 0362): round stones with
//! an SS size, and stones of other shapes with a width and a length in mm.
//!
//! A shape stands upright round its middle: its length is along Y and its
//! tip (drop, navette, triangle, star) is up, at −Y. An angle turns it
//! clockwise on the screen.

use emb_geom::{BBox, Point, math};
use serde::{Deserialize, Serialize};

/// The smallest and the largest side of a stone that is not round, mm.
pub const SHAPE_MM: (f64, f64) = (1.0, 50.0);

/// The shape of a stone, seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoneShape {
    /// A round stone with an SS size.
    #[default]
    Round,
    Square,
    Rectangle,
    Oval,
    /// Two arcs that meet in two tips.
    Navette,
    /// Round at the bottom, with a tip at the top.
    Drop,
    Triangle,
    Hexagon,
    Heart,
    Star,
}

impl StoneShape {
    pub const ALL: [StoneShape; 10] = [
        StoneShape::Round,
        StoneShape::Square,
        StoneShape::Rectangle,
        StoneShape::Oval,
        StoneShape::Navette,
        StoneShape::Drop,
        StoneShape::Triangle,
        StoneShape::Hexagon,
        StoneShape::Heart,
        StoneShape::Star,
    ];

    /// A round stone, with a size by its SS number.
    pub fn is_round(&self) -> bool {
        *self == StoneShape::Round
    }

    /// The English name, for the layers and groups of a cutter file.
    pub fn id(self) -> &'static str {
        match self {
            StoneShape::Round => "Round",
            StoneShape::Square => "Square",
            StoneShape::Rectangle => "Rectangle",
            StoneShape::Oval => "Oval",
            StoneShape::Navette => "Navette",
            StoneShape::Drop => "Drop",
            StoneShape::Triangle => "Triangle",
            StoneShape::Hexagon => "Hexagon",
            StoneShape::Heart => "Heart",
            StoneShape::Star => "Star",
        }
    }

    /// The name in the language of the program.
    pub fn name(self) -> &'static str {
        use emb_geom::text;
        match self {
            StoneShape::Round => text::tr("Round"),
            StoneShape::Square => text::tr("Square stone"),
            StoneShape::Rectangle => text::tr("Rectangle stone"),
            StoneShape::Oval => text::tr("Oval stone"),
            StoneShape::Navette => text::tr("Navette"),
            StoneShape::Drop => text::tr("Drop"),
            StoneShape::Triangle => text::tr("Triangle stone"),
            StoneShape::Hexagon => text::tr("Hexagon stone"),
            StoneShape::Heart => text::tr("Heart stone"),
            StoneShape::Star => text::tr("Star stone"),
        }
    }

    /// `true` for a shape with one size: its length comes from its width.
    pub fn has_one_size(self) -> bool {
        matches!(
            self,
            StoneShape::Square | StoneShape::Triangle | StoneShape::Hexagon | StoneShape::Star
        )
    }

    /// The width and the length that a new stone of the shape has.
    pub fn usual_size(self) -> (f64, f64) {
        match self {
            StoneShape::Rectangle | StoneShape::Oval => (4.0, 6.0),
            StoneShape::Navette => (3.0, 6.0),
            StoneShape::Drop => (3.5, 6.0),
            _ => (4.0, 4.0),
        }
    }

    /// The length of a stone of the shape with the width `w` and the length
    /// `l` that the user set.
    fn length(self, w: f64, l: f64) -> f64 {
        match self {
            StoneShape::Round | StoneShape::Square => w,
            // The rows of a regular shape.
            StoneShape::Triangle => w * 0.75f64.sqrt(),
            StoneShape::Hexagon => w / 0.75f64.sqrt(),
            StoneShape::Star => w * (1.0 + math::cos(PI / 5.0)) / (2.0 * math::sin(0.4 * PI)),
            // An arc of a navette and the tip of a drop need the length.
            StoneShape::Navette => l.max(w),
            StoneShape::Drop => l.max(1.05 * w),
            StoneShape::Rectangle | StoneShape::Oval | StoneShape::Heart => l,
        }
    }

    /// The outline with the width `w` and the length `l`, `n` points for a
    /// curved one. The middle of its box is at (0, 0).
    pub fn outline(self, w: f64, l: f64, n: usize) -> Vec<Point> {
        let clean = |v: f64| {
            if v.is_finite() {
                v.clamp(SHAPE_MM.0, SHAPE_MM.1)
            } else {
                SHAPE_MM.0
            }
        };
        let w = clean(w);
        let l = self.length(w, clean(l));
        let (hw, hl) = (w / 2.0, l / 2.0);
        let p = Point::new;
        let turn = |i: usize, n: usize| 2.0 * PI * i as f64 / n as f64;
        match self {
            StoneShape::Square | StoneShape::Rectangle => vec![p(-hw, -hl), p(hw, -hl), p(hw, hl), p(-hw, hl)],
            StoneShape::Round | StoneShape::Oval => (0..n)
                .map(|i| p(hw * math::sin(turn(i, n)), -hl * math::cos(turn(i, n))))
                .collect(),
            StoneShape::Navette => {
                // Each side is an arc through the two tips and the widest
                // place, with its center on the X axis.
                let r = (hl * hl + hw * hw) / (2.0 * hw);
                let half = math::atan2(hl, r - hw);
                let side = |k: usize, sign: f64| {
                    let a = half * (2.0 * k as f64 / (n / 2) as f64 - 1.0);
                    p(sign * (r * math::cos(a) - (r - hw)), sign * r * math::sin(a))
                };
                (0..n / 2)
                    .map(|k| side(k, 1.0))
                    .chain((0..n / 2).map(|k| side(k, -1.0)))
                    .collect()
            }
            StoneShape::Drop => {
                // A circle at the bottom and its two tangents to the tip.
                let c = p(0.0, hl - hw);
                let a = math::atan2((((l - hw) / hw).powi(2) - 1.0).max(0.0).sqrt(), 1.0);
                let mut out = vec![p(0.0, -hl)];
                out.extend((0..=n).map(|i| {
                    let t = a + (2.0 * PI - 2.0 * a) * i as f64 / n as f64;
                    p(c.x + hw * math::sin(t), c.y - hw * math::cos(t))
                }));
                out
            }
            StoneShape::Triangle => vec![p(0.0, -hl), p(hw, hl), p(-hw, hl)],
            StoneShape::Hexagon => {
                let q = l / 4.0;
                vec![p(0.0, -hl), p(hw, -q), p(hw, q), p(0.0, hl), p(-hw, q), p(-hw, -q)]
            }
            StoneShape::Star => fit(
                (0..10).map(|i| {
                    let r = if i % 2 == 0 { 1.0 } else { 0.45 };
                    p(r * math::sin(turn(i, 10)), -r * math::cos(turn(i, 10)))
                }),
                w,
                l,
            ),
            StoneShape::Heart => fit(
                (0..n).map(|i| {
                    let t = turn(i, n);
                    let s = math::sin(t);
                    let y =
                        13.0 * math::cos(t) - 5.0 * math::cos(2.0 * t) - 2.0 * math::cos(3.0 * t) - math::cos(4.0 * t);
                    p(16.0 * s * s * s, -y)
                }),
                w,
                l,
            ),
        }
    }
}

use std::f64::consts::PI;

/// The points in a box of `w` × `l` mm round (0, 0).
fn fit(points: impl Iterator<Item = Point>, w: f64, l: f64) -> Vec<Point> {
    let pts: Vec<Point> = points.collect();
    let Some(b) = BBox::from_points(pts.iter().copied()) else {
        return pts;
    };
    let c = b.center();
    (pts.iter())
        .map(|q| Point::new((q.x - c.x) * w / b.width(), (q.y - c.y) * l / b.height()))
        .collect()
}

fn edges(ring: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
}

/// `true` if `p` is in the closed ring.
pub fn contains(ring: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(ring) {
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// The most distance from a point in the ring to the ring: the radius of the
/// largest circle in it.
pub fn depth(ring: &[Point]) -> f64 {
    let Some(b) = BBox::from_points(ring.iter().copied()) else {
        return 0.0;
    };
    let at = |p: Point| {
        if !contains(ring, p) {
            return 0.0;
        }
        (edges(ring).map(|(r, s)| p.distance_to_segment(r, s))).fold(f64::INFINITY, f64::min)
    };
    // The best place of a grid, then of finer grids round it.
    let (mut best, mut depth) = (b.center(), at(b.center()));
    let (mut w, mut h) = (b.width() / 2.0, b.height() / 2.0);
    for _ in 0..12 {
        let c = best;
        for x in -4..=4 {
            for y in -4..=4 {
                let p = Point::new(c.x + w * f64::from(x) / 4.0, c.y + h * f64::from(y) / 4.0);
                let d = at(p);
                if d > depth {
                    (best, depth) = (p, d);
                }
            }
        }
        (w, h) = (w * 0.4, h * 0.4);
    }
    depth
}

/// The distance from `p` to the area of the ring (0 inside it).
pub fn distance_to(ring: &[Point], p: Point) -> f64 {
    if contains(ring, p) {
        return 0.0;
    }
    edges(ring)
        .map(|(a, b)| p.distance_to_segment(a, b))
        .fold(f64::INFINITY, f64::min)
}

/// The distance between the areas of two rings (0 if they touch).
pub fn distance(a: &[Point], b: &[Point]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return f64::INFINITY;
    }
    if contains(a, b[0]) || contains(b, a[0]) {
        return 0.0;
    }
    let crosses = |(p, q): (Point, Point)| {
        edges(b).any(|(r, s)| {
            Point::crossing(p, q, r, s).is_some_and(|(t, u)| (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
        })
    };
    if edges(a).any(crosses) {
        return 0.0;
    }
    let one = |x: &[Point], y: &[Point]| {
        x.iter()
            .flat_map(|p| edges(y).map(|(r, s)| p.distance_to_segment(r, s)))
            .fold(f64::INFINITY, f64::min)
    };
    one(a, b).min(one(b, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_depth_is_the_radius_of_the_largest_circle_inside() {
        let of = |s: StoneShape, w: f64, l: f64| depth(&s.outline(w, l, 48));
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} {b}");
        near(of(StoneShape::Square, 4.0, 4.0), 2.0);
        near(of(StoneShape::Rectangle, 4.0, 9.0), 2.0);
        // The circle of the drop is below the middle of its box.
        near(of(StoneShape::Drop, 3.0, 9.0), 1.5);
        near(of(StoneShape::Triangle, 6.0, 0.0), 3.0 / 3f64.sqrt());
        near(of(StoneShape::Hexagon, 4.0, 0.0), 2.0);
        for s in StoneShape::ALL {
            let (w, l) = s.usual_size();
            assert!((0.2 * w..=0.5 * w + 1e-9).contains(&of(s, w, l)), "{s:?}");
        }
    }

    #[test]
    fn each_shape_has_its_size() {
        for s in StoneShape::ALL {
            for (w, l) in [(4.0, 4.0), (3.0, 7.0), (6.0, 2.0), (f64::NAN, 4.0), (-1.0, 1e9)] {
                for n in [32, 64] {
                    let o = s.outline(w, l, n);
                    let b = BBox::from_points(o.iter().copied()).unwrap();
                    assert!(o.iter().all(|p| p.is_finite()), "{s:?}");
                    assert!(b.width() <= 50.0 + 1e-9 && b.height() <= 60.0, "{s:?} {b:?}");
                    // The middle of the box is at (0, 0); a curve of 32
                    // points stops a little before its edge.
                    assert!(b.center().length() < 0.01 * b.height(), "{s:?} {b:?}");
                    if w == 3.0 {
                        assert!((b.width() - 3.0).abs() < 0.03, "{s:?} {b:?}");
                        if !s.has_one_size() && s != StoneShape::Round {
                            assert!((b.height() - 7.0).abs() < 0.03, "{s:?} {b:?}");
                        }
                    }
                    assert!(contains(&o, Point::ZERO), "{s:?}");
                }
            }
        }
        // The tip of a drop is up, and a regular hexagon has equal sides.
        let drop = StoneShape::Drop.outline(3.0, 6.0, 32);
        assert_eq!(drop[0], Point::new(0.0, -3.0));
        let hex = StoneShape::Hexagon.outline(4.0, 0.0, 32);
        for (a, b) in edges(&hex) {
            assert!((a.distance(b) - 4.0 / 3f64.sqrt()).abs() < 1e-9);
        }
    }

    #[test]
    fn distances_between_outlines() {
        let sq = StoneShape::Square.outline(4.0, 4.0, 32);
        let at = |x: f64, y: f64| -> Vec<Point> { sq.iter().map(|p| *p + Point::new(x, y)).collect() };
        assert!((distance(&sq, &at(5.0, 1.0)) - 1.0).abs() < 1e-9);
        assert!((distance(&sq, &at(7.0, 8.0)) - 5.0).abs() < 1e-9);
        assert_eq!(distance(&sq, &at(1.0, 1.0)), 0.0);
        assert_eq!(distance(&sq, &sq), 0.0);
        assert_eq!(distance_to(&sq, Point::ZERO), 0.0);
        assert!((distance_to(&sq, Point::new(5.0, 6.0)) - 5.0).abs() < 1e-9);
        // A cross of two bars: no corner of one is in the other.
        let bar = StoneShape::Rectangle.outline(1.0, 9.0, 32);
        let turned: Vec<Point> = bar.iter().map(|p| p.perp()).collect();
        assert_eq!(distance(&bar, &turned), 0.0);
    }
}
