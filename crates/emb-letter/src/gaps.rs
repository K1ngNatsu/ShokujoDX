//! The real space between two letters of a line (ADR 0298): from the shapes
//! of the letters, not from their widths. The fit takes its limit from it,
//! and so do the lines of a badge and upright letters.

use emb_geom::{BBox, Point, Transform};
use emb_model::ObjectKind;

/// The number of bands in the height of a capital letter.
const BANDS: f64 = 32.0;
/// The most bands of a letter.
const MOST_BANDS: i64 = 400;

/// The space that two letters must keep if they have it in the font: a part
/// of the capital height, and in mm.
const CLEAR: (f64, f64) = (0.02, 0.3);

/// The left and the right side of a letter in bands from its top to its
/// bottom, from the start of the letter on its baseline.
#[derive(Debug, Clone)]
pub struct Edges {
    /// The height of a band, in mm.
    band: f64,
    /// The number of the first band.
    first: i64,
    /// The least and the largest `x` in each band; `None`: nothing there.
    bands: Vec<Option<(f64, f64)>>,
    pub bbox: BBox,
}

/// The two sides of a letter as lines, after a transform.
fn put(line: [Point; 2], band: f64, mut f: impl FnMut(i64, f64)) {
    let [a, b] = if line[0].y <= line[1].y {
        line
    } else {
        [line[1], line[0]]
    };
    let of = |y: f64| (y / band).floor() as i64;
    let (from, to) = (of(a.y), of(b.y).min(of(a.y) + MOST_BANDS));
    for k in from..=to {
        // The part of the line in this band.
        let at = |y: f64| {
            if b.y - a.y < 1e-9 {
                return None;
            }
            Some(a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0))
        };
        f(k, at(k as f64 * band).unwrap_or(a.x));
        f(k, at((k + 1) as f64 * band).unwrap_or(b.x));
    }
}

/// How far two letters must be apart at `height` if they are so far in the
/// font.
pub fn clear(height: f64) -> f64 {
    (CLEAR.0 * height).max(CLEAR.1)
}

impl Edges {
    /// The sides of the letter with `parts`, in a line with capitals
    /// `height` high. `None` with nothing to sew.
    pub fn of(parts: &[ObjectKind], height: f64) -> Option<Edges> {
        let band = height / BANDS;
        if !(band.is_finite() && band > 0.0) {
            return None;
        }
        let mut lines = Vec::new();
        for part in parts {
            let area = emb_model::vector::area_outline(part);
            let mut flat = area.flatten(band / 4.0);
            if flat.is_empty() {
                flat = part.paths().flat_map(|p| p.flatten(band / 4.0)).collect();
            }
            for line in flat {
                lines.extend(line.points.windows(2).map(|w| [w[0], w[1]]));
                if line.closed
                    && let Some((a, b)) = line.points.last().zip(line.points.first())
                {
                    lines.push([*a, *b]);
                }
            }
        }
        let bbox = BBox::from_points(lines.iter().flatten().copied())?;
        let size = [bbox.min.x, bbox.min.y, bbox.max.x, bbox.max.y];
        if !size.iter().all(|v| v.is_finite()) {
            return None;
        }
        let first = (bbox.min.y / band).floor() as i64;
        let n = ((bbox.max.y / band).floor() as i64 - first + 1).clamp(1, MOST_BANDS);
        let mut bands: Vec<Option<(f64, f64)>> = vec![None; n as usize];
        for line in lines {
            put(line, band, |k, x| {
                if let Some(b) = usize::try_from(k - first).ok().and_then(|k| bands.get_mut(k)) {
                    *b = Some(b.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
                }
            });
        }
        Some(Edges {
            band,
            first,
            bands,
            bbox,
        })
    }

    /// One side as lines: the right one or the left one.
    fn side(&self, right: bool) -> Vec<[Point; 2]> {
        let mut out: Vec<[Point; 2]> = Vec::with_capacity(self.bands.len() * 2);
        let mut last: Option<Point> = None;
        for (k, b) in self.bands.iter().enumerate() {
            let Some((lo, hi)) = *b else {
                last = None;
                continue;
            };
            let x = if right { hi } else { lo };
            let y = (self.first + k as i64) as f64 * self.band;
            let (top, low) = (Point::new(x, y), Point::new(x, y + self.band));
            if let Some(p) = last {
                out.push([p, top]);
            }
            out.push([top, low]);
            last = Some(low);
        }
        out
    }

    /// The least space from the right side of `self` to the left side of
    /// `next`, each with its transform, along the direction in the middle of
    /// the two. Negative: they cross. Infinite: one is over the other.
    pub fn gap(&self, t: &Transform, next: &Edges, u: &Transform) -> f64 {
        let along = Point::new(t.a + u.a, t.b + u.b);
        let len = along.length();
        if len.is_nan() || len < 1e-9 {
            return f64::INFINITY;
        }
        let (dx, dy) = (along.x / len, along.y / len);
        // From a near point: small numbers.
        let zero = t.apply(Point::ZERO);
        let turned = |m: &Transform, p: Point| {
            let q = m.apply(p) - zero;
            Point::new(q.x * dx + q.y * dy, q.y * dx - q.x * dy)
        };
        let mut ends: Vec<(i64, f64)> = Vec::new();
        for [a, b] in self.side(true) {
            put([turned(t, a), turned(t, b)], self.band, |k, x| ends.push((k, x)));
        }
        let Some((lo, hi)) = ends
            .iter()
            .map(|e| (e.0, e.0))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        else {
            return f64::INFINITY;
        };
        let mut most = vec![f64::NEG_INFINITY; (hi - lo).clamp(0, 4 * MOST_BANDS) as usize + 3];
        for (k, x) in ends {
            // Also in the bands next to it: the letters are apart to all
            // sides.
            for i in 0..3 {
                if let Some(m) = most.get_mut((k - lo) as usize + i) {
                    *m = m.max(x);
                }
            }
        }
        let mut gap = f64::INFINITY;
        for [a, b] in next.side(false) {
            put([turned(u, a), turned(u, b)], self.band, |k, x| {
                if let Some(m) = usize::try_from(k - lo + 1).ok().and_then(|k| most.get(k)) {
                    gap = gap.min(x - m);
                }
            });
        }
        gap
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::FillParams;

    use super::*;

    fn letter(points: &[(f64, f64)]) -> Edges {
        let points: Vec<Point> = points.iter().map(|p| Point::new(p.0, p.1)).collect();
        let part = ObjectKind::Fill {
            outer: Path::polygon(&points),
            holes: Vec::new(),
            params: FillParams::default(),
        };
        Edges::of(&[part], 10.0).unwrap()
    }

    #[test]
    fn the_gap_is_that_of_the_shapes_and_not_of_the_boxes() {
        // A and V: their boxes are over each other, the letters are not.
        let a = letter(&[(0.0, 0.0), (5.0, -10.0), (10.0, 0.0)]);
        let v = letter(&[(0.0, -10.0), (10.0, -10.0), (5.0, 0.0)]);
        let at = |x: f64| Transform::translate(x, 0.0);
        let gap = a.gap(&at(0.0), &v, &at(8.0));
        assert!((2.4..3.1).contains(&gap), "{gap}");
        assert!(a.gap(&at(0.0), &v, &at(4.0)) < -0.9);
        // Two blocks: 1 mm. Turned to each other at their feet, they cross.
        let i = letter(&[(0.0, 0.0), (0.0, -10.0), (3.0, -10.0), (3.0, 0.0)]);
        assert!((i.gap(&at(0.0), &i, &at(4.0)) - 1.0).abs() < 1e-9);
        let turned = |deg: f64, x: f64| Transform::rotate_deg(deg).then(at(x));
        assert!(i.gap(&turned(10.0, 0.0), &i, &turned(-10.0, 4.0)) < -1.0);
        // The same in each direction of the line.
        let far = Transform::rotate_deg(130.0).then(Transform::translate(500.0, -80.0));
        let gap = i.gap(&far, &i, &at(4.0).then(far));
        assert!((gap - 1.0).abs() < 1e-6, "{gap}");
        // One over the other.
        assert_eq!(i.gap(&at(0.0), &i, &Transform::translate(0.0, 12.0)), f64::INFINITY);
    }
}
