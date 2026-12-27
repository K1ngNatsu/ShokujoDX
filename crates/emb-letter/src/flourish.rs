//! Flourishes: ornaments at the ends of the lines of a lettering or under
//! them (P27 Milestone 7, ADR 0296). The shapes are formulas of this file,
//! not letters of a font, so each font has them in its own width of stroke.
//!
//! A shape is made for one side: from the text out (`x`, in mm) and up from
//! its middle line (`y`, in mm). The other side is its mirror image.

use std::f64::consts::{PI, TAU};

use emb_geom::math::{cos, sin};
use emb_geom::{Path, Point};
use emb_model::{Baseline, Flourish, FlourishPlace, FlourishShape, SatinGeometry};

/// The distance between the points of the rails, in mm.
const STEP_MM: f64 = 0.4;
/// The narrowest column of a flourish, in mm.
const MIN_WIDTH_MM: f64 = 0.7;
/// The limits of the size, in percent.
pub const SIZE_PERCENT: (f64, f64) = (25.0, 400.0);

/// The highest letters and the longest line with a flourish, in mm.
const MOST_MM: f64 = 10_000.0;

/// A column of a flourish: its middle line, and its width at each point.
type Stroke = Vec<(Point, f64)>;

/// The points of the cubic curve `c` with the width of a stroke that gets
/// thicker or thinner from `w.0` to `w.1`.
fn curve(c: [Point; 4], w: (f64, f64)) -> Stroke {
    let n = steps(c[0].distance(c[1]) + c[1].distance(c[2]) + c[2].distance(c[3]));
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let p = c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t);
            (p, w.0 + (w.1 - w.0) * t)
        })
        .collect()
}

fn steps(len: f64) -> usize {
    ((len / STEP_MM).ceil() as usize).clamp(4, 2000)
}

/// A line that goes out to `len` and rolls up: its roll has the radius `r`
/// and is above the middle line (`up`: 1) or under it (-1). `w` is the width
/// of its thick part.
fn curl(from: Point, len: f64, r: f64, up: f64, w: f64) -> Stroke {
    let c = Point::new((from.x + len - r).max(from.x + r), from.y);
    let foot = Point::new(c.x, c.y - up * r);
    let x = |k: f64| from.x + (foot.x - from.x) * k;
    let mut out = curve(
        [from, Point::new(x(0.35), from.y), Point::new(x(0.6), foot.y), foot],
        (0.5 * w, w),
    );
    // One turn, with a radius that gets smaller.
    let n = steps(0.7 * TAU * r);
    out.extend((1..=n).map(|i| {
        let t = i as f64 / n as f64;
        let (a, r) = (TAU * t, r * (1.0 - 0.62 * t));
        (Point::new(c.x + r * sin(a), c.y - up * r * cos(a)), w * (1.0 - 0.5 * t))
    }));
    out
}

/// A leaf from `from` in the direction `deg` (up: positive).
fn leaf(from: Point, deg: f64, len: f64, w: f64) -> Stroke {
    let a = deg * PI / 180.0;
    let (d, side) = (Point::new(cos(a), sin(a)), Point::new(-sin(a), cos(a)));
    let n = steps(len);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            // A little curve, and thick in the middle.
            let p = from + d * (len * t) + side * (0.12 * len * sin(PI * t));
            (p, w * sin(PI * (0.08 + 0.84 * t)))
        })
        .collect()
}

/// The strokes of a shape that is `len` long and `high` high, with strokes
/// up to `w` wide. `under`: it is one half of a shape under a line, which
/// starts flat in the middle.
fn strokes(shape: FlourishShape, len: f64, high: f64, w: f64, under: bool) -> Vec<Stroke> {
    let zero = Point::ZERO;
    match shape {
        FlourishShape::Swash => {
            let n = steps(len);
            let at = |t: f64| {
                if under {
                    let y = 0.4 * high * cos(0.75 * TAU * t) * (1.0 - 0.3 * t);
                    (Point::new(len * t, y), w * sin(PI * (0.5 + 0.42 * t)))
                } else {
                    let y = 0.4 * high * sin(TAU * t) * (1.0 - 0.35 * t);
                    (Point::new(len * t, y), w * sin(PI * (0.1 + 0.82 * t)))
                }
            };
            vec![(0..=n).map(|i| at(i as f64 / n as f64)).collect()]
        }
        FlourishShape::Curl => vec![curl(zero, len, 0.5 * high, 1.0, w)],
        FlourishShape::Scroll => {
            let main = curl(zero, len, 0.42 * high, 1.0, w);
            // The small roll starts on the line of the large one.
            let from = main[main.len() / 5].0;
            let r = 0.26 * high;
            // At a small size there is no room for the small roll.
            if r < (1.1 * w).max(1.9) {
                return vec![main];
            }
            vec![curl(from, 0.55 * (len - from.x), r, -1.0, 0.8 * w), main]
        }
        FlourishShape::Leaves => {
            let stem = |t: f64| Point::new(len * t, 0.12 * high * sin(PI * t));
            let n = steps(len);
            let mut v: Vec<Stroke> = [(0.25, 1.0), (0.45, -1.0), (0.65, 1.0), (0.82, -1.0)]
                .iter()
                .map(|&(t, up)| leaf(stem(t), up * 48.0, 0.52 * high * (1.15 - 0.5 * t), 1.5 * w))
                .collect();
            // The stem sews last: it covers the starts of the leaves.
            v.push(
                (0..=n)
                    .map(|i| {
                        let t = i as f64 / n as f64;
                        (stem(t), 0.55 * w)
                    })
                    .collect(),
            );
            v.push(leaf(stem(1.0), 0.0, 0.42 * high, 1.5 * w));
            v
        }
    }
}

/// The columns of the flourish `f` of a line of text at `y` from `x0` to
/// `x1`, with capitals `cap` high: those at the start of the line, and
/// those at its end or under it. `depth` is how far the letters go below the
/// baseline: a flourish under the line is under them. The columns follow `baseline` as an underline does.
pub fn columns(
    baseline: &Baseline,
    y: f64,
    (x0, x1): (f64, f64),
    cap: f64,
    depth: f64,
    f: &Flourish,
) -> (Vec<SatinGeometry>, Vec<SatinGeometry>) {
    // The size comes from a file: nothing larger than the largest hoop needs.
    let ok = x1 > x0 && cap > 0.0 && cap <= MOST_MM && x1 - x0 <= MOST_MM;
    if !ok || !f.size_percent.is_finite() {
        return Default::default();
    }
    let k = f.size_percent.clamp(SIZE_PERCENT.0, SIZE_PERCENT.1) / 100.0;
    let w = (0.11 * cap * k).clamp(MIN_WIDTH_MM, 5.0);
    // `x` where the shape starts, its direction, its length and its height,
    // and the line that it lies on.
    let made = |x: f64, dir: f64, len: f64, high: f64, mid: f64| -> Vec<SatinGeometry> {
        let at = |p: Point| {
            let q = Point::new(x + dir * p.x, y + mid - p.y);
            baseline.letter_transform(q.x, y, 0.0).apply(q)
        };
        strokes(f.shape, len, high, w, f.place == FlourishPlace::Under)
            .iter()
            .filter_map(|s| column(s, &at))
            .collect()
    };
    let side = |x: f64, dir: f64| made(x + dir * 0.3 * cap * k, dir, 1.5 * cap * k, 0.62 * cap * k, -0.36 * cap);
    match f.place {
        FlourishPlace::Start => (side(x0, -1.0), Vec::new()),
        FlourishPlace::End => (Vec::new(), side(x1, 1.0)),
        FlourishPlace::Sides => (side(x0, -1.0), side(x1, 1.0)),
        FlourishPlace::Under => {
            let (mid, half) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
            let high = 0.5 * cap * k;
            let low = (0.32 * cap).max(depth + 0.08 * cap) + 0.5 * high + 0.5 * w;
            let half = half.max(1.2 * high);
            let mut v = made(mid, -1.0, half, high, low);
            v.extend(made(mid, 1.0, half, high, low));
            (Vec::new(), v)
        }
    }
}

/// The column along `s`, with its points put in the design by `at`.
fn column(s: &Stroke, at: &impl Fn(Point) -> Point) -> Option<SatinGeometry> {
    let (mut a, mut b) = (Vec::with_capacity(s.len()), Vec::with_capacity(s.len()));
    for (i, &(p, w)) in s.iter().enumerate() {
        let d = s[(i + 1).min(s.len() - 1)].0 - s[i.saturating_sub(1)].0;
        let len = d.length();
        if len < 1e-9 {
            continue;
        }
        let side = Point::new(-d.y, d.x) * (w.max(MIN_WIDTH_MM) / 2.0 / len);
        a.push(at(p + side));
        b.push(at(p - side));
    }
    // The stitches go square across the middle line, also in a roll, where
    // one rail is much longer than the other one.
    let rungs = a.iter().zip(&b).skip(1).step_by(2).map(|(a, b)| (*a, *b)).collect();
    let path = |pts: Vec<Point>| -> Option<Path> {
        let mut it = pts.into_iter();
        let first = it.next()?;
        Some(it.fold(Path::new().move_to(first), |path, p| path.line_to(p)))
    };
    if a.len() < 2 {
        return None;
    }
    Some(SatinGeometry {
        rail_a: path(a)?,
        rail_b: path(b)?,
        rungs,
    })
}

#[cfg(test)]
mod tests {
    use emb_geom::BBox;
    use emb_model::{Lettering, ObjectKind};

    use super::*;

    fn text(flourish: Option<Flourish>, change: impl Fn(&mut Lettering)) -> Lettering {
        let f = crate::bundled::embroidery(crate::bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = Lettering::new("Emily\nAnn", crate::LetterSource::font_ref(&f), 15.0, Point::ZERO);
        l.flourish = flourish;
        change(&mut l);
        crate::relayout(&mut l, &f);
        l
    }

    fn boxed(l: &Lettering, ornament: bool) -> Vec<BBox> {
        l.letters
            .iter()
            .filter(|x| x.text.is_empty() == ornament)
            .filter_map(|x| {
                x.parts
                    .iter()
                    .filter_map(ObjectKind::control_bbox)
                    .reduce(|a, b| a.union(b))
            })
            .collect()
    }

    #[test]
    fn a_flourish_is_at_the_ends_or_under_the_line() {
        let plain = text(None, |_| {});
        for shape in FlourishShape::ALL {
            let with = |place| {
                text(
                    Some(Flourish {
                        shape,
                        place,
                        size_percent: 100.0,
                    }),
                    |_| {},
                )
            };
            for (place, count) in [
                (FlourishPlace::Start, 2),
                (FlourishPlace::End, 2),
                (FlourishPlace::Sides, 4),
                (FlourishPlace::Under, 2),
            ] {
                let l = with(place);
                let letters: Vec<_> = l.letters.iter().filter(|x| !x.text.is_empty()).cloned().collect();
                assert!(letters == plain.letters, "the letters stay");
                let ornaments = boxed(&l, true);
                assert_eq!(ornaments.len(), count, "{shape:?} {place:?}");
                // No flourish touches a letter of its line.
                for o in &ornaments {
                    let of_line = if o.center().y < 12.0 { 0..5 } else { 5..8 };
                    for b in &boxed(&l, false)[of_line] {
                        let apart = o.max.x < b.min.x || o.min.x > b.max.x || o.min.y > b.max.y;
                        assert!(
                            apart || place == FlourishPlace::Under && o.min.y > b.max.y - 0.5,
                            "{shape:?} {place:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wrong_sizes_and_other_baselines_are_no_problem() {
        for size in [f64::NAN, f64::INFINITY, -5.0, 0.0, 1e9] {
            for shape in FlourishShape::ALL {
                let f = Flourish {
                    shape,
                    place: FlourishPlace::Sides,
                    size_percent: size,
                };
                let l = text(Some(f), |l| {
                    l.baseline = Baseline::Arc {
                        radius_mm: 40.0,
                        clockwise: true,
                    }
                });
                for b in boxed(&l, true) {
                    assert!(
                        b.width().is_finite() && b.width() < 400.0 && b.height() < 400.0,
                        "{size}"
                    );
                }
            }
        }
        // Stacked text has none.
        let l = text(Some(Flourish::default()), |l| {
            l.direction = emb_model::TextDirection::Down
        });
        assert!(boxed(&l, true).is_empty());
    }
}
