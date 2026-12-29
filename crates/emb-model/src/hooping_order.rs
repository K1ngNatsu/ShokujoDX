//! The sew order over the hoopings (P33, ADR 0332). The objects of a design
//! sew one after the other, but the machine sews all of hooping 1 before
//! hooping 2. Where an object sews in another hooping than the one of its
//! zone, it can cover an object that must be on top of it. Here is the check:
//! the places where the thread on top is not the thread of the last object.

use emb_geom::{BBox, Path, Point};

use crate::ObjectKind;
use crate::hooping_cut::Fields;

/// The side of a cell of the check, mm.
const CELL_MM: f64 = 0.5;
/// The most cells of the check, and the most along one side: a larger
/// design has larger cells.
const MAX_CELLS: f64 = 2_000_000.0;
const MAX_SIDE: f64 = 4_000.0;
/// A smaller place in the wrong order does not count, mm².
const MIN_AREA_MM2: f64 = 2.0;
/// Nor a place of fewer cells than this.
const MIN_CELLS: usize = 8;

/// Two objects in the wrong order at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Wrong {
    /// The object that covers `top`, and the hooping where it does.
    pub over: usize,
    pub hooping: usize,
    /// The object that must be on top.
    pub top: usize,
    /// `over` is there outside the zone of its hooping; the same for `top`.
    pub over_away: bool,
    pub top_away: bool,
}

/// The cells of a design.
pub(crate) struct Grid {
    min: Point,
    cell: f64,
    cols: usize,
    rows: usize,
}

impl Grid {
    pub fn new(b: BBox) -> Grid {
        let (w, h) = (b.width().max(CELL_MM), b.height().max(CELL_MM));
        let cell = CELL_MM.max((w * h / MAX_CELLS).sqrt()).max(w.max(h) / MAX_SIDE);
        Grid {
            min: b.min,
            cell,
            cols: (w / cell).ceil() as usize + 1,
            rows: (h / cell).ceil() as usize + 1,
        }
    }

    fn center(&self, i: usize) -> Point {
        let (c, r) = (i % self.cols, i / self.cols);
        self.min + Point::new((c as f64 + 0.5) * self.cell, (r as f64 + 0.5) * self.cell)
    }

    /// The cells with thread of an object, each one time.
    pub fn cover(&self, kind: &ObjectKind) -> Vec<u32> {
        let mut out = Vec::new();
        self.add(kind, &mut out);
        out.sort_unstable();
        out.dedup();
        out
    }

    fn add(&self, kind: &ObjectKind, out: &mut Vec<u32>) {
        match kind {
            ObjectKind::Lettering(l) => l.parts().for_each(|p| self.add(p, out)),
            ObjectKind::CrossStitch(x) => {
                for c in &x.cells {
                    self.add_rings(&[crate::hooping_cut::cell_corners(x, c).to_vec()], out);
                }
                for l in &x.lines {
                    let [a, b] = l.map(|h| x.half_point(h));
                    self.add_line(a, b, out);
                }
            }
            ObjectKind::Running { path, .. } | ObjectKind::Stitches { path, .. } => self.add_path(path, out),
            ObjectKind::Satin { geometry, params } => {
                // A band sews only its part of the column.
                let band = params.active_band().and_then(|b| geometry.band(&b));
                match band {
                    Some(geometry) => self.add_area(
                        &ObjectKind::Satin {
                            geometry,
                            params: Default::default(),
                        },
                        out,
                    ),
                    None => self.add_area(kind, out),
                }
            }
            _ => self.add_area(kind, out),
        }
    }

    fn add_area(&self, kind: &ObjectKind, out: &mut Vec<u32>) {
        let area = crate::shaping::area_of(kind).unwrap_or_default();
        let rings: Vec<Vec<Point>> = area
            .into_iter()
            .flat_map(|r| std::iter::once(r.outer).chain(r.holes))
            .collect();
        self.add_rings(&rings, out);
    }

    /// The cells with their middle inside the rings (even-odd).
    fn add_rings(&self, rings: &[Vec<Point>], out: &mut Vec<u32>) {
        let row = |y: f64| (y - self.min.y) / self.cell - 0.5;
        let mut cuts: Vec<(usize, f64)> = Vec::new();
        for ring in rings {
            for (i, &p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                let (a, b) = if p.y <= q.y { (p, q) } else { (q, p) };
                // The rows with `a.y <= y < b.y`.
                let from = row(a.y).ceil().max(0.0) as usize;
                let to = (row(b.y).ceil().max(0.0) as usize).min(self.rows);
                for r in from..to {
                    let y = self.min.y + (r as f64 + 0.5) * self.cell;
                    cuts.push((r, a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)));
                }
            }
        }
        cuts.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for w in cuts.as_chunks::<2>().0 {
            let col = |x: f64| ((x - self.min.x) / self.cell - 0.5).ceil().max(0.0) as usize;
            for c in col(w[0].1)..col(w[1].1).min(self.cols) {
                out.push((w[0].0 * self.cols + c) as u32);
            }
        }
    }

    fn add_path(&self, path: &Path, out: &mut Vec<u32>) {
        for l in path.flatten(0.1) {
            for w in l.points.windows(2) {
                self.add_line(w[0], w[1], out);
            }
            if l.closed && l.points.len() > 2 {
                self.add_line(l.points[l.points.len() - 1], l.points[0], out);
            }
        }
    }

    fn add_line(&self, a: Point, b: Point, out: &mut Vec<u32>) {
        let n = (a.distance(b) / self.cell).ceil().clamp(1.0, 2.0 * MAX_SIDE) as usize;
        for i in 0..=n {
            let p = a.lerp(b, i as f64 / n as f64) - self.min;
            let (c, r) = (p.x / self.cell, p.y / self.cell);
            if c >= 0.0 && r >= 0.0 && (c as usize) < self.cols && (r as usize) < self.rows {
                let i = (r as usize * self.cols + c as usize) as u32;
                if out.last() != Some(&i) {
                    out.push(i);
                }
            }
        }
    }

    /// The pairs of objects in the wrong order. `parts` has the parts of
    /// each object, with their hooping and their cells. In the join overlap
    /// the order of two parts can be wrong: this does not count.
    pub fn wrong(&self, parts: &[Vec<(usize, Vec<u32>)>], fields: &Fields) -> Vec<Wrong> {
        const NONE: u32 = u32::MAX;
        #[derive(Clone, Copy)]
        struct Cell {
            // The last object of the design, and its last hooping here.
            last: u32,
            last_in: u32,
            // The object that sews last, and its hooping.
            top: u32,
            top_in: u32,
        }
        let empty = Cell {
            last: NONE,
            last_in: 0,
            top: NONE,
            top_in: 0,
        };
        let mut cells = vec![empty; self.cols * self.rows];
        for (index, parts) in parts.iter().enumerate() {
            let index = index as u32;
            for (k, cover) in parts {
                let k = *k as u32;
                for c in cover {
                    let c = &mut cells[*c as usize];
                    if c.last == index {
                        c.last_in = c.last_in.max(k);
                    } else {
                        (c.last, c.last_in) = (index, k);
                    }
                    if c.top == NONE || k >= c.top_in {
                        (c.top, c.top_in) = (index, k);
                    }
                }
            }
        }
        let mut found: std::collections::BTreeMap<(u32, u32), (usize, usize, usize, u32)> = Default::default();
        for (i, c) in cells.iter().enumerate().filter(|(_, c)| c.top != c.last) {
            let p = self.center(i);
            let away = |k: u32| !fields.grown[k as usize].iter().any(|r| r.contains(p));
            let (over, top) = (away(c.top_in), away(c.last_in));
            if over || top {
                let f = found.entry((c.top, c.last)).or_default();
                f.0 += 1;
                f.1 += usize::from(over);
                f.2 += usize::from(top);
                f.3 = c.top_in;
            }
        }
        let least = MIN_CELLS.max((MIN_AREA_MM2 / (self.cell * self.cell)).ceil() as usize);
        found
            .into_iter()
            .filter(|(_, f)| f.0 >= least)
            .map(|((over, top), f)| Wrong {
                over: over as usize,
                hooping: f.3 as usize,
                top: top as usize,
                over_away: f.1 > 0,
                top_away: f.2 > 0,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line covers the cells that it goes through, and only those of the
    /// design.
    #[test]
    fn a_line_covers_its_cells() {
        let g = Grid::new(BBox::new(Point::ZERO, Point::new(10.0, 5.0)));
        let line = |a: Point, b: Point| ObjectKind::Running {
            path: Path::new().move_to(a).line_to(b),
            params: Default::default(),
        };
        let cells = g.cover(&line(Point::new(1.1, 2.2), Point::new(4.1, 2.2)));
        // From cell 2 to cell 8 of 0.5 mm.
        assert_eq!(cells.len(), 7);
        for i in cells {
            let c = g.center(i as usize);
            assert!((c.y - 2.25).abs() < 1e-9 && (1.0..4.5).contains(&c.x), "{c:?}");
        }
        let out = g.cover(&line(Point::new(-5.2, 2.2), Point::new(50.0, 2.2)));
        assert_eq!(out.len(), g.cols);
    }
}
