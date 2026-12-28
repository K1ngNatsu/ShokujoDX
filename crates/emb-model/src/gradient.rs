//! Gradients in vector artwork (P34 Milestone 1, ADR 0360): the fill of a
//! vector object that goes from color to color, along a line or from a
//! center out.
//!
//! A gradient is artwork: it sews nothing. Convert to Fill makes the group
//! of gradient fills from a straight one ([`fills`], ADR 0047).

use emb_geom::{Path, Point, Transform};
use serde::{Deserialize, Serialize};

use crate::{FillParams, Rgb};

/// The most colors of a gradient. A file with more keeps the first, the
/// last and the ones in between that change the look the most.
pub const MAX_STOPS: usize = 16;
/// The most threads that Convert makes from one gradient.
pub const MAX_THREADS: usize = 6;

/// A color at a place of a gradient: 0 at the start, 1 at the end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    pub at: f64,
    pub color: Rgb,
}

/// How the colors go over the shape, in design coordinates (mm). Outside of
/// the gradient, the first and the last color go on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum GradientShape {
    /// Along the line from `from` to `to`. The lines of one color are square
    /// to it.
    Linear { from: Point, to: Point },
    /// From `center` out to an ellipse: `u` and `v` go from the center to its
    /// edge (a circle: square to each other and of one length).
    Radial { center: Point, u: Point, v: Point },
}

/// The gradient of the fill of a vector object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    #[serde(flatten)]
    pub shape: GradientShape,
    /// The colors, with rising places.
    pub stops: Vec<GradientStop>,
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| {
        (f64::from(x) + (f64::from(y) - f64::from(x)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// How far two colors are from each other (0 to 441).
fn apart(a: Rgb, b: Rgb) -> f64 {
    let d = |x: u8, y: u8| (f64::from(x) - f64::from(y)).powi(2);
    (d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)).sqrt()
}

/// The color of sorted stops at `t`.
fn color_of(stops: &[GradientStop], t: f64) -> Rgb {
    let i = stops.partition_point(|s| s.at <= t);
    match (i.checked_sub(1).and_then(|k| stops.get(k)), stops.get(i)) {
        (Some(a), Some(b)) => mix(
            a.color,
            b.color,
            ((t - a.at) / (b.at - a.at).max(1e-12)).clamp(0.0, 1.0),
        ),
        (Some(s), None) | (None, Some(s)) => s.color,
        (None, None) => Rgb(128, 128, 128),
    }
}

/// `stops` in order, each place from 0 to 1, with at most `most` of them:
/// the ones that change the look the least go first.
fn clean_stops(stops: &[GradientStop], most: usize) -> Vec<GradientStop> {
    let mut out: Vec<GradientStop> = Vec::new();
    // As in SVG: a place that is before the one of the last stop moves to it.
    for s in stops.iter().filter(|s| s.at.is_finite()) {
        let at = s.at.clamp(0.0, 1.0).max(out.last().map_or(0.0, |l| l.at));
        out.push(GradientStop { at, color: s.color });
    }
    while out.len() > most.max(2) {
        let k = (1..out.len() - 1)
            .min_by(|&i, &j| {
                let loss = |i: usize| {
                    let (a, b) = (out[i - 1], out[i + 1]);
                    let w = b.at - a.at;
                    let t = if w > 0.0 { (out[i].at - a.at) / w } else { 0.5 };
                    apart(out[i].color, mix(a.color, b.color, t)) * w
                };
                loss(i).total_cmp(&loss(j))
            })
            .unwrap_or(1);
        out.remove(k);
    }
    out
}

impl Gradient {
    /// A gradient with its stops in order. `None` if there is no color, or if
    /// it has no length.
    pub fn new(shape: GradientShape, stops: &[GradientStop]) -> Option<Gradient> {
        let g = Gradient {
            shape,
            stops: clean_stops(stops, MAX_STOPS),
        };
        g.is_sound().then_some(g)
    }

    /// The place of a gradient that goes over the whole of `path`: at
    /// `angle_deg` (0: to the right, 90: down), or round from its middle.
    pub fn place_over(path: &Path, round: bool, angle_deg: f64) -> Option<GradientShape> {
        let b = path.control_bbox()?;
        let c = b.center();
        let (w, h) = (b.width() / 2.0, b.height() / 2.0);
        if round {
            let r = w.max(h);
            return (r > 0.0).then_some(GradientShape::Radial {
                center: c,
                u: Point::new(r, 0.0),
                v: Point::new(0.0, r),
            });
        }
        let (s, k) = emb_geom::math::sin_cos_deg(angle_deg);
        let d = Point::new(k, s);
        let half = w * k.abs() + h * s.abs();
        (half > 0.0).then_some(GradientShape::Linear {
            from: c - d * half,
            to: c + d * half,
        })
    }

    /// The angle of a straight gradient (0: to the right, 90: down).
    pub fn angle_deg(&self) -> f64 {
        match self.shape {
            GradientShape::Linear { from, to } => {
                let d = to - from;
                emb_geom::math::to_degrees(emb_geom::math::atan2(d.y, d.x)).rem_euclid(360.0)
            }
            GradientShape::Radial { .. } => 0.0,
        }
    }

    pub fn is_round(&self) -> bool {
        matches!(self.shape, GradientShape::Radial { .. })
    }

    /// `true` if a drawing can use it: it has a length, the numbers are
    /// numbers, and the stops are in order.
    pub fn is_sound(&self) -> bool {
        let near = |p: Point| p.x.is_finite() && p.y.is_finite();
        let shape = match self.shape {
            GradientShape::Linear { from, to } => near(from) && near(to) && from.distance(to) > 1e-9,
            GradientShape::Radial { center, u, v } => near(center) && near(u) && near(v) && u.cross(v).abs() > 1e-12,
        };
        shape
            && (1..=MAX_STOPS).contains(&self.stops.len())
            && self.stops.iter().all(|s| (0.0..=1.0).contains(&s.at))
            && self.stops.windows(2).all(|w| w[0].at <= w[1].at)
    }

    /// The points of the gradient, for the limits of a project file.
    pub fn points(&self) -> [Point; 3] {
        match self.shape {
            GradientShape::Linear { from, to } => [from, to, to],
            GradientShape::Radial { center, u, v } => [center, center + u, center + v],
        }
    }

    /// The place on the gradient (0 to 1, also outside of that) at `p`.
    pub fn place(&self, p: Point) -> f64 {
        match self.shape {
            GradientShape::Linear { from, to } => {
                let d = to - from;
                (p - from).dot(d) / d.length_sq().max(1e-18)
            }
            GradientShape::Radial { center, u, v } => {
                let q = p - center;
                let k = u.cross(v);
                let (a, b) = (q.cross(v) / k, u.cross(q) / k);
                (a * a + b * b).sqrt()
            }
        }
    }

    /// The color at the place `t`.
    pub fn color(&self, t: f64) -> Rgb {
        color_of(&self.stops, t)
    }

    /// The color at the point `p`.
    pub fn color_at(&self, p: Point) -> Rgb {
        self.color(self.place(p))
    }

    /// The color for all things that have only one: the mean along the
    /// gradient.
    pub fn mean_color(&self) -> Rgb {
        const N: u32 = 32;
        let mut sum = [0u32; 3];
        for k in 0..N {
            let c = self.color((f64::from(k) + 0.5) / f64::from(N));
            for (s, v) in sum.iter_mut().zip([c.0, c.1, c.2]) {
                *s += u32::from(v);
            }
        }
        let m = |s: u32| ((s + N / 2) / N) as u8;
        Rgb(m(sum[0]), m(sum[1]), m(sum[2]))
    }

    /// The element of an SVG file that has the gradient, with the name `id`,
    /// in the units of the design (mm).
    pub fn svg_element(&self, id: &str) -> String {
        let n = |v: f64| {
            let s = format!("{v:.4}");
            let s = s.trim_end_matches('0').trim_end_matches('.');
            if s == "-0" { "0".to_string() } else { s.to_string() }
        };
        let stops: String = (self.stops.iter())
            .map(|s| format!(r#"<stop offset="{}" stop-color="{}"/>"#, n(s.at), s.color.to_hex()))
            .collect();
        match self.shape {
            GradientShape::Linear { from, to } => format!(
                r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{stops}</linearGradient>"#,
                n(from.x),
                n(from.y),
                n(to.x),
                n(to.y)
            ),
            GradientShape::Radial { center, u, v } => format!(
                r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="matrix({} {} {} {} {} {})">{stops}</radialGradient>"#,
                n(u.x),
                n(u.y),
                n(v.x),
                n(v.y),
                n(center.x),
                n(center.y)
            ),
        }
    }

    /// Moves the gradient with its shape. The lines of one color stay lines
    /// of one color, also when `t` is not the same in x and y.
    pub fn transform(&mut self, t: &Transform) {
        match &mut self.shape {
            GradientShape::Linear { from, to } => {
                let d = *to - *from;
                let level = t.apply_vector(Point::new(-d.y, d.x));
                let (a, b) = (t.apply(*from), t.apply(*to));
                // The end is where the line of the last color is nearest to
                // the start.
                let n = Point::new(level.y, -level.x);
                let end = if n.length_sq() > 1e-18 {
                    a + n * ((b - a).dot(n) / n.length_sq())
                } else {
                    b
                };
                (*from, *to) = (a, end);
            }
            GradientShape::Radial { center, u, v } => {
                (*center, *u, *v) = (t.apply(*center), t.apply_vector(*u), t.apply_vector(*v));
            }
        }
    }
}

/// The fills that sew a straight gradient: one for each color, with its
/// settings from `base` (ADR 0047). The rows go square to the gradient.
/// `None` for a round gradient (no fill type sews it) and for one color.
pub fn fills(g: &Gradient, base: &FillParams) -> Option<Vec<(Rgb, FillParams)>> {
    let GradientShape::Linear { from, to } = g.shape else {
        return None;
    };
    let mut stops = clean_stops(&g.stops, MAX_THREADS);
    // Two places with one color after the other are one thread only if they
    // are next to each other with the same color at one place.
    stops.dedup_by(|b, a| a.color == b.color && (b.at - a.at) < 1e-9);
    if stops.iter().all(|s| s.color == stops[0].color) {
        return None;
    }
    let d = to - from;
    let params = FillParams {
        angle_deg: emb_geom::math::to_degrees(emb_geom::math::atan2(d.x, -d.y)).rem_euclid(180.0),
        ..base.clone()
    };
    let places: Vec<f64> = stops.iter().map(|s| s.at).collect();
    let layers = crate::tartan::gradient_layers(&params, Some((from, to)), &places);
    Some(stops.iter().map(|s| s.color).zip(layers).collect())
}

/// What Convert to Fill makes from the closed shapes of a vector with a
/// straight gradient: a fill for each color, with the color of its thread.
/// `None` if the vector has no gradient that a fill can sew.
pub fn convert(
    path: &Path,
    style: &crate::VectorStyle,
    base: &crate::CurrentProperties,
) -> Option<Vec<(Rgb, crate::ObjectKind)>> {
    let layers = fills(style.shown_gradient()?, &base.fill)?;
    let made = crate::vector::from_vector(path, crate::ConvertTo::Fill, base, 0.0);
    let [crate::ObjectKind::Fill { outer, holes, .. }] = made.as_slice() else {
        return None;
    };
    let one = |(c, params)| {
        let kind = crate::ObjectKind::Fill {
            outer: outer.clone(),
            holes: holes.clone(),
            params,
        };
        (c, kind)
    };
    Some(layers.into_iter().map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb(200, 0, 0);
    const BLUE: Rgb = Rgb(0, 0, 200);

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn red_blue(shape: GradientShape) -> Gradient {
        let s = |at, color| GradientStop { at, color };
        Gradient::new(shape, &[s(0.0, RED), s(1.0, BLUE)]).unwrap()
    }

    #[test]
    fn colors_go_from_stop_to_stop_and_stay_outside() {
        let g = red_blue(GradientShape::Linear {
            from: p(0.0, 0.0),
            to: p(10.0, 0.0),
        });
        assert_eq!(g.color_at(p(-5.0, 3.0)), RED);
        assert_eq!(g.color_at(p(5.0, -9.0)), Rgb(100, 0, 100));
        assert_eq!(g.color_at(p(50.0, 0.0)), BLUE);
        let m = g.mean_color();
        assert!(
            (i32::from(m.0) - 100).abs() <= 1 && (i32::from(m.2) - 100).abs() <= 1,
            "{m:?}"
        );
        let r = red_blue(GradientShape::Radial {
            center: p(1.0, 1.0),
            u: p(4.0, 0.0),
            v: p(0.0, 2.0),
        });
        assert_eq!(r.color_at(p(1.0, 1.0)), RED);
        assert_eq!(r.color_at(p(3.0, 1.0)), Rgb(100, 0, 100));
        assert_eq!(r.color_at(p(1.0, 2.0)), Rgb(100, 0, 100));
        assert_eq!(r.color_at(p(1.0, 9.0)), BLUE);
    }

    #[test]
    fn a_transform_keeps_the_color_of_each_point() {
        let shear = Transform {
            a: 1.5,
            b: 0.3,
            c: -0.7,
            d: 0.8,
            e: 12.0,
            f: -4.0,
        };
        for shape in [
            GradientShape::Linear {
                from: p(1.0, 2.0),
                to: p(8.0, 5.0),
            },
            GradientShape::Radial {
                center: p(3.0, 3.0),
                u: p(5.0, 1.0),
                v: p(-1.0, 4.0),
            },
        ] {
            let g = red_blue(shape);
            let mut moved = g.clone();
            moved.transform(&shear);
            for q in [p(0.0, 0.0), p(4.0, 1.0), p(6.0, 7.0), p(-3.0, 9.0)] {
                assert!(
                    (g.place(q) - moved.place(shear.apply(q))).abs() < 1e-9,
                    "{shape:?} {q:?}"
                );
            }
        }
    }

    #[test]
    fn wrong_gradients_are_none_and_many_stops_are_few() {
        let at = |x: f64| GradientShape::Linear {
            from: p(0.0, 0.0),
            to: p(x, 0.0),
        };
        let s = |at, color| GradientStop { at, color };
        assert!(Gradient::new(at(0.0), &[s(0.0, RED)]).is_none());
        assert!(Gradient::new(at(f64::NAN), &[s(0.0, RED)]).is_none());
        assert!(Gradient::new(at(1.0), &[]).is_none());
        assert!(Gradient::new(at(1.0), &[s(f64::NAN, RED)]).is_none());
        let many: Vec<GradientStop> = (0..5000)
            .map(|k| s(f64::from(k) / 4999.0, if k == 2500 { BLUE } else { RED }))
            .collect();
        let g = Gradient::new(at(1.0), &many).unwrap();
        assert_eq!(g.stops.len(), MAX_STOPS);
        assert!(g.stops.iter().any(|s| s.color == BLUE), "the stop that shows stays");
        // A place that goes back moves to the one before, as in SVG.
        let g = Gradient::new(at(1.0), &[s(0.6, RED), s(0.2, BLUE), s(7.0, RED)]).unwrap();
        assert_eq!(g.stops.iter().map(|s| s.at).collect::<Vec<_>>(), [0.6, 0.6, 1.0]);
    }

    #[test]
    fn a_straight_gradient_becomes_a_fill_for_each_color() {
        let g = red_blue(GradientShape::Linear {
            from: p(0.0, 0.0),
            to: p(0.0, 20.0),
        });
        let f = fills(&g, &FillParams::default()).unwrap();
        assert_eq!(f.iter().map(|x| x.0).collect::<Vec<_>>(), [RED, BLUE]);
        // The colors change down the shape, so the rows are level.
        assert!(f.iter().all(|x| x.1.angle_deg.abs() < 1e-9), "{}", f[0].1.angle_deg);
        let r = red_blue(GradientShape::Radial {
            center: p(0.0, 0.0),
            u: p(4.0, 0.0),
            v: p(0.0, 4.0),
        });
        assert!(fills(&r, &FillParams::default()).is_none());
        // Over a box of 20 × 10 mm.
        let path = Path::rect(emb_geom::BBox::new(p(0.0, 0.0), p(20.0, 10.0)));
        let over = |deg| Gradient::place_over(&path, false, deg).unwrap();
        assert_eq!(
            over(0.0),
            GradientShape::Linear {
                from: p(0.0, 5.0),
                to: p(20.0, 5.0)
            }
        );
        let g = red_blue(over(30.0));
        assert!((g.angle_deg() - 30.0).abs() < 1e-9);
        assert!((g.place(p(0.0, 0.0))).abs() < 1e-9 && (g.place(p(20.0, 10.0)) - 1.0).abs() < 1e-9);
    }
}
