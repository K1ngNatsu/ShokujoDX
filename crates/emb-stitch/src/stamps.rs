//! Carving stamps on satin (P31 Milestone 3, ADR 0322): the stitches of a
//! column get needle points where they cross the lines of a stamp, so the
//! lines show in the satin. (In the rows of a tatami, `fill::row_points`
//! does it.)

use std::collections::HashMap;

use emb_geom::Point;
use emb_model::StampPlacement;

use crate::fill::CROSS_GAP_MM;

/// The lines of the stamps in cells, so that a stitch looks only at the
/// lines near it.
struct Lines {
    cell: f64,
    segments: Vec<(Point, Point)>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

/// The most cells that a line or a stitch goes into.
const MAX_CELLS: i32 = 4000;

/// The cells of the box of `a`-`b`, one cell wide at each place of the longer
/// side.
fn cells_of(a: Point, b: Point, cell: f64) -> impl Iterator<Item = (i32, i32)> {
    let steps = ((a.distance(b) / cell * 2.0).ceil().clamp(1.0, f64::from(MAX_CELLS))) as i32;
    let mut last = Vec::new();
    for i in 0..=steps {
        let p = a.lerp(b, f64::from(i) / f64::from(steps));
        let (x, y) = ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32);
        // The cells round it too: a line can cut the corner of a cell.
        for dx in -1..=1 {
            for dy in -1..=1 {
                let c = (x + dx, y + dy);
                if !last.contains(&c) {
                    last.push(c);
                }
            }
        }
    }
    last.into_iter()
}

impl Lines {
    fn new(stamps: &[StampPlacement]) -> Lines {
        let segments: Vec<(Point, Point)> = stamps
            .iter()
            .flat_map(|s| s.lines())
            .flat_map(|l| l.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>())
            .filter(|(a, b)| a.is_finite() && b.is_finite() && a != b)
            .take(200_000)
            .collect();
        let longest = segments.iter().map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
        let cell = (longest / 20.0).max(2.0);
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, (a, b)) in segments.iter().enumerate() {
            let steps = (a.distance(*b) / cell * 2.0).ceil().max(1.0) as i32;
            for k in 0..=steps {
                let p = a.lerp(*b, f64::from(k) / f64::from(steps));
                let c = ((p.x / cell).floor() as i32, (p.y / cell).floor() as i32);
                let list = cells.entry(c).or_default();
                if list.last() != Some(&(i as u32)) {
                    list.push(i as u32);
                }
            }
        }
        Lines { cell, segments, cells }
    }

    /// Where the stitch `a`-`b` crosses the lines, 0 to 1, in order.
    fn crossings(&self, a: Point, b: Point) -> Vec<f64> {
        let mut seen: Vec<u32> = cells_of(a, b, self.cell)
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .copied()
            .collect();
        seen.sort_unstable();
        seen.dedup();
        let mut at: Vec<f64> = (seen.into_iter())
            .filter_map(|i| {
                let (c, d) = self.segments[i as usize];
                Point::crossing(a, b, c, d)
            })
            .filter(|(t, u)| (0.0..=1.0).contains(t) && (0.0..=1.0).contains(u))
            .map(|(t, _)| t)
            .collect();
        at.sort_by(f64::total_cmp);
        at
    }
}

/// The stitches `top` with needle points where they cross the lines of the
/// stamps. A needle point is not nearer than [`CROSS_GAP_MM`] to the ends of
/// its stitch and to the next one.
pub(crate) fn pressed(top: &[Point], stamps: &[StampPlacement]) -> Vec<Point> {
    let lines = Lines::new(stamps);
    let Some(&first) = top.first() else { return Vec::new() };
    if lines.segments.is_empty() {
        return top.to_vec();
    }
    let mut out = vec![first];
    for w in top.windows(2) {
        let len = w[0].distance(w[1]);
        if len > 2.0 * CROSS_GAP_MM {
            let mut last = 0.0;
            for t in lines.crossings(w[0], w[1]) {
                if (t - last) * len >= CROSS_GAP_MM && (1.0 - t) * len >= CROSS_GAP_MM {
                    out.push(w[0].lerp(w[1], t));
                    last = t;
                }
            }
        }
        out.push(w[1]);
    }
    out
}

#[cfg(test)]
mod tests {
    use emb_geom::Path;
    use emb_model::{SatinGeometry, SatinParams, Stamp};

    use super::*;

    /// A stitch crosses a line only where both of them are.
    #[test]
    fn a_stitch_that_ends_near_a_line_does_not_cross_it() {
        let line = vec![Point::ZERO, Point::new(0.0, 10.0)];
        let stamp = Stamp::from_drawing("line", &[line]).unwrap();
        let lines = Lines::new(&[stamp]);
        let at = |a: (f64, f64), b: (f64, f64)| lines.crossings(Point::new(a.0, a.1), Point::new(b.0, b.1));
        let on = at((-1.0, 5.0), (3.0, 5.0));
        assert!(on.len() == 1 && (on[0] - 0.25).abs() < 1e-9, "{on:?}");
        assert!(at((1.0, 5.0), (4.0, 5.0)).is_empty(), "beside it");
        assert!(at((-2.0, 11.0), (2.0, 11.0)).is_empty(), "past its end");
    }

    /// A circle on a wide column: needle points on the circle, and the other
    /// needle points stay where they were.
    #[test]
    fn a_stamp_puts_needle_points_on_its_lines() {
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0));
        let g = SatinGeometry::from_centerline(&line, 6.0);
        let mut p = SatinParams::default();
        let sew = |p: &SatinParams| crate::satin::satin(&g, p, Point::ZERO, None).unwrap();
        let plain = sew(&p);
        p.stamps.push(StampPlacement {
            stamp: Stamp::builtin("Circle").unwrap(),
            center: Point::new(15.0, 0.0),
            size_mm: 4.0,
            angle_deg: 0.0,
        });
        let carved = sew(&p);
        let new: Vec<&Point> = carved.iter().filter(|q| !plain.contains(q)).collect();
        assert!(new.len() > 20, "{}", new.len());
        assert_eq!(carved.len(), plain.len() + new.len());
        for q in new {
            let r = q.distance(Point::new(15.0, 0.0));
            assert!((r - 2.0).abs() < 0.02, "{q:?} {r}");
        }
    }

    #[test]
    fn wrong_stamps_do_no_harm() {
        let top = [Point::ZERO, Point::new(8.0, 0.0), Point::new(0.0, 0.4)];
        for bad in [f64::NAN, f64::INFINITY, 1e300, -1e300, 0.0, 1e7] {
            let s = StampPlacement {
                stamp: Stamp::builtin("Star").unwrap(),
                center: Point::new(bad, 1.0),
                size_mm: bad,
                angle_deg: bad,
            };
            assert!(pressed(&top, &[s]).len() < 20);
        }
        assert!(pressed(&[], &[]).is_empty());
    }
}
