//! A new number of stitches for a stitch object (P26 Milestone 3, ADR
//! 0283): the rows of its fills and the stitches across its columns get
//! closer or farther apart, until the object has near the number of
//! stitches that the user wants.
//!
//! - The parts come from `parts`: a pass of a column and a block of rows
//!   (rows one after the other, there and back, that step in one direction)
//!   are made again; every other stitch stays where it is: runs, underlay,
//!   lock stitches, travel and what is not known.
//! - A column: a new stitch across goes from side to side between the old
//!   needle points of each side. A split stitch keeps the parts of the old
//!   stitch at its place.
//! - Rows: a new row is between two old rows. On straight rows with one
//!   stitch length, the needle points stay on the grid of the old rows, and
//!   the offsets of the rows follow one another as before. On other rows a
//!   new row has the needle points of the old row nearest to it.
//! - The first and the last needle point of a part stay, so the stitches
//!   before and after it fit.

use std::ops::Range;

use emb_geom::{Path, Point, Transform};
use emb_model::{ObjectKind, StitchDesign, StitchKind};

use crate::part_fills::{row_layers, row_line, rows_shape};
use crate::part_objects::{passes, points_of, stitch_design_of};
use crate::parts::{PartKind, parts};

/// The least and the largest change of the density.
pub const FACTOR: (f64, f64) = (0.4, 2.5);
/// Rows and stitches across farther apart than this stay (underlay, open
/// decorative stitches), in mm.
const OPEN_MM: f64 = 1.2;
/// No rows nearer than this, in mm.
const DENSEST_MM: f64 = 0.15;
/// The ends of two rows next to each other are not farther apart than this,
/// in mm: at a step of the edge the rows are not of one block.
const TURN_MM: f64 = 3.5;
/// A turn shorter than this is no stitch of its own, in mm.
const SHORT_MM: f64 = 0.3;
/// The part of the stitches in rows that must have the stitch length of the
/// rows, to keep their grid.
const ON_LENGTH: f64 = 0.6;
/// A needle point of the grid is not nearer than this to the end of a row.
const END_MM: f64 = 0.6;

/// A part of the stitches that gets a new density.
#[derive(Debug, Clone)]
struct Block {
    /// The stitch records of the block.
    records: Range<usize>,
    /// The distance between its rows or stitches across, in mm.
    spacing_mm: f64,
    shape: Shape,
}

#[derive(Debug, Clone)]
enum Shape {
    Column {
        turns: Vec<Point>,
        /// The needle points inside each stitch across, as parts of it.
        inner: Vec<Vec<f64>>,
    },
    Rows {
        rows: Vec<Vec<Point>>,
        /// The next row starts at the needle point where a row ends.
        shared: bool,
        grid: Option<Grid>,
    },
}

/// The grid of straight rows with one stitch length.
#[derive(Debug, Clone)]
struct Grid {
    angle_deg: f64,
    length_mm: f64,
    /// For each row its offset on the grid and its place across the rows.
    rows: Vec<(f64, f64)>,
}

/// A stitch object whose density can change.
#[derive(Debug, Clone)]
pub struct Restitch {
    design: StitchDesign,
    blocks: Vec<Block>,
}

impl Restitch {
    /// The parts of a stitch object. `None` for another kind of object.
    pub fn of(kind: &ObjectKind) -> Option<Restitch> {
        let design = stitch_design_of(kind)?;
        let mut blocks: Vec<Block> = Vec::new();
        for part in parts(&design).iter().filter(|p| p.underlay_of.is_none()) {
            let pts = points_of(&design, &part.records);
            let at = part.records.start;
            match part.kind {
                PartKind::Column => column_blocks(&pts, at, &mut blocks),
                PartKind::Rows => row_blocks(&pts, at, &mut blocks),
                PartKind::Run | PartKind::Other => {}
            }
        }
        blocks.sort_by_key(|b| b.records.start);
        // (Two passes can have one stitch at the place where they turn.)
        let mut end = 0;
        blocks.retain(|b| {
            let free = b.records.start >= end;
            if free {
                end = b.records.end;
            }
            free
        });
        Some(Restitch { design, blocks })
    }

    /// The number of stitches.
    pub fn count(&self) -> usize {
        self.design
            .records
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch)
            .count()
    }

    /// The number of stitches at `factor` times the density.
    pub fn count_at(&self, factor: f64) -> usize {
        let old: usize = self.blocks.iter().map(|b| b.records.len()).sum();
        let new: usize = self
            .blocks
            .iter()
            .map(|b| b.points(factor).map_or(b.records.len(), |p| p.len()))
            .sum();
        self.count() - old + new
    }

    /// The object at `factor` times the density. The stitches of the parts
    /// that do not change stay the same to the bit.
    pub fn at(&self, factor: f64) -> ObjectKind {
        let mut path = Path::new();
        let mut trims = Vec::new();
        let (mut subs, mut trim) = (0usize, false);
        let mut blocks = self.blocks.iter().peekable();
        let mut i = 0;
        while let Some(r) = self.design.records.get(i) {
            if let Some(b) = blocks.next_if(|b| b.records.start == i)
                && let Some(points) = b.points(factor)
            {
                for p in points {
                    path = path.line_to(p);
                }
                i = b.records.end;
                continue;
            }
            match r.kind {
                StitchKind::Trim => trim = true,
                StitchKind::Jump => {
                    if std::mem::take(&mut trim) {
                        trims.push(subs);
                    }
                    path = path.move_to(r.pos);
                    subs += 1;
                }
                _ => path = path.line_to(r.pos),
            }
            i += 1;
        }
        ObjectKind::Stitches { path, trims }
    }
}

/// The change of the density that gives near `target` stitches in all of
/// `list` together (in [`FACTOR`]).
pub fn factor_for(list: &[Restitch], target: usize) -> f64 {
    let count = |f: f64| list.iter().map(|r| r.count_at(f)).sum::<usize>();
    if count(1.0) == target {
        return 1.0;
    }
    let (mut lo, mut hi) = FACTOR;
    let mut best = (count(1.0).abs_diff(target), 1.0);
    for _ in 0..24 {
        let f = (lo + hi) / 2.0;
        let n = count(f);
        if n.abs_diff(target) < best.0 {
            best = (n.abs_diff(target), f);
        }
        if n < target {
            lo = f;
        } else {
            hi = f;
        }
    }
    for f in [FACTOR.0, FACTOR.1] {
        if count(f).abs_diff(target) < best.0 {
            best = (count(f).abs_diff(target), f);
        }
    }
    best.1
}

/// The number of rows for `factor` times the density of `n` rows: with the
/// same parity, so the last row ends on the side where it did.
fn new_number(n: usize, factor: f64) -> usize {
    let least = if n.is_multiple_of(2) { 2 } else { 3 };
    let half = ((n as f64 * factor - n as f64) / 2.0).round() as i64;
    (n as i64 + 2 * half).max(least) as usize
}

impl Block {
    /// The needle points of the block after its first one at `factor` times
    /// the density; `None` if it does not change.
    fn points(&self, factor: f64) -> Option<Vec<Point>> {
        let f = factor.clamp(FACTOR.0, FACTOR.1);
        let f = f.min((self.spacing_mm / DENSEST_MM).max(1.0));
        match &self.shape {
            Shape::Column { turns, inner } => {
                let legs = turns.len() - 1;
                let m = new_number(legs, f);
                (m != legs).then(|| column_points(turns, inner, m))
            }
            Shape::Rows { rows, shared, grid } => {
                let m = new_number(rows.len(), f);
                (m != rows.len()).then(|| row_points(rows, *shared, grid.as_ref(), m))
            }
        }
    }
}

fn column_blocks(pts: &[Point], at: usize, out: &mut Vec<Block>) {
    for pass in passes(pts) {
        let legs = pass.turns.len().saturating_sub(1);
        let spacing_mm = pass.spacing();
        if legs < 6 || spacing_mm > OPEN_MM || pass.stitches.end > pts.len() - 1 {
            continue;
        }
        // The needle points inside each stitch across.
        let mut inner = vec![Vec::new(); legs];
        let mut k = 0;
        let mut found = true;
        for p in &pts[pass.stitches.start + 1..=pass.stitches.end] {
            let (Some(&a), Some(&b)) = (pass.turns.get(k), pass.turns.get(k + 1)) else {
                found = false;
                break;
            };
            if *p == b {
                k += 1;
                continue;
            }
            let ab = b - a;
            let t = (*p - a).dot(ab) / ab.dot(ab).max(1e-12);
            if t > 0.02 && t < 0.98 {
                inner[k].push(t);
            }
        }
        if !found || k != legs {
            continue;
        }
        out.push(Block {
            records: at + pass.stitches.start..at + pass.stitches.end,
            spacing_mm,
            shape: Shape::Column {
                turns: pass.turns,
                inner,
            },
        });
    }
}

/// The needle points of a column with `m` stitches across.
fn column_points(turns: &[Point], inner: &[Vec<f64>], m: usize) -> Vec<Point> {
    let legs = turns.len() - 1;
    // The place on the side `side` at the turn `u` (a number between two
    // turns of the side).
    let on_side = |u: f64, side: usize| {
        let last = legs - (legs + side) % 2;
        let lo = ((u - side as f64) / 2.0).floor().max(0.0) as usize * 2 + side;
        let lo = lo.min(last.saturating_sub(2).max(side));
        if lo + 2 > last {
            return turns[lo.min(legs)];
        }
        turns[lo].lerp(turns[lo + 2], ((u - lo as f64) / 2.0).clamp(0.0, 1.0))
    };
    let turn = |j: usize| match j {
        0 => turns[0],
        j if j == m => turns[legs],
        j => on_side(j as f64 / m as f64 * legs as f64, j % 2),
    };
    let mut out = Vec::new();
    let mut a = turns[0];
    for j in 0..m {
        let b = turn(j + 1);
        // The old stitch across nearest to it that goes the same way.
        let u = (j as f64 + 0.5) / m as f64 * legs as f64 - 0.5;
        let k = ((u - (j % 2) as f64) / 2.0).round().max(0.0) as usize * 2 + j % 2;
        let k = if k >= legs { k.saturating_sub(2) } else { k };
        out.extend(inner[k.min(legs - 1)].iter().map(|&t| a.lerp(b, t)));
        out.push(b);
        a = b;
    }
    out
}

fn row_blocks(pts: &[Point], at: usize, out: &mut Vec<Block>) {
    for layer in row_layers(pts) {
        let Some(shape) = rows_shape(&layer.rows) else {
            continue;
        };
        if shape.spacing_mm > OPEN_MM {
            continue;
        }
        let to_rows = Transform::rotate_deg(-shape.angle_deg);
        // Each row: the middle of its ends across the rows, and if it goes
        // to the right.
        let line: Vec<(f64, bool)> = layer
            .rows
            .iter()
            .map(|r| {
                let (a, b) = (to_rows.apply(r[0]), to_rows.apply(r[r.len() - 1]));
                ((a.y + b.y) / 2.0, b.x > a.x)
            })
            .collect();
        let follows = |i: usize, step: f64| {
            let d = line[i + 1].0 - line[i].0;
            let (from, to) = (layer.ends[i].1, layer.ends[i + 1].0);
            line[i].1 != line[i + 1].1
                && d * step >= 0.0
                && d != 0.0
                && d.abs() <= 2.5 * shape.spacing_mm
                && to >= from
                && to - from <= 2
                && pts[from].distance(pts[to]) <= TURN_MM
                && pts[layer.ends[i].0].distance(pts[layer.ends[i + 1].1]) <= TURN_MM
        };
        let mut i = 0;
        while i + 1 < layer.rows.len() {
            let step = line[i + 1].0 - line[i].0;
            let mut e = i;
            while e + 1 < layer.rows.len() && follows(e, step) {
                e += 1;
            }
            if e >= i + 3 {
                let rows = layer.rows[i..=e].to_vec();
                let joints = (i..e).filter(|&k| layer.ends[k].1 == layer.ends[k + 1].0).count();
                out.push(Block {
                    records: at + layer.ends[i].0..at + layer.ends[e].1,
                    spacing_mm: (line[e].0 - line[i].0).abs() / (e - i) as f64,
                    shape: Shape::Rows {
                        grid: grid(&rows, shape.angle_to_keep(), shape.stitch_length_mm),
                        rows,
                        shared: 2 * joints > e - i,
                    },
                });
            }
            i = e.max(i + 1);
        }
    }
}

/// The grid of `rows`; `None` if they are not straight rows with one stitch
/// length.
fn grid(rows: &[Vec<Point>], angle_deg: f64, length: f64) -> Option<Grid> {
    if !(0.3..=20.0).contains(&length) {
        return None;
    }
    let to_rows = Transform::rotate_deg(-angle_deg);
    let (mut on, mut all, mut bent) = (0usize, 0usize, 0usize);
    let mut found: Vec<(Option<f64>, f64)> = Vec::new();
    for r in rows {
        let t: Vec<Point> = r.iter().map(|p| to_rows.apply(*p)).collect();
        let v = row_line(&t);
        // (The end of a row can be on the turn to the next.)
        let inner = &t[1..t.len() - 1];
        bent += usize::from(inner.iter().any(|p| (p.y - v).abs() > 0.15));
        for w in inner.windows(2) {
            all += 1;
            on += usize::from(((w[1].x - w[0].x).abs() / length - 1.0).abs() < 0.1);
        }
        found.push((inner.get(inner.len() / 2).map(|p| p.x.rem_euclid(length)), v));
    }
    if all == 0 || (on as f64) < ON_LENGTH * all as f64 || 5 * bent > rows.len() {
        return None;
    }
    // A row with no needle point inside takes the offset of the row before.
    let mut last = found.iter().find_map(|f| f.0)?;
    let rows = found
        .into_iter()
        .map(|(o, v)| {
            last = o.unwrap_or(last);
            (last, v)
        })
        .collect();
    Some(Grid {
        angle_deg,
        length_mm: length,
        rows,
    })
}

/// The point at the part `s` of the length of a row.
fn row_at(row: &[Point], s: f64) -> Point {
    let total: f64 = row.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = s.clamp(0.0, 1.0) * total;
    for w in row.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= d && d > 0.0 {
            return w[0].lerp(w[1], left / d);
        }
        left -= d;
    }
    row[row.len() - 1]
}

/// The needle points of `m` rows in place of `rows`, after the first one.
fn row_points(rows: &[Vec<Point>], shared: bool, grid: Option<&Grid>, m: usize) -> Vec<Point> {
    let n = rows.len();
    // The rows, all in the direction of the first one.
    let same: Vec<Vec<Point>> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut r = r.clone();
            if i % 2 == 1 {
                r.reverse();
            }
            r
        })
        .collect();
    let mut out = Vec::new();
    for j in 0..m {
        let u = j as f64 / (m - 1) as f64 * (n - 1) as f64;
        let i = (u.floor() as usize).min(n - 2);
        let t = u - i as f64;
        let (r0, r1) = (&same[i], &same[i + 1]);
        let at = |s: f64| row_at(r0, s).lerp(row_at(r1, s), t);
        let (a, b) = match j {
            0 => (same[0][0], same[0][same[0].len() - 1]),
            j if j == m - 1 => (same[n - 1][0], same[n - 1][same[n - 1].len() - 1]),
            _ => (at(0.0), at(1.0)),
        };
        let mut row = vec![a];
        if let Some(g) = grid {
            let (to_rows, back) = (Transform::rotate_deg(-g.angle_deg), Transform::rotate_deg(g.angle_deg));
            let length = g.length_mm;
            let v = g.rows[i].1 + (g.rows[i + 1].1 - g.rows[i].1) * t;
            let (xa, xb) = (to_rows.apply(a).x, to_rows.apply(b).x);
            let (lo, hi) = (xa.min(xb), xa.max(xb));
            let margin = END_MM.min(length * 0.45);
            let mut x = lo + (g.rows[j % n].0 - lo).rem_euclid(length);
            let mut xs = Vec::new();
            while x < hi - margin {
                if x > lo + margin {
                    xs.push(x);
                }
                x += length;
            }
            if xb < xa {
                xs.reverse();
            }
            row.extend(xs.into_iter().map(|x| back.apply(Point::new(x, v))));
        } else {
            let near = &same[if t < 0.5 { i } else { i + 1 }];
            let total: f64 = near.windows(2).map(|w| w[0].distance(w[1])).sum();
            let mut s = 0.0;
            for w in near.windows(2).take(near.len() - 2) {
                s += w[0].distance(w[1]);
                row.push(at(s / total.max(1e-9)));
            }
        }
        row.push(b);
        if j % 2 == 1 {
            row.reverse();
        }
        let short = out.last().is_some_and(|p: &Point| p.distance(row[0]) < SHORT_MM);
        let skip = usize::from(j == 0 || shared || short);
        out.extend(row.into_iter().skip(skip));
    }
    out
}

#[cfg(test)]
mod tests {
    use emb_model::{Design, FillParams, Rgb, RunningParams, SatinGeometry, SatinParams};

    use super::*;

    fn plan(kind: ObjectKind) -> ObjectKind {
        let mut d = Design::new("t");
        let t = d.add_thread("t", Rgb(0, 0, 0));
        d.add_object(t, kind);
        let p = emb_stitch::build_plan(&d, &Default::default(), &mut Default::default());
        crate::part_objects::stitches_of(&p.stitches, std::slice::from_ref(&(0..p.stitches.records.len() - 1)))
    }

    fn rect(w: f64, h: f64) -> Path {
        Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(w, 0.0))
            .line_to(Point::new(w, h))
            .line_to(Point::new(0.0, h))
            .close()
    }

    fn fill() -> ObjectKind {
        plan(ObjectKind::Fill {
            outer: rect(40.0, 25.0),
            holes: vec![],
            params: FillParams {
                angle_deg: 30.0,
                ..Default::default()
            },
        })
    }

    fn satin() -> ObjectKind {
        let line = |y: f64| {
            Path::new()
                .move_to(Point::new(0.0, y))
                .line_to(Point::new(50.0, y * 1.5))
        };
        plan(ObjectKind::Satin {
            geometry: SatinGeometry {
                rail_a: line(0.0),
                rail_b: line(5.0),
                rungs: vec![],
            },
            params: SatinParams::default(),
        })
    }

    fn points(k: &ObjectKind) -> Vec<Point> {
        k.paths().next().unwrap().points().collect()
    }

    #[test]
    fn a_fill_and_a_column_get_a_target_count() {
        for kind in [fill(), satin()] {
            let r = Restitch::of(&kind).unwrap();
            let n = r.count();
            let area = kind.control_bbox().unwrap().expand(0.3);
            for part in [0.6, 0.8, 1.3, 1.7] {
                let target = (n as f64 * part) as usize;
                let f = factor_for(std::slice::from_ref(&r), target);
                let new = r.at(f);
                let got = Restitch::of(&new).unwrap().count();
                assert_eq!(got, r.count_at(f));
                assert!(
                    got.abs_diff(target) as f64 <= 0.02 * n as f64,
                    "{n} to {target}: {got} at {f}"
                );
                let p = points(&new);
                assert!(p.iter().all(|p| area.contains(*p)), "in the shape");
                assert_eq!((p[0], p.last()), (points(&kind)[0], points(&kind).last()));
                let long = p.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f64::max);
                assert!(long < 9.0, "no long stitch: {long}");
            }
            assert_eq!(r.at(1.0), kind, "the same density: the same stitches");
        }
    }

    #[test]
    fn a_denser_fill_keeps_its_pattern() {
        // The rows of a tatami fill: no two rows next to each other have
        // their needle points at the same places.
        let r = Restitch::of(&fill()).unwrap();
        let new = r.at(1.5);
        let pts = points(&new);
        let rows = row_layers(&pts);
        let rows = &rows.iter().max_by_key(|l| l.rows.len()).unwrap().rows;
        let shape = rows_shape(rows).unwrap();
        assert!((shape.angle_deg - 30.0).abs() < 1.0, "{shape:?}");
        assert!((shape.spacing_mm - 0.4 / 1.5).abs() < 0.03, "{shape:?}");
        assert_eq!(shape.staggers, Some(4), "{shape:?}");
    }

    #[test]
    fn runs_and_underlay_and_trims_stay() {
        let run = |y: f64| {
            plan(ObjectKind::Running {
                path: Path::new().move_to(Point::new(0.0, y)).line_to(Point::new(30.0, y)),
                params: RunningParams::default(),
            })
        };
        let r = Restitch::of(&run(0.0)).unwrap();
        assert_eq!(r.at(2.0), run(0.0));
        assert_eq!(r.count_at(2.0), r.count());
        // A fill after a trim after a line.
        let (ObjectKind::Stitches { path: a, .. }, ObjectKind::Stitches { path: b, .. }) = (run(-10.0), fill()) else {
            panic!()
        };
        let mut both = a.clone();
        both.cmds.extend(b.cmds);
        let kind = ObjectKind::Stitches {
            path: both,
            trims: vec![1],
        };
        let r = Restitch::of(&kind).unwrap();
        let ObjectKind::Stitches { path, trims } = r.at(0.5) else {
            panic!()
        };
        assert_eq!(trims, [1]);
        assert_eq!(path.subpaths()[0], a);
        // No stitches at all, one stitch and a broken place do not stop it.
        for cmds in [
            Path::new(),
            Path::new().move_to(Point::ZERO),
            Path::new()
                .move_to(Point::new(f64::NAN, 0.0))
                .line_to(Point::new(1.0, f64::NAN))
                .line_to(Point::new(2.0, 1.0)),
        ] {
            let k = ObjectKind::Stitches {
                path: cmds,
                trims: vec![],
            };
            let r = Restitch::of(&k).unwrap();
            let _ = factor_for(std::slice::from_ref(&r), 100);
            let _ = r.at(2.0);
        }
    }
}
