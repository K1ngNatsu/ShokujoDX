//! The shape library (P30 Milestone 5, ADR 0316): shapes that a drag puts in
//! the design as a line, a column, a fill or artwork.
//!
//! All shapes are drawn for this program: each one is a few lines of code
//! that give its points in a box from (-1, -1) to (1, 1), Y down.

use emb_geom::region::{self, Join, Region};
use emb_geom::{BBox, Path, Point, Transform, math};
use serde::{Deserialize, Serialize};

use crate::{CurrentProperties, LineBorder, ObjectKind, Rgb, RunningParams, VectorStyle};

/// The groups of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeGroup {
    Basic,
    Stars,
    Arrows,
    Nature,
    Signs,
    Labels,
}

impl ShapeGroup {
    pub const ALL: [ShapeGroup; 6] = [
        ShapeGroup::Basic,
        ShapeGroup::Stars,
        ShapeGroup::Arrows,
        ShapeGroup::Nature,
        ShapeGroup::Signs,
        ShapeGroup::Labels,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ShapeGroup::Basic => "Basic shapes",
            ShapeGroup::Stars => "Stars",
            ShapeGroup::Arrows => "Arrows",
            ShapeGroup::Nature => "Nature",
            ShapeGroup::Signs => "Signs",
            ShapeGroup::Labels => "Labels",
        }
    }
}

macro_rules! shapes {
    ($($id:ident, $group:ident, $name:literal, $aspect:literal;)*) => {
        /// A shape of the library.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum LibShape {
            #[default]
            $($id,)*
        }

        impl LibShape {
            pub const ALL: &[LibShape] = &[$(LibShape::$id,)*];

            /// The English name (the program translates it).
            pub fn name(self) -> &'static str {
                match self { $(LibShape::$id => $name,)* }
            }

            pub fn group(self) -> ShapeGroup {
                match self { $(LibShape::$id => ShapeGroup::$group,)* }
            }

            /// The width for a height of 1 that the shape has by itself.
            pub fn aspect(self) -> f64 {
                match self { $(LibShape::$id => $aspect,)* }
            }
        }
    };
}

shapes! {
    Square, Basic, "Square", 1.0;
    SoftSquare, Basic, "Soft Square", 1.0;
    Circle, Basic, "Circle", 1.0;
    Triangle, Basic, "Triangle", 1.15;
    RightTriangle, Basic, "Right Triangle", 1.0;
    Diamond, Basic, "Diamond", 0.75;
    Pentagon, Basic, "Pentagon", 1.05;
    Hexagon, Basic, "Hexagon", 1.15;
    Octagon, Basic, "Octagon", 1.0;
    Trapezoid, Basic, "Trapezoid", 1.5;
    Parallelogram, Basic, "Parallelogram", 1.6;
    HalfCircle, Basic, "Half Circle", 2.0;
    QuarterCircle, Basic, "Quarter Circle", 1.0;
    RingShape, Basic, "Round Ring", 1.0;
    Star4, Stars, "Star with 4 Points", 1.0;
    Star5, Stars, "Star with 5 Points", 1.05;
    Star6, Stars, "Star with 6 Points", 0.87;
    Star8, Stars, "Star with 8 Points", 1.0;
    Sun, Stars, "Sun", 1.0;
    Seal, Stars, "Seal", 1.0;
    Arrow, Arrows, "Arrow", 1.5;
    TwoWayArrow, Arrows, "Two-Way Arrow", 2.0;
    Chevron, Arrows, "Chevron", 1.0;
    CurvedArrow, Arrows, "Curved Arrow", 1.2;
    Heart, Signs, "Heart", 1.1;
    Cross, Signs, "Cross", 1.0;
    TallCross, Signs, "Tall Cross", 0.65;
    Lightning, Signs, "Lightning", 0.7;
    Shield, Signs, "Shield", 0.85;
    Gear, Signs, "Gear", 1.0;
    House, Signs, "House", 1.0;
    Crown, Signs, "Crown", 1.4;
    Anchor, Signs, "Anchor", 0.85;
    Drop, Nature, "Drop", 0.7;
    Moon, Nature, "Moon", 0.8;
    Leaf, Nature, "Leaf", 1.8;
    Flower, Nature, "Flower", 1.0;
    Daisy, Nature, "Daisy", 1.0;
    Clover, Nature, "Clover", 1.0;
    Tree, Nature, "Fir Tree", 0.75;
    Cloud, Nature, "Cloud", 1.6;
    Fish, Nature, "Fish", 1.9;
    Paw, Nature, "Paw", 1.05;
    Butterfly, Nature, "Butterfly", 1.25;
    SpeechBubble, Labels, "Speech Bubble", 1.4;
    Banner, Labels, "Banner", 3.0;
    Ticket, Labels, "Ticket", 2.0;
    Plaque, Labels, "Plaque", 1.5;
    ScallopFrame, Labels, "Scalloped Oval", 1.4;
    Tag, Labels, "Tag", 1.8;
    Pennant, Labels, "Pennant", 1.8;
    Badge, Labels, "Pointed Badge", 0.85;
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// The point at `deg` (clockwise from the top) and `r` from the center.
fn polar(deg: f64, r: f64) -> Point {
    let a = math::to_radians(deg);
    p(r * math::sin(a), -r * math::cos(a))
}

fn regular(n: u32, from_deg: f64) -> Path {
    let pts: Vec<Point> = (0..n)
        .map(|k| polar(from_deg + 360.0 * f64::from(k) / f64::from(n), 1.0))
        .collect();
    Path::polygon(&pts)
}

fn star(n: u32, inner: f64) -> Path {
    let pts: Vec<Point> = (0..2 * n)
        .map(|k| {
            polar(
                180.0 * f64::from(k) / f64::from(n),
                if k % 2 == 0 { 1.0 } else { inner },
            )
        })
        .collect();
    Path::polygon(&pts)
}

/// `n` round petals: smooth points out at 1, corners in at `inner`.
fn petals(n: u32, inner: f64, wide: f64) -> Path {
    let step = 360.0 / f64::from(n);
    let mut path = Path::new().move_to(polar(-step / 2.0, inner));
    for k in 0..n {
        let c = step * f64::from(k);
        let (a, b) = (polar(c - step / 2.0, inner), polar(c + step / 2.0, inner));
        let tip = polar(c, 1.0);
        let side = polar(c + 90.0, wide * step / 90.0);
        let out = |q: Point| q * (1.0 + (1.0 - inner) * 0.75);
        path = path.cubic_to(out(a), tip - side, tip).cubic_to(tip + side, out(b), b);
    }
    path.close()
}

/// A closed line through `pts` (`true`: smooth there).
fn smooth(pts: &[(f64, f64, bool)]) -> Path {
    let v: Vec<(Point, bool)> = pts.iter().map(|(x, y, s)| (p(*x, *y), *s)).collect();
    Path::through_points(&v, true)
}

fn poly(pts: &[(f64, f64)]) -> Path {
    Path::polygon(&pts.iter().map(|(x, y)| p(*x, *y)).collect::<Vec<_>>())
}

/// The right half `pts` from the top to the bottom, and its mirror half.
fn halves(pts: &[(f64, f64, bool)]) -> Path {
    let mut all = pts.to_vec();
    all.extend(
        pts.iter()
            .rev()
            .filter(|(x, ..)| x.abs() > 1e-9)
            .map(|(x, y, s)| (-x, *y, *s)),
    );
    smooth(&all)
}

/// An ellipse with its center at `c`.
fn oval(c: (f64, f64), rx: f64, ry: f64) -> Path {
    Path::ellipse(p(c.0, c.1), rx, ry)
}

fn seal(n: u32, inner: f64) -> Path {
    let pts: Vec<(Point, bool)> = (0..2 * n)
        .map(|k| {
            (
                polar(
                    180.0 * f64::from(k) / f64::from(n),
                    if k % 2 == 0 { 1.0 } else { inner },
                ),
                true,
            )
        })
        .collect();
    Path::through_points(&pts, true)
}

fn gear() -> Path {
    const TEETH: u32 = 10;
    let step = 360.0 / f64::from(TEETH);
    let pts: Vec<Point> = (0..TEETH)
        .flat_map(|k| {
            let c = step * f64::from(k);
            [
                polar(c - step * 0.30, 0.78),
                polar(c - step * 0.20, 1.0),
                polar(c + step * 0.20, 1.0),
                polar(c + step * 0.30, 0.78),
            ]
        })
        .collect();
    Path::polygon(&pts)
}

fn sun() -> Path {
    const RAYS: u32 = 12;
    star(RAYS, 0.72)
}

/// Waves out round an oval.
fn scallops(n: u32) -> Path {
    let at = |k: u32| polar(360.0 * f64::from(k) / f64::from(n), 0.88);
    let mut path = Path::new().move_to(at(0));
    for k in 0..n {
        let (a, b) = (at(k), at((k + 1) % n));
        path = path.cubic_to(a * 1.22, b * 1.22, b);
    }
    path.close()
}

impl LibShape {
    /// The outer outline and the holes in the box from -1 to 1.
    fn unit(self) -> (Vec<Path>, Vec<Path>) {
        use LibShape as S;
        let one = |path: Path| (vec![path], Vec::new());
        match self {
            S::Square => one(poly(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)])),
            S::SoftSquare => one(Path::rounded_rect(BBox::new(p(-1.0, -1.0), p(1.0, 1.0)), 0.45)),
            S::Circle => one(oval((0.0, 0.0), 1.0, 1.0)),
            S::Triangle => one(poly(&[(0.0, -1.0), (1.0, 1.0), (-1.0, 1.0)])),
            S::RightTriangle => one(poly(&[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)])),
            S::Diamond => one(poly(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)])),
            S::Pentagon => one(regular(5, 0.0)),
            S::Hexagon => one(regular(6, 30.0)),
            S::Octagon => one(regular(8, 22.5)),
            S::Trapezoid => one(poly(&[(-0.55, -1.0), (0.55, -1.0), (1.0, 1.0), (-1.0, 1.0)])),
            S::Parallelogram => one(poly(&[(-0.5, -1.0), (1.0, -1.0), (0.5, 1.0), (-1.0, 1.0)])),
            S::HalfCircle => {
                const K: f64 = 0.552_284_75;
                one(Path::new()
                    .move_to(p(-1.0, 1.0))
                    .cubic_to(p(-1.0, 1.0 - 2.0 * K), p(-K, -1.0), p(0.0, -1.0))
                    .cubic_to(p(K, -1.0), p(1.0, 1.0 - 2.0 * K), p(1.0, 1.0))
                    .close())
            }
            S::QuarterCircle => {
                const K: f64 = 0.552_284_75;
                one(Path::new()
                    .move_to(p(-1.0, 1.0))
                    .line_to(p(-1.0, -1.0))
                    .cubic_to(p(-1.0 + 2.0 * K, -1.0), p(1.0, 1.0 - 2.0 * K), p(1.0, 1.0))
                    .close())
            }
            S::RingShape => (vec![oval((0.0, 0.0), 1.0, 1.0)], vec![oval((0.0, 0.0), 0.6, 0.6)]),
            S::Star4 => one(star(4, 0.38)),
            S::Star5 => one(star(5, 0.42)),
            S::Star6 => one(star(6, 0.577)),
            S::Star8 => one(star(8, 0.6)),
            S::Sun => one(sun()),
            S::Seal => one(seal(18, 0.88)),
            S::Arrow => one(poly(&[
                (-1.0, -0.4),
                (0.15, -0.4),
                (0.15, -1.0),
                (1.0, 0.0),
                (0.15, 1.0),
                (0.15, 0.4),
                (-1.0, 0.4),
            ])),
            S::TwoWayArrow => one(poly(&[
                (-1.0, 0.0),
                (-0.45, -1.0),
                (-0.45, -0.4),
                (0.45, -0.4),
                (0.45, -1.0),
                (1.0, 0.0),
                (0.45, 1.0),
                (0.45, 0.4),
                (-0.45, 0.4),
                (-0.45, 1.0),
            ])),
            S::Chevron => one(poly(&[
                (-1.0, -1.0),
                (0.2, -1.0),
                (1.0, 0.0),
                (0.2, 1.0),
                (-1.0, 1.0),
                (-0.2, 0.0),
            ])),
            S::CurvedArrow => one(Path::new()
                .move_to(p(-1.0, 1.0))
                .cubic_to(p(-1.0, -0.25), p(-0.45, -0.55), p(0.25, -0.55))
                .line_to(p(0.25, -1.0))
                .line_to(p(1.0, -0.2))
                .line_to(p(0.25, 0.6))
                .line_to(p(0.25, 0.15))
                .cubic_to(p(-0.3, 0.15), p(-0.6, 0.35), p(-0.6, 1.0))
                .close()),
            S::Heart => one(Path::new()
                .move_to(p(0.0, -0.55))
                .cubic_to(p(0.15, -0.95), p(0.45, -1.05), p(0.65, -0.98))
                .cubic_to(p(0.95, -0.88), p(1.08, -0.5), p(0.95, -0.15))
                .cubic_to(p(0.8, 0.25), p(0.3, 0.65), p(0.0, 1.0))
                .cubic_to(p(-0.3, 0.65), p(-0.8, 0.25), p(-0.95, -0.15))
                .cubic_to(p(-1.08, -0.5), p(-0.95, -0.88), p(-0.65, -0.98))
                .cubic_to(p(-0.45, -1.05), p(-0.15, -0.95), p(0.0, -0.55))
                .close()),
            S::Cross => {
                const W: f64 = 0.36;
                one(poly(&[
                    (-W, -1.0),
                    (W, -1.0),
                    (W, -W),
                    (1.0, -W),
                    (1.0, W),
                    (W, W),
                    (W, 1.0),
                    (-W, 1.0),
                    (-W, W),
                    (-1.0, W),
                    (-1.0, -W),
                    (-W, -W),
                ]))
            }
            S::TallCross => one(poly(&[
                (-0.27, -1.0),
                (0.27, -1.0),
                (0.27, -0.58),
                (1.0, -0.58),
                (1.0, -0.23),
                (0.27, -0.23),
                (0.27, 1.0),
                (-0.27, 1.0),
                (-0.27, -0.23),
                (-1.0, -0.23),
                (-1.0, -0.58),
                (-0.27, -0.58),
            ])),
            S::Lightning => one(poly(&[
                (0.35, -1.0),
                (-0.9, 0.12),
                (-0.1, 0.12),
                (-0.55, 1.0),
                (0.95, -0.28),
                (0.1, -0.28),
                (0.95, -1.0),
            ])),
            S::Shield => one(Path::new()
                .move_to(p(0.0, -1.0))
                .cubic_to(p(0.35, -0.75), p(0.7, -0.7), p(1.0, -0.72))
                .cubic_to(p(1.05, 0.1), p(0.7, 0.7), p(0.0, 1.0))
                .cubic_to(p(-0.7, 0.7), p(-1.05, 0.1), p(-1.0, -0.72))
                .cubic_to(p(-0.7, -0.7), p(-0.35, -0.75), p(0.0, -1.0))
                .close()),
            S::Gear => (vec![gear()], vec![oval((0.0, 0.0), 0.34, 0.34)]),
            S::House => (
                vec![poly(&[
                    (0.0, -1.0),
                    (1.0, -0.1),
                    (0.75, -0.1),
                    (0.75, 1.0),
                    (-0.75, 1.0),
                    (-0.75, -0.1),
                    (-1.0, -0.1),
                ])],
                vec![poly(&[(-0.22, 0.25), (0.22, 0.25), (0.22, 0.85), (-0.22, 0.85)])],
            ),
            S::Crown => one(poly(&[
                (-1.0, -0.7),
                (-0.5, 0.05),
                (0.0, -1.0),
                (0.5, 0.05),
                (1.0, -0.7),
                (0.8, 1.0),
                (-0.8, 1.0),
            ])),
            S::Anchor => (
                vec![halves(&[
                    (0.0, -1.0, true),
                    (0.26, -0.74, true),
                    (0.13, -0.5, false),
                    (0.13, -0.38, false),
                    (0.42, -0.38, false),
                    (0.42, -0.14, false),
                    (0.13, -0.14, false),
                    (0.13, 0.66, false),
                    (0.62, 0.32, false),
                    (0.52, 0.2, false),
                    (1.0, 0.0, false),
                    (0.95, 0.5, false),
                    (0.82, 0.42, false),
                    (0.0, 1.0, true),
                ])],
                vec![oval((0.0, -0.74), 0.12, 0.12)],
            ),
            S::Drop => one(Path::new()
                .move_to(p(0.0, -1.0))
                .cubic_to(p(0.3, -0.45), p(1.0, 0.0), p(1.0, 0.4))
                .cubic_to(p(1.0, 0.75), p(0.55, 1.0), p(0.0, 1.0))
                .cubic_to(p(-0.55, 1.0), p(-1.0, 0.75), p(-1.0, 0.4))
                .cubic_to(p(-1.0, 0.0), p(-0.3, -0.45), p(0.0, -1.0))
                .close()),
            S::Moon => one(Path::new()
                .move_to(p(0.6, -1.0))
                .cubic_to(p(-0.4, -1.1), p(-1.0, -0.6), p(-1.0, 0.0))
                .cubic_to(p(-1.0, 0.6), p(-0.4, 1.1), p(0.6, 1.0))
                .cubic_to(p(-0.05, 0.7), p(-0.3, 0.4), p(-0.3, 0.0))
                .cubic_to(p(-0.3, -0.4), p(-0.05, -0.7), p(0.6, -1.0))
                .close()),
            S::Leaf => one(Path::new()
                .move_to(p(-1.0, 0.35))
                .cubic_to(p(-0.7, -0.75), p(0.2, -1.25), p(1.0, -0.9))
                .cubic_to(p(0.85, 0.35), p(0.0, 1.35), p(-1.0, 0.35))
                .close()),
            S::Flower => (vec![petals(5, 0.42, 0.55)], vec![oval((0.0, 0.0), 0.2, 0.2)]),
            S::Daisy => (vec![petals(9, 0.45, 0.42)], vec![oval((0.0, 0.0), 0.25, 0.25)]),
            S::Clover => one(petals(4, 0.18, 0.75)),
            S::Tree => one(halves(&[
                (0.0, -1.0, false),
                (0.5, -0.4, false),
                (0.27, -0.4, false),
                (0.75, 0.15, false),
                (0.42, 0.15, false),
                (1.0, 0.72, false),
                (0.17, 0.72, false),
                (0.17, 1.0, false),
            ])),
            S::Cloud => one(Path::new()
                .move_to(p(-0.62, 0.95))
                .cubic_to(p(-1.05, 0.95), p(-1.15, 0.2), p(-0.7, 0.05))
                .cubic_to(p(-0.8, -0.55), p(-0.35, -0.75), p(-0.15, -0.5))
                .cubic_to(p(0.05, -1.15), p(0.7, -0.95), p(0.62, -0.2))
                .cubic_to(p(1.1, -0.2), p(1.15, 0.95), p(0.65, 0.95))
                .close()),
            S::Fish => (
                vec![
                    Path::new()
                        .move_to(p(-1.0, 0.0))
                        .cubic_to(p(-0.7, -0.75), p(-0.1, -1.1), p(0.55, -0.2))
                        .line_to(p(1.0, -0.8))
                        .cubic_to(p(0.85, -0.25), p(0.85, 0.25), p(1.0, 0.8))
                        .line_to(p(0.55, 0.2))
                        .cubic_to(p(-0.1, 1.1), p(-0.7, 0.75), p(-1.0, 0.0))
                        .close(),
                ],
                vec![oval((-0.55, -0.18), 0.07, 0.13)],
            ),
            S::Paw => (
                vec![
                    Path::new()
                        .move_to(p(0.0, -0.05))
                        .cubic_to(p(0.4, -0.05), p(0.75, 0.45), p(0.6, 0.8))
                        .cubic_to(p(0.45, 1.1), p(0.2, 0.85), p(0.0, 0.85))
                        .cubic_to(p(-0.2, 0.85), p(-0.45, 1.1), p(-0.6, 0.8))
                        .cubic_to(p(-0.75, 0.45), p(-0.4, -0.05), p(0.0, -0.05))
                        .close(),
                    oval((-0.8, -0.1), 0.2, 0.28),
                    oval((-0.32, -0.62), 0.22, 0.33),
                    oval((0.32, -0.62), 0.22, 0.33),
                    oval((0.8, -0.1), 0.2, 0.28),
                ],
                Vec::new(),
            ),
            S::Butterfly => one(halves(&[
                (0.0, -0.35, false),
                (0.6, -0.95, true),
                (1.0, -0.65, true),
                (0.65, 0.05, false),
                (0.8, 0.6, true),
                (0.4, 0.95, true),
                (0.0, 0.35, false),
            ])),
            S::SpeechBubble => one(Path::new()
                .move_to(p(-0.7, -1.0))
                .line_to(p(0.7, -1.0))
                .cubic_to(p(0.87, -1.0), p(1.0, -0.85), p(1.0, -0.65))
                .line_to(p(1.0, 0.15))
                .cubic_to(p(1.0, 0.35), p(0.87, 0.5), p(0.7, 0.5))
                .line_to(p(-0.1, 0.5))
                .line_to(p(-0.6, 1.0))
                .line_to(p(-0.5, 0.5))
                .line_to(p(-0.7, 0.5))
                .cubic_to(p(-0.87, 0.5), p(-1.0, 0.35), p(-1.0, 0.15))
                .line_to(p(-1.0, -0.65))
                .cubic_to(p(-1.0, -0.85), p(-0.87, -1.0), p(-0.7, -1.0))
                .close()),
            S::Banner => one(poly(&[
                (-1.0, -0.4),
                (-0.68, -0.4),
                (-0.68, -1.0),
                (0.68, -1.0),
                (0.68, -0.4),
                (1.0, -0.4),
                (0.86, 0.3),
                (1.0, 1.0),
                (0.5, 1.0),
                (0.5, 0.55),
                (-0.5, 0.55),
                (-0.5, 1.0),
                (-1.0, 1.0),
                (-0.86, 0.3),
            ])),
            S::Ticket => one(Path::new()
                .move_to(p(-1.0, -1.0))
                .line_to(p(1.0, -1.0))
                .line_to(p(1.0, -0.35))
                .cubic_to(p(0.77, -0.35), p(0.77, 0.35), p(1.0, 0.35))
                .line_to(p(1.0, 1.0))
                .line_to(p(-1.0, 1.0))
                .line_to(p(-1.0, 0.35))
                .cubic_to(p(-0.77, 0.35), p(-0.77, -0.35), p(-1.0, -0.35))
                .close()),
            S::Plaque => {
                const X: f64 = 0.76;
                const Y: f64 = 0.64;
                one(Path::new()
                    .move_to(p(-X, -1.0))
                    .line_to(p(X, -1.0))
                    .cubic_to(p(X, -0.8), p(0.87, -Y), p(1.0, -Y))
                    .line_to(p(1.0, Y))
                    .cubic_to(p(0.87, Y), p(X, 0.8), p(X, 1.0))
                    .line_to(p(-X, 1.0))
                    .cubic_to(p(-X, 0.8), p(-0.87, Y), p(-1.0, Y))
                    .line_to(p(-1.0, -Y))
                    .cubic_to(p(-0.87, -Y), p(-X, -0.8), p(-X, -1.0))
                    .close())
            }
            S::ScallopFrame => one(scallops(16)),
            S::Tag => (
                vec![poly(&[
                    (-1.0, 0.0),
                    (-0.55, -1.0),
                    (1.0, -1.0),
                    (1.0, 1.0),
                    (-0.55, 1.0),
                ])],
                vec![oval((-0.6, 0.0), 0.1, 0.18)],
            ),
            S::Pennant => one(poly(&[(-1.0, -1.0), (1.0, 0.0), (-1.0, 1.0)])),
            S::Badge => one(Path::new()
                .move_to(p(-1.0, -1.0))
                .line_to(p(1.0, -1.0))
                .line_to(p(1.0, 0.35))
                .line_to(p(0.0, 1.0))
                .line_to(p(-1.0, 0.35))
                .close()),
        }
    }

    /// The outlines and the holes of the shape in the box `b`.
    pub fn paths(self, b: BBox) -> (Vec<Path>, Vec<Path>) {
        let (outer, holes) = self.unit();
        // The shape touches all four sides of the box.
        let own = outer
            .iter()
            .flat_map(|q| q.flatten(0.002))
            .flat_map(|l| l.points)
            .fold(None::<BBox>, |b, q| {
                let one = BBox::new(q, q);
                Some(b.map_or(one, |b| b.union(one)))
            })
            .unwrap_or(BBox::new(p(-1.0, -1.0), p(1.0, 1.0)));
        let c = own.center();
        let t = Transform::translate(-c.x, -c.y)
            .then(Transform::scale(
                b.width() / own.width().max(1e-9),
                b.height() / own.height().max(1e-9),
            ))
            .then(Transform::translate(b.center().x, b.center().y));
        let all = |v: Vec<Path>| v.iter().map(|q| q.transformed(&t)).collect();
        (all(outer), all(holes))
    }

    /// The box `width_mm` wide or high (the larger side) with the proportions
    /// of the shape and its center at `c`.
    pub fn own_box(self, c: Point, size_mm: f64) -> BBox {
        let a = self.aspect();
        let (w, h) = if a >= 1.0 {
            (size_mm, size_mm / a)
        } else {
            (size_mm * a, size_mm)
        };
        BBox::from_center_size(c, w, h)
    }
}

/// The area of the shape stays free by this much on the inside of a column,
/// in mm.
const FREE_MM: f64 = 0.4;
/// A column along an outline is not made narrower than this, in mm.
const NARROWEST_MM: f64 = 1.0;

/// The width of the column along the outlines, `width_mm` or narrower, so
/// that the column does not go over itself and the holes stay open; and the
/// holes that have room for a column that is not much narrower than the
/// column of the outline (the eye of a fish has not).
fn column_width(outer: &[Path], holes: Vec<Path>, width_mm: f64) -> (f64, Vec<Path>) {
    /// This part of the area is at least as wide as the column.
    const WIDE_PART: f64 = 0.85;
    /// The column gets at most this much narrower for a hole.
    const FOR_A_HOLE: f64 = 0.6;
    let area = |paths: &[Path], holes: &[Path]| {
        let all: Vec<Path> = paths.iter().chain(holes).cloned().collect();
        crate::shaping::even_odd(&Path::joined(&all))
    };
    let count = |r: &[Region]| (r.len(), r.iter().map(|r| r.holes.len()).sum::<usize>());
    // The parts and the holes are the same after the column took its room.
    let fits = |r: &[Region], w: f64| {
        let left = region::offset(r, -(w / 2.0 + FREE_MM), Join::Round);
        if r.is_empty() || count(&left) != count(r) {
            return false;
        }
        // No large part that is narrower than the column (a petal, an arm).
        let size = |r: &[Region]| r.iter().map(Region::area).sum::<f64>();
        let open = region::offset(&left, w / 2.0 + FREE_MM, Join::Round);
        size(&open) > size(r) * WIDE_PART
    };
    // The column in a hole goes at most half of the way to its middle: nearer,
    // its stitches lie over each other.
    let open = |hole: &[Region], w: f64| !region::offset(hole, -w, Join::Round).is_empty();
    let widest = |r: &[Region], hole: Option<&[Region]>, most: f64| {
        let mut w = most;
        while w > NARROWEST_MM && !(fits(r, w) && hole.is_none_or(|h| open(h, w))) {
            w = (w - 0.1).max(NARROWEST_MM);
        }
        w
    };
    let mut width = widest(&area(outer, &[]), None, width_mm);
    let least = (width * FOR_A_HOLE).max(NARROWEST_MM);
    let mut kept: Vec<Path> = Vec::new();
    for hole in holes {
        let with: Vec<Path> = kept.iter().chain([&hole]).cloned().collect();
        let (all, own) = (area(outer, &with), area(std::slice::from_ref(&hole), &[]));
        let w = widest(&all, Some(&own), width);
        if w >= least && fits(&all, w) && open(&own, w) {
            width = w;
            kept = with;
        }
    }
    (width, kept)
}

/// What a shape of the library becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeMake {
    Line,
    /// A satin column along the outline.
    Column,
    #[default]
    Fill,
    Artwork,
}

/// The object of shape `s` in the box `b` with the settings of new objects.
/// `None` if the box is too small. A column is narrower than `column_mm`
/// where the shape has no room for it ([`column_width`]).
pub fn object(
    s: LibShape,
    b: BBox,
    make: ShapeMake,
    now: &CurrentProperties,
    column_mm: f64,
    color: Rgb,
) -> Option<ObjectKind> {
    if !(b.width() >= 0.5 && b.height() >= 0.5) {
        return None;
    }
    let (outer, holes) = s.paths(b);
    let all = || Path::joined(outer.iter().chain(&holes));
    Some(match make {
        ShapeMake::Line => ObjectKind::Running {
            path: all(),
            params: now.running.clone(),
        },
        ShapeMake::Column => {
            let (width, holes) = column_width(&outer, holes, column_mm);
            ObjectKind::Running {
                path: Path::joined(outer.iter().chain(&holes)),
                params: RunningParams {
                    border: Some(LineBorder {
                        column: now.satin.clone(),
                        ..LineBorder::new(width, now.satin.pattern)
                    }),
                    ..RunningParams::default()
                },
            }
        }
        ShapeMake::Fill => ObjectKind::Fill {
            outer: Path::joined(&outer),
            holes,
            params: now.fill.clone(),
        },
        ShapeMake::Artwork => ObjectKind::Vector {
            path: all(),
            style: VectorStyle::stroked(color),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes that are the same on both sides of their middle: a point
    /// at the wrong place shows here.
    #[test]
    fn round_shapes_are_the_same_on_both_sides() {
        for (name, shape) in [
            ("gear", gear()),
            ("sun", sun()),
            ("seal", seal(12, 0.86)),
            ("scallops", scallops(12)),
        ] {
            let points: Vec<Point> = shape.flatten(0.001).into_iter().flat_map(|l| l.points).collect();
            for q in &points {
                let mirrored = p(-q.x, q.y);
                let near = points
                    .iter()
                    .map(|r| r.distance(mirrored))
                    .fold(f64::INFINITY, f64::min);
                assert!(near < 0.02, "{name}: {q:?}, {near}");
            }
        }
    }

    /// Each shape fills its box, has no edge that crosses another one, and
    /// its holes are in it.
    #[test]
    fn each_shape_is_a_good_outline() {
        let b = BBox::new(p(10.0, -5.0), p(50.0, 25.0));
        for &s in LibShape::ALL {
            let (outer, holes) = s.paths(b);
            let flat = |v: &[Path]| -> Vec<Vec<Point>> {
                v.iter()
                    .flat_map(|q| q.flatten(0.01))
                    .map(|l| {
                        assert!(l.closed, "{s:?}");
                        l.points
                    })
                    .collect()
            };
            let (o, h) = (flat(&outer), flat(&holes));
            let own = BBox::from_points(o.iter().flatten().copied()).unwrap();
            assert!(
                own.min.distance(b.min) < 0.1 && own.max.distance(b.max) < 0.1,
                "{s:?} {own:?}"
            );
            for ring in o.iter().chain(&h) {
                let n = ring.len();
                for i in 0..n {
                    for j in i + 2..n {
                        if (j + 1) % n == i {
                            continue;
                        }
                        let (a, c) = ((ring[i], ring[(i + 1) % n]), (ring[j], ring[(j + 1) % n]));
                        assert!(
                            !emb_geom::spine::segments_cross(a.0, a.1, c.0, c.1),
                            "{s:?} crosses itself at {:?}",
                            a.0
                        );
                    }
                }
            }
            for q in h.iter().flatten() {
                assert!(emb_geom::region::rings_contain(&o, *q), "{s:?}: a hole outside");
            }
            let sized = s.own_box(p(0.0, 0.0), 30.0);
            assert!((sized.width().max(sized.height()) - 30.0).abs() < 1e-9);
        }
    }

    #[test]
    fn each_kind_of_object() {
        let now = CurrentProperties::default();
        let b = BBox::new(p(0.0, 0.0), p(30.0, 30.0));
        let make = |m| object(LibShape::RingShape, b, m, &now, 3.0, Rgb(1, 2, 3)).unwrap();
        assert!(matches!(make(ShapeMake::Line), ObjectKind::Running { params, .. } if params.border.is_none()));
        assert!(
            matches!(make(ShapeMake::Column), ObjectKind::Running { params, .. } if params.border.as_ref().is_some_and(|b| b.width_mm == 3.0))
        );
        assert!(matches!(make(ShapeMake::Fill), ObjectKind::Fill { holes, .. } if holes.len() == 1));
        assert!(matches!(make(ShapeMake::Artwork), ObjectKind::Vector { .. }));
        let none = BBox::new(p(0.0, 0.0), p(0.0, f64::NAN));
        assert!(object(LibShape::Heart, none, ShapeMake::Fill, &now, 3.0, Rgb(1, 2, 3)).is_none());
    }
}
