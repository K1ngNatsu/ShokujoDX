//! Lettering baselines: the line that the letters stand on (P4 Milestone 3,
//! ADR 0017).
//!
//! Layout first puts the letters on a straight line in lettering space (see
//! `lettering`). A baseline then moves each letter as one rigid shape: the
//! anchor of the letter (the middle of its advance, on its line) goes to the
//! point at the same distance along the baseline, and the letter turns with
//! the baseline there. The letters do not bend.

use emb_geom::{Path, Point, Transform, math};
use serde::{Deserialize, Serialize};

/// The smallest radius of an arc or circle line, in mm.
pub const MIN_RADIUS_MM: f64 = 2.0;

/// The line that the letters stand on, in lettering space.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Baseline {
    /// The X axis.
    #[default]
    Straight,
    /// A circle arc through the origin. Clockwise: the center is
    /// `radius_mm` below the origin and the letters stand on the outside
    /// (text over the top of the circle). Counter-clockwise: the center is
    /// above the origin and the letters hang on the inside (text along the
    /// bottom of the circle).
    Arc { radius_mm: f64, clockwise: bool },
    /// As `Arc`, but the center of the circle is the origin: the text starts
    /// at the top (clockwise) or at the bottom (counter-clockwise). A change
    /// of the radius keeps the center where it is.
    Circle { radius_mm: f64, clockwise: bool },
    /// A path drawn by the user, from its first point. Letters past the
    /// ends continue in a straight line.
    Path { path: Path },
    /// As `Circle`, on an oval (ADR 0292): the origin is the center, the
    /// distances go along the oval, and the oval is turned clockwise by
    /// `tilt_deg` with its text.
    Oval {
        rx_mm: f64,
        ry_mm: f64,
        clockwise: bool,
        #[serde(default, skip_serializing_if = "is_zero")]
        tilt_deg: f64,
    },
    /// The lines of a badge (ADR 0293) round the origin: the first line goes
    /// over the top of an oval, the last line along its bottom (from left to
    /// right, its letters upright), in one ring with the first; the lines
    /// between them are straight, in the middle. One line: only the top.
    Badge {
        /// The radii of the inner side of the ring.
        rx_mm: f64,
        ry_mm: f64,
        /// The height of the straight lines, in percent of the height of
        /// the lettering.
        #[serde(default = "hundred", skip_serializing_if = "is_hundred")]
        middle_percent: f64,
    },
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn hundred() -> f64 {
    100.0
}

fn is_hundred(v: &f64) -> bool {
    *v == 100.0
}

/// The part of a badge that a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeLine {
    Top,
    Middle,
    Bottom,
}

impl BadgeLine {
    /// The place of line `line` of `lines`.
    pub fn of(line: usize, lines: usize) -> BadgeLine {
        if line == 0 {
            BadgeLine::Top
        } else if line + 1 >= lines {
            BadgeLine::Bottom
        } else {
            BadgeLine::Middle
        }
    }
}

/// How far the arcs of a badge go to each side of the top and the bottom,
/// in degrees on the oval: the two lines keep a space between them at the
/// left and the right.
pub const BADGE_SWEEP_DEG: f64 = 75.0;

impl Baseline {
    pub fn is_straight(&self) -> bool {
        *self == Baseline::Straight
    }

    /// The radius of an arc or circle.
    pub fn radius(&self) -> Option<f64> {
        match self {
            Baseline::Arc { radius_mm, .. } | Baseline::Circle { radius_mm, .. } => Some(*radius_mm),
            _ => None,
        }
    }

    /// The two radii of an oval or a badge.
    pub fn radii(&self) -> Option<(f64, f64)> {
        match self {
            Baseline::Oval { rx_mm, ry_mm, .. } | Baseline::Badge { rx_mm, ry_mm, .. } => Some((*rx_mm, *ry_mm)),
            _ => None,
        }
    }

    pub fn is_badge(&self) -> bool {
        matches!(self, Baseline::Badge { .. })
    }

    /// The baseline of an arc of a badge whose letters are `letter_mm` high,
    /// in the ring from the radii of the badge to `ring_mm` outside of them.
    /// `self` for a baseline that is not a badge.
    pub fn badge_arc(&self, bottom: bool, ring_mm: f64, letter_mm: f64) -> Baseline {
        match self {
            Baseline::Badge { rx_mm, ry_mm, .. } => {
                // The letters are in the middle of the ring. Those of the
                // bottom stand on its outer side.
                let more = (ring_mm - letter_mm) / 2.0 + if bottom { letter_mm } else { 0.0 };
                Baseline::Oval {
                    rx_mm: rx_mm + more,
                    ry_mm: ry_mm + more,
                    clockwise: !bottom,
                    tilt_deg: 0.0,
                }
            }
            other => other.clone(),
        }
    }

    /// The longest text on an arc of a badge ([`BADGE_SWEEP_DEG`]), in mm.
    /// `None` for a baseline that is not an oval.
    pub fn sweep_length(&self) -> Option<f64> {
        match self {
            Baseline::Oval { rx_mm, ry_mm, .. } => {
                Some(2.0 * Oval::new(*rx_mm, *ry_mm).length_to(math::to_radians(BADGE_SWEEP_DEG)))
            }
            _ => None,
        }
    }

    /// The center of an arc, a circle, an oval or a badge, in lettering space.
    pub fn center(&self) -> Option<Point> {
        match *self {
            Baseline::Arc { radius_mm, clockwise } => {
                Some(Point::new(0.0, if clockwise { radius_mm } else { -radius_mm }))
            }
            Baseline::Circle { .. } | Baseline::Oval { .. } | Baseline::Badge { .. } => Some(Point::ZERO),
            _ => None,
        }
    }

    /// The length of a path baseline. Justification uses it: left starts
    /// the text at the start of the path, center puts the middle of the
    /// text at the middle of the path, right ends it at the end.
    pub fn path_length(&self) -> Option<f64> {
        match self {
            Baseline::Path { path } => Some(Track::new(path).length()),
            _ => None,
        }
    }

    /// The point at distance `x` along the line `y` mm below the baseline
    /// (lines go down), and the direction of the line there in degrees
    /// (clockwise on screen, 0 = to the right). On a path, the direction is
    /// that of the chord from `x - half` to `x + half`.
    pub fn frame(&self, x: f64, y: f64, half: f64) -> (Point, f64) {
        match self {
            Baseline::Straight => (Point::new(x, y), 0.0),
            Baseline::Arc { radius_mm, clockwise } => arc_frame(*radius_mm, *clockwise, x, y),
            Baseline::Circle { radius_mm, clockwise } => {
                let (p, deg) = arc_frame(*radius_mm, *clockwise, x, y);
                let r = radius_mm.max(MIN_RADIUS_MM);
                let dy = if *clockwise { -r } else { r };
                (Point::new(p.x, p.y + dy), deg)
            }
            Baseline::Path { path } => Track::new(path).frame(x, y, half),
            Baseline::Oval {
                rx_mm,
                ry_mm,
                clockwise,
                tilt_deg,
            } => {
                let (p, deg) = oval_frame(*rx_mm, *ry_mm, *clockwise, x, y);
                if *tilt_deg == 0.0 || !tilt_deg.is_finite() {
                    return (p, deg);
                }
                (Transform::rotate_deg(*tilt_deg).apply(p), deg + tilt_deg)
            }
            // The top line (the layout gives each line its own part).
            Baseline::Badge { rx_mm, ry_mm, .. } => oval_frame(*rx_mm, *ry_mm, true, x, y),
        }
    }

    /// The baseline ready for many calls of [`Follow::frame`].
    pub fn follow(&self) -> Follow<'_> {
        Follow {
            baseline: self,
            track: match self {
                Baseline::Path { path } => Some(Track::new(path)),
                _ => None,
            },
        }
    }

    /// Moves a letter from the straight layout onto the baseline: its anchor
    /// `(x, y)` goes to [`Baseline::frame`] and it turns with the line.
    /// `half` is half the advance of the letter.
    pub fn letter_transform(&self, x: f64, y: f64, half: f64) -> Transform {
        if self.is_straight() {
            return Transform::IDENTITY;
        }
        let (p, deg) = self.frame(x, y, half);
        Transform::translate(-x, -y)
            .then(Transform::rotate_deg(deg))
            .then(Transform::translate(p.x, p.y))
    }

    /// Points on the line of `y`, from distance `from` to `to`, at most
    /// `step` mm apart (to draw the baseline).
    pub fn polyline(&self, from: f64, to: f64, y: f64, step: f64) -> Vec<Point> {
        let n = (((to - from).abs() / step.max(0.01)).ceil() as usize).clamp(1, 2000);
        (0..=n)
            .map(|i| self.frame(from + (to - from) * i as f64 / n as f64, y, 0.5).0)
            .collect()
    }
}

/// A baseline with its path measured one time ([`Baseline::follow`]).
pub struct Follow<'a> {
    baseline: &'a Baseline,
    track: Option<Track>,
}

impl Follow<'_> {
    /// As [`Baseline::frame`].
    pub fn frame(&self, x: f64, y: f64, half: f64) -> (Point, f64) {
        match &self.track {
            Some(t) => t.frame(x, y, half),
            None => self.baseline.frame(x, y, half),
        }
    }
}

/// Arc baseline through the origin (see [`Baseline::Arc`]).
fn arc_frame(radius: f64, clockwise: bool, x: f64, y: f64) -> (Point, f64) {
    let r = radius.max(MIN_RADIUS_MM);
    if clockwise {
        // Lower lines are nearer the center.
        let rl = (r - y).max(MIN_RADIUS_MM);
        let phi = x / rl;
        (
            Point::new(rl * math::sin(phi), r - rl * math::cos(phi)),
            math::to_degrees(phi),
        )
    } else {
        let rl = (r + y).max(MIN_RADIUS_MM);
        let phi = x / rl;
        (
            Point::new(rl * math::sin(phi), rl * math::cos(phi) - r),
            -math::to_degrees(phi),
        )
    }
}

/// Text round an oval with its center at the origin: from the top to the
/// right (`clockwise`, the letters stand on the outside), or from the bottom
/// to the right (the letters hang on the inside).
fn oval_frame(rx: f64, ry: f64, clockwise: bool, x: f64, y: f64) -> (Point, f64) {
    // Lower lines are nearer the center (clockwise), or farther from it.
    let more = if clockwise { -y } else { y };
    let oval = Oval::new(rx + more, ry + more);
    let t = oval.angle_at(x);
    let (sin, cos) = (math::sin(t), math::cos(t));
    let (across, down) = (oval.rx * sin, oval.ry * cos);
    let deg = math::to_degrees(math::atan2(oval.ry * sin, oval.rx * cos));
    if clockwise {
        (Point::new(across, -down), deg)
    } else {
        (Point::new(across, down), -deg)
    }
}

/// An oval with distances along it. The angle `t` goes from the top to the
/// right end (a quarter turn): the point is (rx sin t, ry cos t).
struct Oval {
    rx: f64,
    ry: f64,
}

/// The steps of a quarter of an oval for its length (Simpson's rule, two
/// parts each).
const QUARTER_STEPS: usize = 48;

impl Oval {
    fn new(rx: f64, ry: f64) -> Oval {
        let radius = |r: f64| {
            if r.is_finite() {
                r.max(MIN_RADIUS_MM)
            } else {
                MIN_RADIUS_MM
            }
        };
        Oval {
            rx: radius(rx),
            ry: radius(ry),
        }
    }

    /// The distance for a small change of the angle at `t`.
    fn speed(&self, t: f64) -> f64 {
        math::hypot(self.rx * math::cos(t), self.ry * math::sin(t))
    }

    fn piece(&self, a: f64, b: f64) -> f64 {
        (b - a) / 6.0 * (self.speed(a) + 4.0 * self.speed((a + b) / 2.0) + self.speed(b))
    }

    /// The distance from the top to the angle `t` (0 to a quarter turn).
    fn length_to(&self, t: f64) -> f64 {
        let h = t / QUARTER_STEPS as f64;
        (0..QUARTER_STEPS)
            .map(|i| self.piece(i as f64 * h, (i + 1) as f64 * h))
            .sum()
    }

    /// The angle in the first quarter at the distance `d` from the top.
    fn quarter_angle(&self, d: f64) -> f64 {
        let h = std::f64::consts::FRAC_PI_2 / QUARTER_STEPS as f64;
        let mut at = 0.0;
        for i in 0..QUARTER_STEPS {
            let a = i as f64 * h;
            let len = self.piece(a, a + h);
            if at + len >= d || i + 1 == QUARTER_STEPS {
                // Newton's method in the step.
                let mut t = a + h * ((d - at) / len).clamp(0.0, 1.0);
                for _ in 0..4 {
                    t -= (at + self.piece(a, t) - d) / self.speed(t);
                }
                return t.clamp(a, a + h);
            }
            at += len;
        }
        std::f64::consts::FRAC_PI_2
    }

    /// The angle at the distance `d` along the oval, also negative and more
    /// than one time round it.
    fn angle_at(&self, d: f64) -> f64 {
        if self.rx == self.ry {
            return d / self.rx;
        }
        if !d.is_finite() {
            return 0.0;
        }
        let quarter = self.length_to(std::f64::consts::FRAC_PI_2);
        let k = (d / quarter).floor();
        let rest = d - k * quarter;
        // Each second quarter is the mirror image of the one before it.
        if k.rem_euclid(2.0) == 0.0 {
            k * std::f64::consts::FRAC_PI_2 + self.quarter_angle(rest)
        } else {
            (k + 1.0) * std::f64::consts::FRAC_PI_2 - self.quarter_angle(quarter - rest)
        }
    }
}

/// A path as a polyline with distances along it.
struct Track {
    points: Vec<Point>,
    /// Distance from the start to each point.
    at: Vec<f64>,
}

impl Track {
    fn new(path: &Path) -> Track {
        let mut points: Vec<Point> = Vec::new();
        for pl in path.flatten(0.02) {
            for p in pl.points {
                if points.last().is_none_or(|q| q.distance(p) > 1e-9) {
                    points.push(p);
                }
            }
        }
        let mut at = Vec::with_capacity(points.len());
        let mut d = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                d += points[i - 1].distance(*p);
            }
            at.push(d);
        }
        Track { points, at }
    }

    fn length(&self) -> f64 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The point at distance `s`, past the ends on the end directions.
    fn point(&self, s: f64) -> Point {
        let n = self.points.len();
        if n == 0 {
            return Point::new(s, 0.0);
        }
        if n == 1 {
            return self.points[0] + Point::new(s, 0.0);
        }
        let i = match self.at.partition_point(|&d| d <= s) {
            0 => 1,
            i if i >= n => n - 1,
            i => i,
        };
        let (a, b) = (self.points[i - 1], self.points[i]);
        let len = self.at[i] - self.at[i - 1];
        a.lerp(b, (s - self.at[i - 1]) / len)
    }

    fn frame(&self, x: f64, y: f64, half: f64) -> (Point, f64) {
        let half = half.max(0.25);
        let d = self.point(x + half) - self.point(x - half);
        let deg = math::to_degrees(math::atan2(d.y, d.x));
        let (s, c) = math::sin_cos_deg(deg);
        // Down from the line: the direction turned a quarter clockwise.
        (self.point(x) + Point::new(-s, c) * y, deg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-6
    }

    #[test]
    fn straight_is_the_identity() {
        let b = Baseline::Straight;
        assert_eq!(b.frame(3.0, 4.0, 1.0), (Point::new(3.0, 4.0), 0.0));
        assert_eq!(b.letter_transform(3.0, 4.0, 1.0), Transform::IDENTITY);
    }

    #[test]
    fn arcs_go_round_their_centers() {
        let r = 20.0;
        let quarter = std::f64::consts::FRAC_PI_2 * r;
        let cw = Baseline::Arc {
            radius_mm: r,
            clockwise: true,
        };
        assert!(close(cw.frame(0.0, 0.0, 1.0).0, Point::ZERO));
        let (p, deg) = cw.frame(quarter, 0.0, 1.0);
        assert!(close(p, Point::new(r, r)), "{p:?}");
        assert!((deg - 90.0).abs() < 1e-9);
        // A lower line is on a smaller circle, at the same angle for the
        // same distance along it.
        let (p, _) = cw.frame(std::f64::consts::FRAC_PI_2 * 15.0, 5.0, 1.0);
        assert!(close(p, Point::new(15.0, r)), "{p:?}");
        let ccw = Baseline::Arc {
            radius_mm: r,
            clockwise: false,
        };
        let (p, deg) = ccw.frame(quarter, 0.0, 1.0);
        assert!(close(p, Point::new(r, -r)), "{p:?}");
        assert!((deg + 90.0).abs() < 1e-9);
        assert_eq!(ccw.center(), Some(Point::new(0.0, -r)));
        // A letter on top of the clockwise arc turns with it: its top
        // points away from the center.
        let t = cw.letter_transform(quarter, 0.0, 1.0);
        let up = t.apply(Point::new(quarter, -1.0)) - t.apply(Point::new(quarter, 0.0));
        assert!(close(up, Point::new(1.0, 0.0)), "{up:?}");
    }

    #[test]
    fn circles_keep_the_center_at_the_origin() {
        let top = Baseline::Circle {
            radius_mm: 30.0,
            clockwise: true,
        };
        assert!(close(top.frame(0.0, 0.0, 1.0).0, Point::new(0.0, -30.0)));
        let bottom = Baseline::Circle {
            radius_mm: 30.0,
            clockwise: false,
        };
        assert!(close(bottom.frame(0.0, 0.0, 1.0).0, Point::new(0.0, 30.0)));
        let ring = top.polyline(0.0, 2.0 * std::f64::consts::PI * 30.0, 0.0, 1.0);
        assert!(ring.iter().all(|p| (p.length() - 30.0).abs() < 1e-6));
    }

    /// ADR 0292: a circle is an oval of two equal radii, and equal distances
    /// along an oval are equal steps on it, in all of its quarters.
    #[test]
    fn ovals_go_by_distance() {
        for clockwise in [true, false] {
            let circle = Baseline::Circle {
                radius_mm: 30.0,
                clockwise,
            };
            let near = |rx: f64| Baseline::Oval {
                rx_mm: rx,
                ry_mm: 30.0,
                clockwise,
                tilt_deg: 0.0,
            };
            for x in [-120.0, -40.0, 0.0, 3.0, 47.0, 200.0] {
                for y in [0.0, 8.0] {
                    let (p, a) = circle.frame(x, y, 1.0);
                    let turn = |a: f64, b: f64| (a - b + 540.0).rem_euclid(360.0) - 180.0;
                    let (q, b) = near(30.0).frame(x, y, 1.0);
                    assert!(p.distance(q) < 1e-9 && turn(a, b).abs() < 1e-9, "{x} {y}");
                    // The long way (two radii) gives the same.
                    let (q, b) = near(30.0 + 1e-9).frame(x, y, 1.0);
                    assert!(p.distance(q) < 1e-6 && turn(a, b).abs() < 1e-5, "{x} {y} {p:?} {q:?}");
                }
            }
            let oval = Baseline::Oval {
                rx_mm: 60.0,
                ry_mm: 15.0,
                clockwise,
                tilt_deg: 20.0,
            };
            let back = Transform::rotate_deg(-20.0);
            let mut last = oval.frame(-300.0, 0.0, 1.0).0;
            for i in 1..3000 {
                let (p, deg) = oval.frame(-300.0 + f64::from(i) * 0.2, 0.0, 1.0);
                let step = p - last;
                assert!((step.length() - 0.2).abs() < 0.002, "{i}: {}", step.length());
                let along = math::to_degrees(math::atan2(step.y, step.x));
                assert!(((along - deg + 540.0).rem_euclid(360.0) - 180.0).abs() < 2.0, "{i}");
                let q = back.apply(p);
                assert!(((q.x / 60.0).powi(2) + (q.y / 15.0).powi(2) - 1.0).abs() < 1e-6);
                last = p;
            }
        }
        // Values from a damaged file give points.
        for (rx, ry, x) in [
            (f64::NAN, 5.0, 3.0),
            (0.0, -4.0, 3.0),
            (1e6, 2.0, 1e9),
            (9.0, 5.0, f64::INFINITY),
        ] {
            let b = Baseline::Oval {
                rx_mm: rx,
                ry_mm: ry,
                clockwise: true,
                tilt_deg: 0.0,
            };
            let (p, deg) = b.frame(x, 0.0, 1.0);
            assert!(p.x.is_finite() && p.y.is_finite() && deg.is_finite(), "{rx} {ry} {x}");
        }
    }

    #[test]
    fn paths_and_their_ends() {
        // An L: 10 mm to the right, then 10 mm down.
        let b = Baseline::Path {
            path: Path::new()
                .move_to(Point::new(0.0, 0.0))
                .line_to(Point::new(10.0, 0.0))
                .line_to(Point::new(10.0, 10.0)),
        };
        assert_eq!(b.path_length(), Some(20.0));
        let (p, deg) = b.frame(5.0, 0.0, 1.0);
        assert!(close(p, Point::new(5.0, 0.0)) && deg.abs() < 1e-9);
        let (p, deg) = b.frame(15.0, 2.0, 1.0);
        // Down from a line that goes down is to the left.
        assert!(close(p, Point::new(8.0, 5.0)), "{p:?}");
        assert!((deg - 90.0).abs() < 1e-9);
        // Past the ends: straight on.
        assert!(close(b.frame(-3.0, 0.0, 1.0).0, Point::new(-3.0, 0.0)));
        assert!(close(b.frame(25.0, 0.0, 1.0).0, Point::new(10.0, 15.0)));
        // At the corner, the letter takes the chord direction.
        assert!((b.frame(10.0, 0.0, 2.0).1 - 45.0).abs() < 1e-9);
        let json = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<Baseline>(&json).unwrap(), b);
    }
}
