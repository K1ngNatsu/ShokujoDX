//! Satin columns: zigzag stitches between two rails, with underlay.
//!
//! Not a port. The method follows the public Ink/Stitch documentation for
//! satin columns (rails and rungs) and common digitizing practice:
//!
//! - Rungs cut the rails into sections. In a section, a point at fraction
//!   `f` of rail A pairs with the point at the same fraction of rail B. The
//!   start and the end of the rails are rungs too.
//! - Spacing is measured along the middle of the column: the mean length
//!   of the two rail parts. It is the distance between two needle points on
//!   the same side, so the thread crosses the column every half spacing.
//! - Pull compensation makes each stitch longer at both ends.
//! - Short stitches: where the stitches on one side are nearer than
//!   [`SHORT_DIST_MM`] (the inside of a tight curve, or a side that the
//!   stitches meet at a small angle), every second stitch on that side
//!   ends [`SHORT_INSET`] of the width before the rail. The distance is
//!   from a needle point to the line of the pair two before it (ADR 0180).
//! - Stitches that run almost along the column (the end of a column bent
//!   by an envelope, where a side turns toward the stitches) come close
//!   together across the stitches, also when they are `step` apart along
//!   the middle. There a pair is left out while the pair after it is not
//!   farther than one step across the stitches from the pair before it
//!   ([`thin_across`], ADR 0180). Where the pairs are more than half a
//!   step apart across the stitches, they do not change, but where a stitch
//!   runs almost along a side (less than 25°), the pairs that stay are 1 to
//!   1.5 steps apart where they were half a step apart (ADR 0181).
//! - Auto split: a stitch longer than `split_mm` (default 7 mm) gets needle points
//!   along it. Their positions change from stitch to stitch, so they do not
//!   make a line.
//! - Underlay layers each go from the start of the column to the end and
//!   back, so the top stitching always starts at the start and ends at the end.

use emb_geom::{Path, Point, Polyline};
use emb_model::{SatinGeometry, SatinParams, Underlay, UnderlayLayer};

use crate::object::FLATTEN_TOL_MM;
use crate::running;

/// Stitches on one side nearer than this make short stitches: the distance
/// from a needle point to the line of the pair two before it.
pub const SHORT_DIST_MM: f64 = 0.25;
/// A short stitch ends this fraction of the column width before the rail.
pub const SHORT_INSET: f64 = 0.15;
/// The largest settings of the short stitches.
pub const MAX_SHORT_DIST_MM: f64 = 1.0;
pub const MAX_SHORT_INSET: f64 = 0.4;
/// The underlay of a column of a letter stops this far before another
/// part of the letter, in mm: the top stitches of that part go past its
/// outline (pull compensation), and a joint is not a sharp line (ADR 0163).
pub const JOINT_MARGIN_MM: f64 = 1.0;
/// Smallest split length that the generator accepts, in mm.
pub const MIN_SPLIT_MM: f64 = 1.0;
/// The liquid effect samples the rails this often, in mm.
const LIQUID_STEP_MM: f64 = 0.5;
/// Seed of the jagged edge of satin.
const JAGGED_SEED: u64 = 0x4A47;
/// Stitch length of center walk and edge walk underlay.
pub const WALK_LEN_MM: f64 = 2.0;
/// The farthest that an underlay goes past the edge of its object, mm.
pub(crate) const MAX_OUTSET_MM: f64 = 10.0;
/// The step of the middle line and of the test of a straight line in a
/// column for [`Column::way_in`], mm.
const MIDDLE_STEP_MM: f64 = 0.25;
/// `Auto` underlay: columns wider than this get edge walk and zigzag, narrower ones a center walk.
pub const AUTO_WIDE_MM: f64 = 2.0;
/// `Auto` underlay: columns narrower than this get no underlay.
pub const AUTO_MIN_MM: f64 = 1.0;
const AUTO_INSET_MM: f64 = 0.4;
/// [`Column::sewn_pairs`]: an interval between two rungs shorter than this
/// many steps has no needle point of its own at its rungs (one stitch
/// spacing, as the top stitches have a pair at each half of it).
pub const SEWN_MERGE_STEPS: f64 = 2.0;

/// [`Column::sewn_pairs`]: an interval between two rungs in which one side
/// goes on less than this part of the other side is a pivot, and its rungs
/// keep their needle points.
pub const PIVOT_PART: f64 = 0.1;

/// [`Column::untangled_rungs`] makes at most this number of pairs between
/// two rungs.
const UNTANGLE_MAX_PAIRS: f64 = 20_000.0;
const AUTO_ZIGZAG_SPACING_MM: f64 = 2.0;
/// The distance of the pairs of a leaned column, along the rails, mm.
const LEAN_STEP_MM: f64 = 0.5;
const HEAVY_ZIGZAG_SPACING_MM: f64 = 1.2;

/// A rail flattened to a polyline, with the length along it at each point.
#[derive(Clone)]
struct Rail {
    pts: Vec<Point>,
    at_len: Vec<f64>,
}

impl Rail {
    fn new(path: &Path) -> Option<Rail> {
        let mut pts: Vec<Point> = Vec::new();
        for pl in path.flatten(FLATTEN_TOL_MM) {
            // A closed rail (a ring) ends where it starts.
            let close = pl.closed.then(|| pl.points.first().copied()).flatten();
            for p in pl.points.into_iter().chain(close) {
                if pts.last() != Some(&p) {
                    pts.push(p);
                }
            }
        }
        if pts.len() < 2 {
            return None;
        }
        let mut at_len = vec![0.0];
        for w in pts.windows(2) {
            at_len.push(at_len[at_len.len() - 1] + w[0].distance(w[1]));
        }
        Some(Rail { pts, at_len })
    }

    fn len(&self) -> f64 {
        self.at_len[self.at_len.len() - 1]
    }

    fn at(&self, s: f64) -> Point {
        let s = s.clamp(0.0, self.len());
        let i = self.at_len.partition_point(|&l| l <= s).clamp(1, self.pts.len() - 1);
        let seg = self.at_len[i] - self.at_len[i - 1];
        let t = if seg > 0.0 { (s - self.at_len[i - 1]) / seg } else { 0.0 };
        self.pts[i - 1].lerp(self.pts[i], t)
    }

    /// Length along the rail of the rail point nearest to `p`.
    fn project(&self, p: Point) -> f64 {
        self.project_near(p, None)
    }

    /// [`Rail::project`]; where the rail passes `p` more than one time (as
    /// near), the place nearest to the part `near` (0 to 1) of its length.
    fn project_near(&self, p: Point, near: Option<f64>) -> f64 {
        let places: Vec<(f64, f64)> = self
            .pts
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let d = w[1] - w[0];
                let l2 = d.length_sq();
                let t = if l2 > 0.0 {
                    ((p - w[0]).dot(d) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (
                    p.distance(w[0].lerp(w[1], t)),
                    self.at_len[i] + t * (self.at_len[i + 1] - self.at_len[i]),
                )
            })
            .collect();
        let best = places.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
        let tie = best + 1e-9 * self.len().max(1.0);
        let len = self.len().max(1e-12);
        places
            .iter()
            .filter(|x| x.0 <= tie)
            .min_by(|x, y| match near {
                Some(f) => (x.1 / len - f).abs().total_cmp(&(y.1 / len - f).abs()),
                None => x.1.total_cmp(&y.1),
            })
            .map_or(0.0, |x| x.1)
    }

    /// The places of the two points of a rung on rails `a` and `b`. A rail
    /// that goes over the same points two times (a stroke of a letter that
    /// goes round and ends on itself) has two places for a point: the
    /// place in the part of the column of the other point is taken.
    fn rung(a: &Rail, b: &Rail, pa: Point, pb: Point) -> (f64, f64) {
        let sa = a.project(pa);
        let sb = b.project_near(pb, Some(sa / a.len().max(1e-12)));
        let sa = a.project_near(pa, Some(sb / b.len().max(1e-12)));
        (sa, sb)
    }
}

/// The column: rails and the rung positions on each rail.
pub struct Column {
    a: Rail,
    b: Rail,
    /// Pairs of lengths along rail A and rail B, increasing in both.
    rungs: Vec<(f64, f64)>,
    /// Pairs are spaced evenly over the whole column, not section by section
    /// (the dense rungs of the liquid effect).
    even: bool,
    /// With `even`: the distance between two rungs is measured across the
    /// stitches (from the middle of one rung to the line of the other), not
    /// along the rails. For the sections of a column fill, whose rungs are
    /// parallel: an edge almost along the stitches then does not crowd them.
    across: bool,
}

impl Column {
    pub fn new(g: &SatinGeometry) -> Option<Column> {
        let a = Rail::new(&g.rail_a)?;
        let b = Rail::new(&g.rail_b)?;
        let mut inner: Vec<(f64, f64)> = g.rungs.iter().map(|(pa, pb)| Rail::rung(&a, &b, *pa, *pb)).collect();
        inner.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut rungs = vec![(0.0, 0.0)];
        for r in inner {
            // A rung that would cross the previous one is not used.
            let last = rungs[rungs.len() - 1];
            if r.0 > last.0 + 1e-6 && r.1 > last.1 + 1e-6 && r.0 < a.len() - 1e-6 && r.1 < b.len() - 1e-6 {
                rungs.push(r);
            }
        }
        rungs.push((a.len(), b.len()));
        Some(Column {
            a,
            b,
            rungs,
            even: false,
            across: false,
        })
    }

    /// A way from `p` to `q` (points in the column) that stays in the
    /// column (ADR 0222): [`Way::between`].
    pub fn way_in(&self, p: Point, q: Point) -> Vec<Point> {
        Way::new(self).between(p, q)
    }

    /// Point pairs across the column, about `step` apart along the middle,
    /// from the start to the end. The first and last pairs are the rail ends.
    pub fn pairs(&self, step: f64) -> Vec<(Point, Point)> {
        if self.even {
            return self.even_pairs(step);
        }
        let step = step.max(0.05);
        let mut out = vec![(self.a.at(0.0), self.b.at(0.0))];
        for w in self.rungs.windows(2) {
            let (la, lb) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let n = ((la + lb) / 2.0 / step).round().max(1.0) as usize;
            for q in 1..=n {
                let f = q as f64 / n as f64;
                out.push((self.a.at(w[0].0 + f * la), self.b.at(w[0].1 + f * lb)));
            }
        }
        out
    }

    /// As [`Column::pairs`], for the stitches of the column: a rung is a
    /// needle point only at the ends of an interval between rungs of
    /// [`SEWN_MERGE_STEPS`] steps or more, and where pivots start or end (one
    /// side goes on less than [`PIVOT_PART`] of the other: the untangled
    /// rungs of a turn). Other intervals in a row, and pivots in a row on
    /// the same side (a fan), are one part with pairs at even steps of its
    /// middle length, on the lines between its rungs (the pairing of the
    /// rails stays). Rungs much closer than the stitches (the 40 rungs of a
    /// short column cut back at a joint, the many points of a small letter,
    /// the rungs of a fan) then do not make the column dense (ADR 0219). A
    /// part whose pairs would cross gets the pairs of [`Column::pairs`], so
    /// the stitches have no crossing that the measures do not count. A
    /// column whose rungs are all far apart gets the pairs of
    /// [`Column::pairs`].
    pub fn sewn_pairs(&self, step: f64) -> Vec<(Point, Point)> {
        if self.even {
            return self.even_pairs(step);
        }
        let step = step.max(0.05);
        let r = &self.rungs;
        let m = r.len();
        let mid = |i: usize| ((r[i + 1].0 - r[i].0) + (r[i + 1].1 - r[i].1)) / 2.0;
        let big = |i: usize| mid(i) >= SEWN_MERGE_STEPS * step;
        // A pivot and its side: rail A (`Some(true)`) or rail B stays.
        let pivot = |i: usize| {
            let (la, lb) = (r[i + 1].0 - r[i].0, r[i + 1].1 - r[i].1);
            (la.min(lb) <= PIVOT_PART * la.max(lb)).then_some(la <= lb)
        };
        // The rungs that keep a needle point: the ends of the column, the
        // ends of each long interval, and where pivots start or end.
        let kept: Vec<usize> = (0..m)
            .filter(|&i| i == 0 || i + 1 == m || big(i - 1) || big(i) || pivot(i - 1) != pivot(i))
            .collect();
        // The pairs of one interval: those of `Column::pairs`, to the bit.
        let interval = |out: &mut Vec<(Point, Point)>, s: usize| {
            let (la, lb) = (r[s + 1].0 - r[s].0, r[s + 1].1 - r[s].1);
            let n = ((la + lb) / 2.0 / step).round().max(1.0) as usize;
            for q in 1..=n {
                let f = q as f64 / n as f64;
                out.push((self.a.at(r[s].0 + f * la), self.b.at(r[s].1 + f * lb)));
            }
        };
        let mut out = vec![(self.a.at(0.0), self.b.at(0.0))];
        for w in kept.windows(2) {
            let (s, e) = (w[0], w[1]);
            if e == s + 1 {
                interval(&mut out, s);
                continue;
            }
            // The middle length at each rung of the part (also of a fan:
            // spaced on the side that moves, the travel of a letter showed
            // on its stitches, and the pivot got two times the needle
            // points).
            let mut at = vec![0.0];
            for i in s..e {
                at.push(at[at.len() - 1] + mid(i));
            }
            let total = at[at.len() - 1];
            let n = (total / step).round().max(1.0) as usize;
            let first = out.len() - 1;
            for q in 1..=n {
                let l = total * q as f64 / n as f64;
                let j = at.partition_point(|&x| x <= l).clamp(1, at.len() - 1);
                let seg = at[j] - at[j - 1];
                let f = if seg > 0.0 { (l - at[j - 1]) / seg } else { 1.0 };
                let (r0, r1) = (r[s + j - 1], r[s + j]);
                out.push((self.a.at(r0.0 + f * (r1.0 - r0.0)), self.b.at(r0.1 + f * (r1.1 - r0.1))));
            }
            // A part whose pairs cross (the audit of 2026-12-14: 18 of 274
            // random tangled columns) sews the pairs of each interval.
            if out[first..].windows(2).any(|w| pairs_cross(w[0], w[1])) {
                out.truncate(first + 1);
                for i in s..e {
                    interval(&mut out, i);
                }
            }
        }
        out
    }

    /// As [`Column::pairs`], at even steps of the middle length over the
    /// whole column: not a pair at each rung. Where rungs come close (the
    /// pivots of a column that turns), the pairs do not crowd. The
    /// underlay uses these pairs (ADR 0163).
    pub fn even_pairs(&self, step: f64) -> Vec<(Point, Point)> {
        let step = step.max(0.05);
        let mut out = vec![(self.a.at(0.0), self.b.at(0.0))];
        // The middle length at each rung, then pairs at even steps of it.
        let mut mid = vec![0.0];
        for w in self.rungs.windows(2) {
            let d = if self.across {
                let (a0, b0) = (self.a.at(w[0].0), self.b.at(w[0].1));
                let m1 = self.a.at(w[1].0).midpoint(self.b.at(w[1].1));
                let r = b0 - a0;
                match r.normalized() {
                    Some(u) => u.cross(m1 - a0).abs(),
                    None => a0.distance(m1),
                }
            } else {
                ((w[1].0 - w[0].0) + (w[1].1 - w[0].1)) / 2.0
            };
            mid.push(mid[mid.len() - 1] + d);
        }
        let total = mid[mid.len() - 1];
        let n = (total / step).round().max(1.0) as usize;
        for q in 1..=n {
            let m = total * q as f64 / n as f64;
            let j = mid.partition_point(|&l| l <= m).clamp(1, mid.len() - 1);
            let seg = mid[j] - mid[j - 1];
            let f = if seg > 0.0 { (m - mid[j - 1]) / seg } else { 0.0 };
            let (r0, r1) = (self.rungs[j - 1], self.rungs[j]);
            out.push((self.a.at(r0.0 + f * (r1.0 - r0.0)), self.b.at(r0.1 + f * (r1.1 - r0.1))));
        }
        out
    }

    /// Rungs with which no pair across the column crosses the pair before
    /// it, for pairs about `step` apart: where a pair would cross the one
    /// before it (a fast turn, a slanted end), one side stays and the other
    /// goes on (a pivot: the side that stays goes on a millionth of the
    /// length of the rails, so that the rung comes after the one before
    /// it). `None` if no pair crosses. The rungs are in the order of the
    /// column, with the rail points of each.
    pub fn untangled_rungs(&self, step: f64) -> Option<Vec<(Point, Point)>> {
        // At most [`UNTANGLE_MAX_PAIRS`] pairs between two rungs: a step
        // of 0 (lettering with a height that is not more than 0) asked for
        // more memory than a computer has (the audit of P21).
        let longest = self.a.len().max(self.b.len());
        if !longest.is_finite() {
            return None;
        }
        let step = step.max(longest / UNTANGLE_MAX_PAIRS).max(1e-9);
        // The places of the pairs on the two rails.
        let mut target: Vec<(f64, f64)> = vec![(0.0, 0.0)];
        for w in self.rungs.windows(2) {
            let (la, lb) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let n = ((la + lb) / 2.0 / step).round().max(1.0) as usize;
            for q in 1..=n {
                let f = q as f64 / n as f64;
                target.push((w[0].0 + f * la, w[0].1 + f * lb));
            }
        }
        let line = |r: (f64, f64)| (self.a.at(r.0), self.b.at(r.1));
        let cross = |x: (f64, f64), y: (f64, f64)| pairs_cross(line(x), line(y));
        let tiny = 1e-6 * (self.a.len() + self.b.len()).max(1e-9);
        let mut out: Vec<(f64, f64)> = vec![target[0]];
        let mut changed = false;
        for &t in &target[1..] {
            let last = out[out.len() - 1];
            if !cross(last, t) {
                out.push(t);
                continue;
            }
            changed = true;
            // A pivot on one side: the side that went on less stays.
            let stay_b = (t.0, last.1 + tiny);
            let stay_a = (last.0 + tiny, t.1);
            let ok = |c: (f64, f64)| c.0 > last.0 && c.1 > last.1 && !cross(last, c);
            let pick = match (ok(stay_a), ok(stay_b)) {
                (true, true) => {
                    if t.0 - last.0 <= t.1 - last.1 {
                        stay_a
                    } else {
                        stay_b
                    }
                }
                (true, false) => stay_a,
                (false, true) => stay_b,
                (false, false) => continue,
            };
            out.push(pick);
        }
        if !changed {
            return None;
        }
        // The ends are the ends of the rails; the rungs between them, with
        // the places that the lines between their neighbours give dropped.
        let end = (self.a.len(), self.b.len());
        while out.len() > 1 && (out[out.len() - 1].0 >= end.0 - tiny || out[out.len() - 1].1 >= end.1 - tiny) {
            out.pop();
        }
        out.push(end);
        let mut kept: Vec<(f64, f64)> = vec![out[0]];
        for k in 1..out.len() - 1 {
            let (p, q) = (kept[kept.len() - 1], out[k + 1]);
            let along = |x: f64, x0: f64, x1: f64| {
                if (x1 - x0).abs() > 1e-12 {
                    (x - x0) / (x1 - x0)
                } else {
                    0.0
                }
            };
            let fa = along(out[k].0, p.0, q.0);
            let fb = along(out[k].1, p.1, q.1);
            if (fa - fb).abs() > 1e-3 {
                kept.push(out[k]);
            }
        }
        Some(kept[1..].iter().map(|&r| line(r)).collect())
    }

    /// Liquid effect: the pairing of the rails changes evenly. The rungs
    /// become a dense list whose rail-B lengths are a moving mean over
    /// about two column widths, so sharp changes of stitch angle spread out.
    pub fn make_liquid(&mut self) {
        if self.rungs.len() <= 2 {
            return;
        }
        let window = 2.0 * self.mean_width().max(1.0);
        let (la, lb) = (self.a.len(), self.b.len());
        let n = ((la / LIQUID_STEP_MM).ceil() as usize).max(2);
        let xs: Vec<f64> = (0..=n).map(|i| la * i as f64 / n as f64).collect();
        let map = |x: f64| {
            let i = self.rungs.partition_point(|r| r.0 <= x).clamp(1, self.rungs.len() - 1);
            let (r0, r1) = (self.rungs[i - 1], self.rungs[i]);
            let t = if r1.0 > r0.0 { (x - r0.0) / (r1.0 - r0.0) } else { 0.0 };
            r0.1 + t * (r1.1 - r0.1)
        };
        let ys: Vec<f64> = xs.iter().map(|&x| map(x)).collect();
        let half = ((window / 2.0) / (la / n as f64)).round().max(1.0) as usize;
        let mut rungs = vec![(0.0, 0.0)];
        for (i, &x) in xs.iter().enumerate().take(n).skip(1) {
            // A window of the same size on both sides, smaller near the ends.
            let h = half.min(i).min(n - i);
            let (lo, hi) = (i - h, i + h);
            let y = ys[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
            let last = rungs[rungs.len() - 1];
            if x > last.0 + 1e-6 && y > last.1 + 1e-6 && y < lb - 1e-6 {
                rungs.push((x, y));
            }
        }
        rungs.push((la, lb));
        self.rungs = rungs;
        self.even = true;
    }

    /// The column with its top stitches at `lean_deg` from square (P22
    /// Milestone 4, ADR 0171): pairs about [`LEAN_STEP_MM`] apart, each with
    /// its point on rail B moved along rail B by the width there times the
    /// tangent of the lean. Near an end the moved point stops at the end of
    /// rail B: the stitches there fan from the corner, and no needle point
    /// goes out of the column. The ends of the column stay.
    pub fn leaned(&self, lean_deg: f64) -> Column {
        let (s, c) = emb_geom::math::sin_cos_deg(
            lean_deg.clamp(-emb_model::object::MAX_LEAN_DEG, emb_model::object::MAX_LEAN_DEG),
        );
        let tan = s / c;
        let (la, lb) = (self.a.len(), self.b.len());
        let mut rungs = vec![(0.0, 0.0)];
        for w in self.rungs.windows(2) {
            let (da, db) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let n = ((da + db) / 2.0 / LEAN_STEP_MM).ceil().max(1.0) as usize;
            for q in 1..=n {
                let f = q as f64 / n as f64;
                let (sa, sb) = (w[0].0 + f * da, w[0].1 + f * db);
                let width = self.a.at(sa).distance(self.b.at(sb));
                let moved = (sb + width * tan).clamp(0.0, lb);
                let last = rungs[rungs.len() - 1];
                if sa > last.0 + 1e-6 && moved > last.1 + 1e-6 && sa < la - 1e-6 && moved < lb - 1e-6 {
                    rungs.push((sa, moved));
                }
            }
        }
        rungs.push((la, lb));
        Column {
            a: self.a.clone(),
            b: self.b.clone(),
            rungs,
            even: true,
            across: false,
        }
    }

    /// Mean distance between the rails.
    pub fn mean_width(&self) -> f64 {
        let p = self.pairs(1.0);
        p.iter().map(|(a, b)| a.distance(*b)).sum::<f64>() / p.len() as f64
    }

    /// The point pair at the start of the column.
    pub fn start(&self) -> (Point, Point) {
        (self.a.at(0.0), self.b.at(0.0))
    }

    pub fn end(&self) -> (Point, Point) {
        (self.a.at(self.a.len()), self.b.at(self.b.len()))
    }
}

/// Moves both points of each pair toward each other by `inset` (to the middle if the column is narrower).
pub(crate) fn inset_pairs(pairs: &[(Point, Point)], inset: f64) -> Vec<(Point, Point)> {
    pairs
        .iter()
        .map(|&(a, b)| {
            let w = a.distance(b);
            if w <= 2.0 * inset || w == 0.0 {
                let m = a.midpoint(b);
                (m, m)
            } else {
                let u = (b - a) * (1.0 / w);
                (a + u * inset, b - u * inset)
            }
        })
        .collect()
}

pub(crate) fn walk(points: Vec<Point>) -> Vec<Point> {
    walk_with(points, WALK_LEN_MM)
}

fn walk_with(points: Vec<Point>, stitch_mm: f64) -> Vec<Point> {
    running::running_points(&Polyline { points, closed: false }, stitch_mm)
}

/// The stitch length of an underlay layer: its own, or `standard`.
pub(crate) fn layer_stitch(stitch_mm: f64, standard: f64) -> f64 {
    if stitch_mm > 0.0 { stitch_mm } else { standard }
}

/// The underlay layers that `Auto` selects for a column of this width.
pub fn auto_underlay(mean_width: f64) -> Vec<UnderlayLayer> {
    if mean_width > AUTO_WIDE_MM {
        vec![
            UnderlayLayer::edge_walk(AUTO_INSET_MM),
            UnderlayLayer::Zigzag {
                inset_mm: AUTO_INSET_MM,
                spacing_mm: AUTO_ZIGZAG_SPACING_MM,
            },
        ]
    } else if mean_width >= AUTO_MIN_MM {
        vec![UnderlayLayer::CENTER_WALK]
    } else {
        Vec::new()
    }
}

/// The underlay layers that `Double` selects: two zigzag layers that cross
/// (each goes out and back), or a center walk for narrow columns.
pub fn double_underlay(mean_width: f64) -> Vec<UnderlayLayer> {
    if mean_width >= AUTO_MIN_MM {
        let inset_mm = AUTO_INSET_MM.min(mean_width * 0.25);
        vec![
            UnderlayLayer::Zigzag {
                inset_mm,
                spacing_mm: AUTO_ZIGZAG_SPACING_MM,
            },
            UnderlayLayer::Zigzag {
                inset_mm,
                spacing_mm: HEAVY_ZIGZAG_SPACING_MM,
            },
        ]
    } else {
        vec![UnderlayLayer::CENTER_WALK]
    }
}

/// The underlay layers that `Light` selects: a center walk for wide
/// columns only.
pub fn light_underlay(mean_width: f64) -> Vec<UnderlayLayer> {
    if mean_width > AUTO_WIDE_MM {
        vec![UnderlayLayer::CENTER_WALK]
    } else {
        Vec::new()
    }
}

/// The underlay layers that `Heavy` selects: one layer more than `Auto`,
/// and a denser zigzag.
pub fn heavy_underlay(mean_width: f64) -> Vec<UnderlayLayer> {
    let inset_mm = AUTO_INSET_MM.min(mean_width * 0.25);
    if mean_width > AUTO_WIDE_MM {
        vec![
            UnderlayLayer::CENTER_WALK,
            UnderlayLayer::edge_walk(inset_mm),
            UnderlayLayer::Zigzag {
                inset_mm,
                spacing_mm: HEAVY_ZIGZAG_SPACING_MM,
            },
        ]
    } else if mean_width >= AUTO_MIN_MM {
        vec![
            UnderlayLayer::CENTER_WALK,
            UnderlayLayer::Zigzag {
                inset_mm,
                spacing_mm: HEAVY_ZIGZAG_SPACING_MM,
            },
        ]
    } else {
        vec![UnderlayLayer::CENTER_WALK]
    }
}

/// The underlay layers that `Lace` selects (free-standing lace, P11
/// Milestone 5): the edge walk two times on the same needle points, so its
/// threads lock, and a dense zigzag; a narrow column gets the center walk
/// two times.
pub fn lace_underlay(mean_width: f64) -> Vec<UnderlayLayer> {
    if mean_width >= AUTO_MIN_MM {
        let inset_mm = AUTO_INSET_MM.min(mean_width * 0.25);
        vec![
            UnderlayLayer::edge_walk(inset_mm),
            UnderlayLayer::edge_walk(inset_mm),
            UnderlayLayer::Zigzag {
                inset_mm,
                spacing_mm: HEAVY_ZIGZAG_SPACING_MM,
            },
        ]
    } else {
        vec![UnderlayLayer::CENTER_WALK, UnderlayLayer::CENTER_WALK]
    }
}

/// The underlay layers of the setting `u` for a column of `mean_width`.
pub fn underlay_layers(u: &Underlay, mean_width: f64) -> Vec<UnderlayLayer> {
    match u {
        Underlay::Auto => auto_underlay(mean_width),
        Underlay::Light => light_underlay(mean_width),
        Underlay::Heavy => heavy_underlay(mean_width),
        Underlay::Double => double_underlay(mean_width),
        Underlay::Lace => lace_underlay(mean_width),
        Underlay::None => Vec::new(),
        Underlay::Custom(l) => l.iter().take(UnderlayLayer::MAX_LAYERS).cloned().collect(),
    }
}

/// Needle points of one underlay layer, from the start of the column to the end and back.
fn underlay_layer(col: &Column, layer: &UnderlayLayer) -> Vec<Point> {
    match *layer {
        UnderlayLayer::CenterWalk { stitch_mm } => {
            let mids: Vec<Point> = col.even_pairs(0.5).iter().map(|(a, b)| a.midpoint(*b)).collect();
            let mut pts = walk_with(mids, layer_stitch(stitch_mm, WALK_LEN_MM));
            let back: Vec<Point> = pts.iter().rev().skip(1).copied().collect();
            pts.extend(back);
            pts
        }
        UnderlayLayer::EdgeWalk { inset_mm, stitch_mm } => {
            let len = layer_stitch(stitch_mm, WALK_LEN_MM);
            let pairs = inset_pairs(&col.even_pairs(0.5), inset_mm.max(-MAX_OUTSET_MM));
            let mut pts = walk_with(pairs.iter().map(|p| p.0).collect(), len);
            pts.extend(walk_with(pairs.iter().rev().map(|p| p.1).collect(), len));
            pts
        }
        UnderlayLayer::Zigzag { inset_mm, spacing_mm } => {
            let step = spacing_mm.max(0.2) / 2.0;
            let pairs = inset_pairs(&thin_across(col.even_pairs(step), step), inset_mm.max(-MAX_OUTSET_MM));
            let mut pts: Vec<Point> = pairs
                .iter()
                .enumerate()
                .map(|(j, (a, b))| if j.is_multiple_of(2) { *a } else { *b })
                .collect();
            // Back with the other phase, so the two passes cross.
            pts.extend(
                pairs
                    .iter()
                    .rev()
                    .enumerate()
                    .map(|(j, (a, b))| if (j + pairs.len()).is_multiple_of(2) { *a } else { *b }),
            );
            pts
        }
        // A tatami underlay is for fills.
        UnderlayLayer::Tatami { .. } => Vec::new(),
    }
}

/// The sine of the largest angle between a stitch and a side of the column
/// at which the stitch runs almost along the side (25°).
const ALONG_SIDE_SIN: f64 = 0.4226;
/// The pairs of a column, made `step` apart, without those that the
/// stitches do not need (ADR 0180): where the stitches run almost along
/// the column, pairs that are one step apart along the middle are much
/// closer across the stitches, and the thread builds up. A pair is left
/// out when the pair after it is not farther across the stitches from the
/// last pair that stays than the step of the pairs there (the distance of
/// the middles of the pair and the pair after it, not more than `step`:
/// the spacing effects make pairs closer, and the pairs of a column fill
/// are `step` apart across the stitches already). So the pairs that stay
/// are not farther apart across the stitches than one step. The distance
/// of two pairs across the stitches is the larger of the distances from
/// the middle of each to the line of the other. Where the pairs are more
/// than half a step apart across the stitches (all columns with stitches
/// across them), no pair is left out. Where a stitch runs almost along a
/// side of the column ([`ALONG_SIDE_SIN`]: the cap of a wide column end
/// that the tuning took to a corner, a column slanted more than 65° from
/// square), the pair that stays is the pair nearer to one step from the
/// last pair that stays, less what the pairs before went past one step
/// (ADR 0181): pairs that are half a step apart across the stitches there
/// stay one step apart, and pairs that are closer stay one step apart on
/// average (the audit of 2026-11-26: with the first pair past 1.5 steps,
/// such a column sewed up to 1.5 times lighter than its spacing). A column whose stitches meet both sides at 25° or more (also
/// one slanted 60° from square all along) keeps its pairs. The first and
/// the last pair stay.
pub(crate) fn thin_across(pairs: Vec<(Point, Point)>, step: f64) -> Vec<(Point, Point)> {
    if pairs.len() < 3 {
        return pairs;
    }
    let mid = |p: &(Point, Point)| p.0.midpoint(p.1);
    let to_line = |p: &(Point, Point), m: Point| match (p.1 - p.0).normalized() {
        Some(u) => u.cross(m - p.0).abs(),
        None => p.0.distance(m),
    };
    let across = |p: &(Point, Point), q: &(Point, Point)| to_line(p, mid(q)).max(to_line(q, mid(p)));
    // The stitch of pair `i` runs almost along a side: the sine of its angle
    // with the side (from the pairs before and after it) is small.
    let along_side = |i: usize| {
        let (p, q, r) = (pairs[i - 1], pairs[i], pairs[i + 1]);
        let Some(u) = (q.1 - q.0).normalized() else {
            return false;
        };
        let sin_to = |d: Point| d.normalized().is_some_and(|d| u.cross(d).abs() < ALONG_SIDE_SIN);
        sin_to(r.0 - p.0) || sin_to(r.1 - p.1)
    };
    let mut out = Vec::with_capacity(pairs.len());
    out.push(pairs[0]);
    // Along the sides: how far the pairs that stay went past whole steps
    // (in steps), so that the next pair makes up for it.
    let mut carry: f64 = 0.0;
    for i in 1..pairs.len() - 1 {
        let (last, pr, next) = (&out[out.len() - 1], &pairs[i], &pairs[i + 1]);
        let unit = mid(pr).distance(mid(next)).min(step);
        let to_next = across(last, next);
        let keep = if along_side(i) && unit > 1e-9 {
            // The pair nearer to the target (one step, less what the pairs
            // before went past it): `next` is farther past the target than
            // `pr` is short of it.
            let target = unit * (1.0 - carry).clamp(0.5, 1.5);
            let to_pr = across(last, pr);
            let keep = to_pr >= target || to_pr + to_next >= 2.0 * target;
            if keep {
                carry += to_pr / unit - 1.0;
            }
            keep
        } else {
            carry = 0.0;
            to_next >= unit
        };
        if keep {
            out.push(*pr);
        }
    }
    out.push(pairs[pairs.len() - 1]);
    out
}

/// Satin top stitching: zigzag through `pairs` (one needle point a pair, sides
/// in turn) from the first pair to the last.
pub(crate) fn satin_top(pairs: &[(Point, Point)], p: &SatinParams) -> Vec<Point> {
    let (jagged_a, jagged_b) = p.jagged_sides();
    let (comp_a, comp_b) = (p.pull_compensation_mm, p.pull_b_mm.unwrap_or(p.pull_compensation_mm));
    let n = pairs.len();
    let short_dist = if p.short_distance_mm > 0.0 {
        p.short_distance_mm.min(MAX_SHORT_DIST_MM)
    } else {
        SHORT_DIST_MM
    };
    let short_inset = if p.short_percent > 0.0 {
        (p.short_percent / 100.0).min(MAX_SHORT_INSET)
    } else {
        SHORT_INSET
    };
    // Needle point on the side of stitch j, before compensation.
    let side = |j: usize| if j.is_multiple_of(2) { pairs[j].0 } else { pairs[j].1 };
    // The stitches on the side of stitch j are crowded: its needle point
    // is nearer than `short_dist` to the line of the pair two before it
    // (on the inside of a tight curve the needle points come close; where
    // the stitches meet the side at a small angle, the lines of the
    // stitches come close; ADR 0180).
    let crowded = |j: usize| {
        let (q, r) = pairs[j - 2];
        let d = match (r - q).normalized() {
            Some(u) => u.cross(side(j) - q).abs(),
            None => side(j).distance(side(j - 2)),
        };
        d < short_dist
    };
    let mut out: Vec<Point> = Vec::with_capacity(n * 2);
    for (j, &(a, b)) in pairs.iter().enumerate() {
        let (this, other) = if j.is_multiple_of(2) { (a, b) } else { (b, a) };
        let w = this.distance(other);
        let mut pt = this;
        if w > 0.0 {
            let u = (this - other) * (1.0 / w);
            let comp = if j.is_multiple_of(2) { comp_a } else { comp_b } + w * p.pull_percent / 100.0;
            pt = this + u * comp;
            // Jagged edge: the needle point moves in at random.
            let jagged = if j.is_multiple_of(2) { jagged_a } else { jagged_b };
            if jagged > 0.0 {
                pt -= u * (jagged.min(w * 0.45) * crate::effects::hash01(JAGGED_SEED, j as u64));
            }
            // Short stitch: every second stitch on a side with crowded stitches.
            if p.short_stitches && j >= 2 && (j / 2) % 2 == 1 && crowded(j) {
                pt = this - u * (short_inset * w);
            }
        }
        // Auto split of a long stitch from the previous needle point (not
        // with auto jump: the stitch stays long).
        if !p.auto_jump
            && let Some(&prev) = out.last()
        {
            let len = prev.distance(pt);
            let split = p.split_mm.max(MIN_SPLIT_MM);
            if len > split {
                let parts = (len / split).ceil() as usize;
                // Fractions measured from the side A end; they move by half
                // a part from one stitch to the next.
                let shift = if j.is_multiple_of(2) { 0.25 } else { -0.25 };
                let (from_a, to_b) = if j.is_multiple_of(2) { (pt, prev) } else { (prev, pt) };
                let mut mid: Vec<Point> = (1..parts)
                    .map(|q| from_a.lerp(to_b, (q as f64 + shift) / parts as f64))
                    .collect();
                if j.is_multiple_of(2) {
                    mid.reverse();
                }
                out.extend(mid);
            }
        }
        out.push(pt);
    }
    out
}

/// All needle points of a satin column: underlay, then top stitching.
/// The column starts at the end nearer to `entry`; if `exit` is set, it
/// starts at the end farther from `exit` instead, so it ends near `exit`.
pub fn satin(g: &SatinGeometry, p: &SatinParams, entry: Point, exit: Option<Point>) -> Option<Vec<Point>> {
    satin_with(g, p, entry, exit, false, &[], &[]).map(|(points, _)| points)
}

/// As [`satin`], also with the number of needle points of the underlay: they
/// come first.
pub(crate) fn satin_marked(
    g: &SatinGeometry,
    p: &SatinParams,
    entry: Point,
    exit: Option<Point>,
) -> Option<(Vec<Point>, usize)> {
    satin_with(g, p, entry, exit, false, &[], &[])
}

/// As [`satin`], for a column of a letter with other parts (`sewn`: the
/// areas of the other satin and fill parts of the letter, each a list of
/// rings). The underlay leaves out the places where another part lies, and
/// [`JOINT_MARGIN_MM`] round them: at a joint of the letter two columns lie
/// on each other, so the fabric has two layers of satin there, and
/// underlay under them only makes the joint stiff (ADR 0163). The underlay
/// goes across such a place with a walk, under the top stitches of the
/// column. `before` are the areas of the parts that sewed before this one:
/// a puff column has no end stitches at an end in one of them, as that
/// part closed the foam there (ADR 0165).
pub(crate) fn satin_on(
    g: &SatinGeometry,
    p: &SatinParams,
    entry: Point,
    exit: Option<Point>,
    sewn: &[Vec<Vec<Point>>],
    before: &[Vec<Vec<Point>>],
) -> Option<(Vec<Point>, usize)> {
    satin_with(g, p, entry, exit, false, sewn, before)
}

/// `true` if `q` is in one of the areas `parts`, or nearer than
/// [`JOINT_MARGIN_MM`] to one of their rings.
fn in_parts(q: Point, parts: &[Vec<Vec<Point>>]) -> bool {
    let near = |r: &[Point]| (0..r.len()).any(|i| q.distance_to_segment(r[i], r[(i + 1) % r.len()]) < JOINT_MARGIN_MM);
    parts.iter().any(|rings| {
        rings.iter().filter(|r| emb_geom::region::ring_contains(r, q)).count() % 2 == 1 || rings.iter().any(|r| near(r))
    })
}

/// The middle line of a column and the quads between its pairs, for walks
/// that stay in the column, under its top stitches (ADR 0222). It is made
/// once for a column, when a walk needs it.
pub struct Way {
    pairs: Vec<(Point, Point)>,
    /// A ring column (its last pair is its first): a walk goes the short way
    /// round.
    ring: bool,
}

/// The straight line between two points is tested against the quads of the
/// part of the column between them and this many quads before and after it.
const WAY_MARGIN: usize = 4;

impl Way {
    pub fn new(col: &Column) -> Way {
        let pairs = col.pairs(MIDDLE_STEP_MM);
        let ring = pairs.len() > 2
            && pairs
                .first()
                .zip(pairs.last())
                .is_some_and(|(f, l)| f.0.distance(l.0) < 1e-6 && f.1.distance(l.1) < 1e-6);
        Way { pairs, ring }
    }

    fn middle(&self, k: usize) -> Point {
        self.pairs[k].0.midpoint(self.pairs[k].1)
    }

    /// The pairs from `i` to `j`, in order: the short way round a ring (the
    /// audit of 2026-12-14: the seam of a ring is pair 0 and the last pair,
    /// and a walk to it went round the whole ring).
    fn along(&self, i: usize, j: usize) -> Vec<usize> {
        if !self.ring {
            return if i <= j {
                (i..=j).collect()
            } else {
                (j..=i).rev().collect()
            };
        }
        let m = self.pairs.len() - 1;
        let (i, j) = (i % m, j % m);
        let ahead = (j + m - i) % m;
        if ahead <= m - ahead {
            (0..=ahead).map(|k| (i + k) % m).collect()
        } else {
            (0..=m - ahead).map(|k| (i + m - k) % m).collect()
        }
    }

    /// The quads round the pairs `along` (quad `k` is between pair `k` and
    /// pair `k + 1`), with [`WAY_MARGIN`].
    fn quads(&self, along: &[usize]) -> Vec<[Point; 4]> {
        let count = self.pairs.len() - 1;
        let mut ks: Vec<usize> = Vec::new();
        for &k in along {
            for t in 0..=2 * WAY_MARGIN {
                let q = k as isize + t as isize - WAY_MARGIN as isize;
                let q = if self.ring {
                    Some(q.rem_euclid(count as isize) as usize)
                } else {
                    (0..count as isize).contains(&q).then_some(q as usize)
                };
                ks.extend(q);
            }
        }
        ks.sort_unstable();
        ks.dedup();
        ks.into_iter()
            .map(|k| {
                let (a, b) = (self.pairs[k], self.pairs[k + 1]);
                [a.0, b.0, b.1, a.1]
            })
            .collect()
    }

    /// A way from `p` to `q` (points in the column) that stays in the
    /// column: the straight line if it stays in the column, else from `p` to
    /// the middle line, along it, and from it to `q`. On the inside of a
    /// bend, the straight line between two points of the underlay goes out
    /// of the column (the walk across a joint at the stem of an "E" went
    /// over the gaps between its bars).
    pub fn between(&self, p: Point, q: Point) -> Vec<Point> {
        let nearest = |x: Point| {
            (0..self.pairs.len())
                .min_by(|&i, &j| self.middle(i).distance(x).total_cmp(&self.middle(j).distance(x)))
                .unwrap_or(0)
        };
        let along = self.along(nearest(p), nearest(q));
        let quads = self.quads(&along);
        let in_column = |x: Point| quads.iter().any(|r| emb_geom::region::ring_contains(r, x));
        let n = (p.distance(q) / MIDDLE_STEP_MM).ceil().max(1.0) as usize;
        if (1..n).all(|k| in_column(p.lerp(q, k as f64 / n as f64))) {
            return vec![p, q];
        }
        // The points of the middle line, with none nearer than half a step
        // to the point before it or to `q`: the turns of a walk are needle
        // points, so a walk that starts on the middle line (after a center
        // walk) must not make a stitch of almost no length there.
        let near = MIDDLE_STEP_MM / 2.0;
        let mut out = vec![p];
        for m in along.iter().map(|&k| self.middle(k)) {
            if out.last().is_some_and(|l| l.distance(m) >= near) && m.distance(q) >= near {
                out.push(m);
            }
        }
        out.push(q);
        out
    }
}

/// A walk from the last point of `out` to `to` where the step is longer
/// than a walk stitch (an underlay with its ends left out), so no long
/// stitch goes there. It stays in the column ([`Way::between`], made by
/// `way`).
fn walk_to<'w>(out: &mut Vec<Point>, to: Option<&Point>, way: impl FnOnce() -> &'w Way) {
    if let (Some(&from), Some(&to)) = (out.last(), to)
        && from.distance(to) > WALK_LEN_MM
    {
        out.extend(walk(way().between(from, to)).into_iter().skip(1));
        out.pop();
    }
}

/// The points of an underlay with the points in `sewn` left out: the
/// points before and after such a place are joined by a walk in the column
/// ([`Way::between`], made by `way`).
fn underlay_off<'w>(points: Vec<Point>, sewn: &[Vec<Vec<Point>>], way: impl Fn() -> &'w Way) -> Vec<Point> {
    let inside = |q: Point| in_parts(q, sewn);
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    let mut skipped = false;
    for q in points {
        if inside(q) {
            skipped = true;
            continue;
        }
        if skipped && let Some(&last) = out.last() {
            out.extend(walk(way().between(last, q)).into_iter().skip(1));
        } else {
            out.push(q);
        }
        skipped = false;
    }
    out
}

/// As [`satin`]. With `across`, the spacing is measured across the
/// stitches over the whole column (see `Column::across`); the rungs must
/// be parallel and dense (a section of a column fill).
pub(crate) fn satin_with(
    g: &SatinGeometry,
    p: &SatinParams,
    entry: Point,
    exit: Option<Point>,
    across: bool,
    sewn: &[Vec<Vec<Point>>],
    before: &[Vec<Vec<Point>>],
) -> Option<(Vec<Point>, usize)> {
    let mut col = Column::new(g)?;
    let (s, e) = (col.start(), col.end());
    let (ms, me) = (s.0.midpoint(s.1), e.0.midpoint(e.1));
    // A ring starts and ends at one place: rounding does not choose its way.
    let ring = s.0.distance(e.0) < 1e-6 && s.1.distance(e.1) < 1e-6;
    let reverse = match exit {
        _ if ring => false,
        Some(x) => x.distance(ms) < x.distance(me),
        None => entry.distance(me) < entry.distance(ms),
    };
    if reverse {
        let reversed = SatinGeometry {
            rail_a: reverse_path(&g.rail_a),
            rail_b: reverse_path(&g.rail_b),
            rungs: g.rungs.clone(),
        };
        col = Column::new(&reversed)?;
    }
    if p.liquid {
        col.make_liquid();
    }
    if across {
        col.even = true;
        col.across = true;
    }
    // A band of the width (P22 Milestone 4): its top stitches sew only the
    // band, and the first band sews the underlay of the whole column.
    let band = p.active_band();
    let layers = match band {
        Some(b) if !b.sews_underlay() => Vec::new(),
        _ => underlay_layers(&p.underlay, col.mean_width()),
    };
    let mut out: Vec<Point> = Vec::new();
    // The walks in the column (ADR 0222): made when a walk needs them.
    let way_cell = std::cell::OnceCell::new();
    let way = || way_cell.get_or_init(|| Way::new(&col));
    for layer in &layers {
        // Puff: no rows across the column, they press the foam flat.
        if p.puff && !matches!(layer, UnderlayLayer::CenterWalk { .. } | UnderlayLayer::EdgeWalk { .. }) {
            continue;
        }
        let points = underlay_layer(&col, layer);
        let points = if sewn.is_empty() {
            points
        } else {
            // The needle comes to the start of the column: from there a
            // walk goes to the first point that the underlay keeps.
            if out.is_empty()
                && let Some(&start) = points.first()
            {
                out.push(start);
            }
            underlay_off(points, sewn, way)
        };
        walk_to(&mut out, points.first(), way);
        out.extend(points);
    }
    // The needle points of the underlay, with no doubles (as at the end).
    let under = out.windows(2).filter(|w| w[0] != w[1]).count() + usize::from(!out.is_empty());
    // Puff: no end stitches at an end that a part sewn before covers.
    let capped = |end: (Point, Point)| !in_parts(end.0.midpoint(end.1), before);
    if p.puff && capped(col.start()) {
        out.extend(puff_cap(&col, true));
    }
    // The accordion profile goes from the start of the column as drawn, also
    // when the column is sewn from its end.
    let shared;
    let p = match (&p.share, reverse) {
        (Some(s), true) => {
            shared = SatinParams {
                share: Some(Box::new(s.from_the_end())),
                ..p.clone()
            };
            &shared
        }
        _ => p,
    };
    let mirrored;
    let p = match (&p.accordion, reverse) {
        (Some(a), true) => {
            let mut points: Vec<(f64, f64)> = a.points.iter().map(|&(t, f)| (1.0 - t, f)).collect();
            points.reverse();
            mirrored = SatinParams {
                accordion: Some(emb_model::Accordion { points }),
                ..p.clone()
            };
            &mirrored
        }
        _ => p,
    };
    // The band and its pull compensation: only out at the sides of the
    // column (the first band at rail A, the last at rail B).
    let banded;
    let (band_col, p) = match band {
        Some(b) => {
            let geometry = if reverse {
                SatinGeometry {
                    rail_a: reverse_path(&g.rail_a),
                    rail_b: reverse_path(&g.rail_b),
                    rungs: g.rungs.clone(),
                }
            } else {
                g.clone()
            };
            banded = p.banded(&b);
            (geometry.band(&b).and_then(|g| Column::new(&g)), &banded)
        }
        None => (None, p),
    };
    let top_col = band_col.as_ref().unwrap_or(&col);
    let leaned;
    let top_col = if p.lean_deg.abs() > 1e-9 {
        // The lean is of the column as drawn: a column sewn from its end
        // leans the same way on the fabric (its bands meet, ADR 0171).
        leaned = top_col.leaned(if reverse { -p.lean_deg } else { p.lean_deg });
        &leaned
    } else {
        top_col
    };
    let top = crate::column::top(top_col, p);
    let top = if p.pattern.takes_stamps() && !p.stamps.is_empty() {
        crate::stamps::pressed(&top, &p.stamps)
    } else {
        top
    };
    // An underlay with its ends left out (on another part of a letter)
    // ends away from the start of the top stitches: a walk goes there.
    walk_to(&mut out, top.first(), way);
    // Omit last stitch: the column ends on the rail before the last one.
    let keep = if p.omit_last && p.pattern.is_satin() && top.len() > 3 {
        top.len() - 1
    } else {
        top.len()
    };
    if p.repeats > 1 {
        // Each top stitch sews again on the same needle points.
        out.extend(running::bean(&top[..keep], p.repeats));
    } else {
        out.extend(&top[..keep]);
    }
    if p.puff && capped(col.end()) {
        out.extend(puff_cap(&col, false));
    }
    out.dedup();
    Some((out, under))
}

/// How far puff end stitches go into the column, and past its end, in mm.
const PUFF_CAP_IN_MM: f64 = 1.2;
const PUFF_CAP_OUT_MM: f64 = 0.4;
/// The spacing of the puff end stitches across the column, in mm.
const PUFF_CAP_SPACING_MM: f64 = 0.3;

/// Puff end stitches at the start (or the end) of the column: stitches
/// along the column over its end, one spacing apart across it, so the
/// needle cuts the foam at the end and the end is closed.
fn puff_cap(col: &Column, start: bool) -> Vec<Point> {
    let pairs = col.pairs(0.5);
    if pairs.len() < 2 {
        return Vec::new();
    }
    // A ring (a closed column) has no ends.
    let (first, last) = (pairs[0], pairs[pairs.len() - 1]);
    if first.0.distance(last.0) < 0.5 && first.1.distance(last.1) < 0.5 {
        return Vec::new();
    }
    let (end, next) = if start {
        (pairs[0], pairs[1])
    } else {
        (pairs[pairs.len() - 1], pairs[pairs.len() - 2])
    };
    let mid = end.0.midpoint(end.1);
    let Some(inward) = (next.0.midpoint(next.1) - mid).normalized() else {
        return Vec::new();
    };
    let width = end.0.distance(end.1);
    let n = ((width / PUFF_CAP_SPACING_MM).ceil() as usize).max(2);
    // The end stitches go across from rail A to rail B, so the top stitching
    // (which starts at rail A) follows from the start cap.
    let (a, b) = if start { (end.1, end.0) } else { (end.0, end.1) };
    (0..=n)
        .map(|i| {
            let on = a.lerp(b, i as f64 / n as f64);
            if i % 2 == 0 {
                on + inward * PUFF_CAP_IN_MM
            } else {
                on - inward * PUFF_CAP_OUT_MM
            }
        })
        .collect()
}

/// `true` if two pairs across a column cross each other (not two pairs with
/// one point on a side: a pivot). The letter score, the letter fault bench,
/// the choice of a split and the untangled rungs use this one test.
pub fn pairs_cross(a: (Point, Point), b: (Point, Point)) -> bool {
    Point::crossing(a.0, a.1, b.0, b.1)
        .is_some_and(|(u, v)| (1e-3..=1.0 - 1e-3).contains(&u) && (1e-3..=1.0 - 1e-3).contains(&v))
}

/// The path from its end to its start, flattened.
fn reverse_path(path: &Path) -> Path {
    let mut pts: Vec<Point> = Vec::new();
    for l in path.flatten(FLATTEN_TOL_MM) {
        let start = l.points.first().copied().filter(|_| l.closed);
        pts.extend(l.points);
        // A closed rail also has its closing side (the review of 2026-12-21).
        pts.extend(start.filter(|s| pts.last() != Some(s)));
    }
    pts.reverse();
    let mut it = pts.into_iter();
    let Some(first) = it.next() else { return Path::new() };
    it.fold(Path::new().move_to(first), |p, q| p.line_to(q))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step that is not more than 0 (lettering with such a height) gives
    /// a limited number of pairs (the audit of P21: a step of 0 asked for a
    /// pair at each billionth of a mm, more memory than a computer has).
    #[test]
    fn untangled_rungs_with_a_step_of_0_are_limited() {
        let line = |pts: &[(f64, f64)]| {
            let mut p = emb_geom::Path::new().move_to(Point::new(pts[0].0, pts[0].1));
            for &(x, y) in &pts[1..] {
                p = p.line_to(Point::new(x, y));
            }
            p
        };
        let g = SatinGeometry {
            rail_a: line(&[(0.0, 0.0), (10.0, 0.0)]),
            rail_b: line(&[(0.0, 2.0), (6.0, 2.0), (4.0, 3.0), (10.0, 3.0)]),
            rungs: Vec::new(),
        };
        let c = Column::new(&g).unwrap();
        for step in [0.0, -0.2, 1e-12, f64::NAN] {
            let rungs = c.untangled_rungs(step).expect("pairs that cross");
            assert!(
                rungs.len() <= UNTANGLE_MAX_PAIRS as usize + 2,
                "{step}: {}",
                rungs.len()
            );
        }
    }

    /// A straight column 1.32 mm long with 42 rungs (the middle bar of a
    /// small E, cut back at its joint: ADR 0219). The top stitches have the
    /// spacing of the setting, not a needle point at each rung.
    #[test]
    fn rungs_closer_than_the_stitches_do_not_make_the_column_dense() {
        let line = |a: (f64, f64), b: (f64, f64)| {
            emb_geom::Path::new()
                .move_to(Point::new(a.0, a.1))
                .line_to(Point::new(b.0, b.1))
        };
        let x = |i: usize| 1.32 * (i + 1) as f64 / 43.0;
        let g = SatinGeometry {
            rail_a: line((0.0, 0.0), (1.32, 0.0)),
            rail_b: line((0.0, 1.08), (1.32, 1.08)),
            rungs: (0..42)
                .map(|i| (Point::new(x(i), 0.0), Point::new(x(i), 1.08)))
                .collect(),
        };
        let col = Column::new(&g).unwrap();
        assert_eq!(col.pairs(0.2).len(), 44, "a pair at each rung (a measure)");
        let sewn = col.sewn_pairs(0.2);
        assert_eq!(sewn.len(), 8, "{sewn:?}");
        let p = SatinParams {
            short_stitches: false,
            ..SatinParams::default()
        };
        let top = crate::column::top(&col, &p);
        let side: Vec<f64> = top.iter().filter(|q| q.y < 0.5).map(|q| q.x).collect();
        for w in side.windows(2) {
            let d = (w[1] - w[0]).abs();
            assert!(d > 0.3 && d < 0.5, "needle points {d:.3} apart: {side:?}");
        }
    }

    /// Rungs farther apart than the stitches: the sewn pairs are the pairs
    /// of before, with a needle point at each rung. Where rungs come close
    /// at a pivot (one side stays), the pairs of the part keep its point,
    /// at the stitch spacing (the audit of 2026-12-14: a fan of pivots had
    /// a pair at each rung, 0.06 mm apart on the outside).
    #[test]
    fn rungs_far_apart_and_pivots_keep_their_needle_points() {
        let line = |pts: &[(f64, f64)]| {
            let mut p = emb_geom::Path::new().move_to(Point::new(pts[0].0, pts[0].1));
            for &(x, y) in &pts[1..] {
                p = p.line_to(Point::new(x, y));
            }
            p
        };
        let g = SatinGeometry {
            rail_a: line(&[(0.0, 0.0), (10.0, 0.0)]),
            rail_b: line(&[(0.0, 2.0), (10.0, 2.0)]),
            rungs: [2.0, 4.5, 7.0]
                .iter()
                .map(|&x| (Point::new(x, 0.0), Point::new(x + 0.3, 2.0)))
                .collect(),
        };
        let col = Column::new(&g).unwrap();
        let (sewn, before) = (col.sewn_pairs(0.2), col.pairs(0.2));
        assert_eq!(sewn.len(), before.len());
        for (p, q) in sewn.iter().zip(&before) {
            assert!(p.0.distance(q.0) < 1e-9 && p.1.distance(q.1) < 1e-9);
        }
        // Rail A stays at (5, 0) for thirty rungs close together, and rail
        // B goes on 0.04 mm at each (a fan at a corner).
        let g = SatinGeometry {
            rail_a: line(&[(0.0, 0.0), (10.0, 0.0)]),
            rail_b: line(&[(0.0, 2.0), (10.0, 2.0)]),
            rungs: (0..30)
                .map(|i| {
                    (
                        Point::new(5.0 + 1e-3 * i as f64, 0.0),
                        Point::new(4.0 + 0.04 * i as f64, 2.0),
                    )
                })
                .collect(),
        };
        let col = Column::new(&g).unwrap();
        let sewn = col.sewn_pairs(0.2);
        let in_fan = |p: &&(Point, Point)| p.1.x > 4.05 && p.1.x < 5.1;
        // The needle points are about one step apart on the middle line,
        // not 0.02 mm.
        let fan = sewn.iter().filter(in_fan).count();
        assert!((1..=3).contains(&fan), "{fan}: {sewn:?}");
        assert!(col.pairs(0.2).iter().filter(in_fan).count() > 10);
        assert!(sewn.iter().filter(in_fan).all(|p| (p.0.x - 5.0).abs() < 0.05));
        assert_eq!(sewn.windows(2).filter(|w| pairs_cross(w[0], w[1])).count(), 0);
    }

    /// The audit of 2026-12-14: the sewn pairs cross no more than the pairs
    /// of the column (the measure of the score, the split and the letter
    /// faults), also with the many close rungs of untangled columns.
    #[test]
    fn sewn_pairs_cross_no_more_than_the_pairs() {
        fn random(seed: &mut u64) -> f64 {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            (*seed >> 11) as f64 / (1u64 << 53) as f64
        }
        let rail = |y: f64, seed: &mut u64| {
            let mut x = 0.0;
            let mut p = Path::new().move_to(Point::new(0.0, y));
            for _ in 0..6 {
                x += random(seed) * 3.0 - 0.8;
                p = p.line_to(Point::new(x, y + random(seed) - 0.5));
            }
            p
        };
        let crossings = |p: &[(Point, Point)]| p.windows(2).filter(|w| pairs_cross(w[0], w[1])).count();
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut untangled = 0;
        for _ in 0..400 {
            let mut g = SatinGeometry {
                rail_a: rail(0.0, &mut seed),
                rail_b: rail(2.0, &mut seed),
                rungs: Vec::new(),
            };
            let Some(col) = Column::new(&g) else { continue };
            let Some(rungs) = col.untangled_rungs(0.2) else {
                continue;
            };
            g.rungs = rungs;
            let Some(col) = Column::new(&g) else { continue };
            untangled += 1;
            for step in [0.2, 0.3, 0.5] {
                let (sewn, pairs) = (col.sewn_pairs(step), col.pairs(step));
                assert!(crossings(&sewn) <= crossings(&pairs), "{g:?} at {step}");
            }
        }
        assert!(untangled > 50, "{untangled}");
    }

    /// A rail that goes back for a bit (the inside of a fast turn): pairs
    /// across the column cross; with the untangled rungs, none does, and
    /// the column still goes from end to end.
    #[test]
    fn untangled_rungs_have_no_crossing_pairs() {
        let line = |pts: &[(f64, f64)]| {
            let mut p = emb_geom::Path::new().move_to(Point::new(pts[0].0, pts[0].1));
            for &(x, y) in &pts[1..] {
                p = p.line_to(Point::new(x, y));
            }
            p
        };
        let crossings = |c: &Column| {
            let pairs = c.pairs(0.2);
            let sewn = c.sewn_pairs(0.2);
            pairs.windows(2).filter(|w| pairs_cross(w[0], w[1])).count()
                + sewn.windows(2).filter(|w| pairs_cross(w[0], w[1])).count()
        };
        let mut g = SatinGeometry {
            rail_a: line(&[(0.0, 0.0), (10.0, 0.0)]),
            rail_b: line(&[(0.0, 2.0), (6.0, 2.0), (4.0, 3.0), (10.0, 3.0)]),
            rungs: Vec::new(),
        };
        let before = Column::new(&g).unwrap();
        assert!(crossings(&before) > 0);
        g.rungs = before.untangled_rungs(0.2).expect("rungs");
        let after = Column::new(&g).unwrap();
        assert_eq!(crossings(&after), 0);
        let pairs = after.pairs(0.2);
        assert!(pairs[0].0.distance(Point::new(0.0, 0.0)) < 1e-9);
        assert!(pairs[pairs.len() - 1].1.distance(Point::new(10.0, 3.0)) < 1e-9);
        // A column with no crossing pairs keeps its rungs.
        let plain = SatinGeometry {
            rail_a: line(&[(0.0, 0.0), (10.0, 0.0)]),
            rail_b: line(&[(0.0, 2.0), (10.0, 2.0)]),
            rungs: Vec::new(),
        };
        assert!(Column::new(&plain).unwrap().untangled_rungs(0.2).is_none());
    }

    fn straight(w: f64, l: f64) -> SatinGeometry {
        SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(l, 0.0)),
            rail_b: Path::new().move_to(Point::new(0.0, w)).line_to(Point::new(l, w)),
            rungs: Vec::new(),
        }
    }

    fn plain(spacing: f64) -> SatinParams {
        SatinParams {
            spacing_mm: spacing,
            pull_compensation_mm: 0.0,
            short_stitches: false,
            underlay: Underlay::None,
            split_mm: emb_model::object::SATIN_SPLIT_MM,
            ..SatinParams::default()
        }
    }

    /// The exit test of the lean (P22 Milestone 4): the top stitches of a
    /// straight column lean by the angle (their mean, away from the ends),
    /// no needle point goes out of the column, and no two pairs across it
    /// cross. The underlay does not lean.
    #[test]
    fn the_top_stitches_lean_by_the_angle() {
        let g = straight(4.0, 30.0);
        for lean in [-15.0_f64, 0.0, 8.0, 15.0] {
            let p = SatinParams {
                lean_deg: lean,
                ..plain(0.4)
            };
            let pts = satin(&g, &p, Point::ZERO, None).unwrap();
            assert!(
                pts.iter()
                    .all(|q| q.y > -1e-6 && q.y < 4.0 + 1e-6 && q.x > -1e-6 && q.x < 30.0 + 1e-6),
                "a needle point out of the column at {lean}°"
            );
            // The stitches across the column, away from the ends: their
            // mean slant (from rail A to rail B) is the lean.
            let mut angles = Vec::new();
            for w in pts.windows(2) {
                let (a, b) = if w[0].y < w[1].y { (w[0], w[1]) } else { (w[1], w[0]) };
                if (b.y - a.y) > 3.9 && a.x > 6.0 && a.x < 24.0 {
                    angles.push(emb_geom::math::atan2(b.x - a.x, b.y - a.y).to_degrees());
                }
            }
            let mean = angles.iter().sum::<f64>() / angles.len() as f64;
            assert!((mean - lean).abs() <= 1.0, "{lean}°: mean {mean}°");
            // Pairs: each stitch from rail A to rail B and the next one.
            let pairs: Vec<(Point, Point)> = pts
                .windows(2)
                .filter(|w| w[0].y < 0.1 && w[1].y > 3.9)
                .map(|w| (w[0], w[1]))
                .collect();
            assert!(
                pairs.windows(2).all(|w| !pairs_cross(w[0], w[1])),
                "pairs cross at {lean}°"
            );
        }
        // The needle comes from the other end, or the column is drawn from
        // its other end: the same lean on the fabric.
        let slant = |g: &SatinGeometry, lean: f64, entry: f64| {
            let p = SatinParams {
                lean_deg: lean,
                ..plain(0.4)
            };
            let pts = satin(g, &p, Point::new(entry, 2.0), None).unwrap();
            let (mut sum, mut n) = (0.0, 0.0);
            for w in pts.windows(2) {
                let (a, b) = if w[0].y < w[1].y { (w[0], w[1]) } else { (w[1], w[0]) };
                if (b.y - a.y) > 3.9 && a.x > 6.0 && a.x < 24.0 {
                    sum += b.x - a.x;
                    n += 1.0;
                }
            }
            sum / n
        };
        let reversed = SatinGeometry {
            rail_a: g.rail_a.reversed(),
            rail_b: g.rail_b.reversed(),
            rungs: g.rungs.clone(),
        };
        let want = slant(&g, 15.0, 0.0);
        assert!(want > 0.8);
        for got in [
            slant(&g, 15.0, 30.0),
            slant(&reversed, -15.0, 0.0),
            slant(&reversed, -15.0, 30.0),
        ] {
            assert!((got - want).abs() < 0.1, "{got} and {want}");
        }
        // The underlay stays square: a zigzag underlay is the same with a lean.
        let under = |lean: f64| {
            let p = SatinParams {
                lean_deg: lean,
                underlay: Underlay::Custom(vec![UnderlayLayer::Zigzag {
                    inset_mm: 0.4,
                    spacing_mm: 2.0,
                }]),
                ..plain(0.4)
            };
            let all = satin(&g, &p, Point::ZERO, None).unwrap();
            let top = satin(
                &g,
                &SatinParams {
                    underlay: Underlay::None,
                    ..p
                },
                Point::ZERO,
                None,
            )
            .unwrap();
            all[..all.len() - top.len()].to_vec()
        };
        assert_eq!(under(0.0), under(12.0));
    }

    /// Bands of threads (P22 Milestone 4): three bands with no overlap
    /// cover the column with no gap wider than 0.1 mm; with an overlap,
    /// two layers only in the overlap; only the first band has underlay.
    #[test]
    fn bands_cover_the_column() {
        let g = straight(6.0, 20.0);
        let with = |index: u32, overlap: f64, underlay: Underlay| {
            let p = SatinParams {
                band: Some(emb_model::ColumnBand {
                    index,
                    count: 3,
                    overlap_mm: overlap,
                }),
                pull_compensation_mm: 0.3,
                underlay,
                ..plain(0.4)
            };
            satin(&g, &p, Point::ZERO, None).unwrap()
        };
        let band = |index: u32, overlap: f64| with(index, overlap, Underlay::None);
        let range = |pts: &[Point]| {
            let inner: Vec<f64> = pts.iter().filter(|q| q.x > 2.0 && q.x < 18.0).map(|q| q.y).collect();
            (
                inner.iter().copied().fold(f64::INFINITY, f64::min),
                inner.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let r: Vec<(f64, f64)> = (0..3).map(|k| range(&band(k, 0.0))).collect();
        // The outer sides keep the pull compensation; the inner sides meet.
        assert!((r[0].0 + 0.3).abs() < 0.05 && (r[2].1 - 6.3).abs() < 0.05, "{r:?}");
        assert!(
            (r[0].1 - r[1].0).abs() <= 0.1 && (r[1].1 - r[2].0).abs() <= 0.1,
            "{r:?}"
        );
        // The second and third bands have no underlay, the first band sews
        // the underlay of the whole column.
        assert_eq!(with(1, 0.0, Underlay::Auto), band(1, 0.0));
        assert_eq!(with(2, 0.0, Underlay::Auto), band(2, 0.0));
        assert!(with(0, 0.0, Underlay::Auto).iter().any(|q| q.y > 2.5 && q.y < 5.5));
        // With an overlap of 0.6 mm, the bands go 0.3 mm into each other.
        let o: Vec<(f64, f64)> = (0..3).map(|k| range(&band(k, 0.6))).collect();
        assert!((o[0].1 - 2.3).abs() < 0.05 && (o[1].0 - 1.7).abs() < 0.05, "{o:?}");
        assert!((o[1].1 - 4.3).abs() < 0.05 && (o[2].0 - 3.7).abs() < 0.05, "{o:?}");
    }

    /// A straight column 20 mm long and 4 mm wide, with the rungs of
    /// `extra` (pairs across it) and its two ends.
    fn ruled(rungs: Vec<(Point, Point)>) -> SatinGeometry {
        SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(20.0, 0.0)),
            rail_b: Path::new().move_to(Point::new(0.0, 4.0)).line_to(Point::new(20.0, 4.0)),
            rungs,
        }
    }

    /// The underlay goes at even steps along the column, not at each rung:
    /// many rungs close together (a column that pivots) do not crowd it
    /// (ADR 0163). The top stitches still have a needle point at each rung.
    #[test]
    fn the_underlay_does_not_crowd_at_close_rungs() {
        let zigzag = SatinParams {
            underlay: Underlay::Custom(vec![UnderlayLayer::Zigzag {
                inset_mm: 0.4,
                spacing_mm: 2.0,
            }]),
            ..plain(0.4)
        };
        let none = plain(0.4);
        let count = |g: &SatinGeometry, p: &SatinParams| satin(g, p, Point::ZERO, None).unwrap().len();
        // 40 rungs in the first 2 mm of the column.
        let close: Vec<(Point, Point)> = (1..=40)
            .map(|i| {
                let x = 0.05 * f64::from(i);
                (Point::new(x, 0.0), Point::new(x, 4.0))
            })
            .collect();
        let (plain_g, ruled) = (ruled(Vec::new()), ruled(close));
        let underlay = |g: &SatinGeometry| count(g, &zigzag) - count(g, &none);
        assert_eq!(
            underlay(&ruled),
            underlay(&plain_g),
            "the same underlay with close rungs"
        );
        // Rungs closer than the stitches are not each a needle point of the
        // top stitches (ADR 0219; ADR 0163 kept them).
        assert_eq!(
            count(&ruled, &none),
            count(&plain_g, &none),
            "the top stitches have their spacing"
        );
    }

    /// ADR 0222: the walk across a part of a letter stays in the column.
    /// A column round three sides (as the "C" of an "E": the top bar, the
    /// stem and the bottom bar, with round inside corners) with a bar on
    /// the inside of its stem: the edge walk is left out at the bar and goes
    /// round the corners in the column. A straight walk went over the gaps
    /// between the bars.
    #[test]
    fn the_walk_across_a_joint_stays_in_the_column() {
        let path = |pts: &[(f64, f64)]| {
            let mut p = Path::new().move_to(Point::new(pts[0].0, pts[0].1));
            for &(x, y) in &pts[1..] {
                p = p.line_to(Point::new(x, y));
            }
            p
        };
        let g = SatinGeometry {
            rail_a: path(&[(10.0, 0.0), (0.0, 0.0), (0.0, 7.0), (10.0, 7.0)]),
            rail_b: path(&[(10.0, 2.0), (3.0, 2.0), (2.0, 3.0), (2.0, 4.0), (3.0, 5.0), (10.0, 5.0)]),
            rungs: vec![
                (Point::new(0.0, 0.0), Point::new(2.5, 2.5)),
                (Point::new(0.0, 7.0), Point::new(2.5, 4.5)),
            ],
        };
        let p = SatinParams {
            underlay: Underlay::Custom(vec![UnderlayLayer::edge_walk(0.4)]),
            ..plain(0.4)
        };
        // The bar: from the inside of the stem to the right, with gaps of
        // 1 mm over and under it (the whole inside of the stem is in the
        // joint margin).
        let bar = vec![vec![
            Point::new(1.5, 3.0),
            Point::new(9.0, 3.0),
            Point::new(9.0, 4.0),
            Point::new(1.5, 4.0),
        ]];
        let col = Column::new(&g).unwrap();
        let under = |pts: Vec<Point>| -> Vec<Point> {
            let top = satin(&g, &plain(0.4), Point::new(10.0, 0.0), None).unwrap().len();
            pts[..pts.len() - top].to_vec()
        };
        let on = under(
            satin_on(&g, &p, Point::new(10.0, 0.0), None, std::slice::from_ref(&bar), &[])
                .unwrap()
                .0,
        );
        // The underlay is left out on the bar.
        assert!(
            on.iter().all(|&q| !emb_geom::region::ring_contains(&bar[0], q)),
            "{on:?}"
        );
        // Each stitch of the underlay is in the column (the area to 0.1 mm
        // past its ends: the edge walk turns there): not over the gaps
        // between the bars, nor over the bar.
        let area: Vec<Point> = [
            (10.1, 0.0),
            (0.0, 0.0),
            (0.0, 7.0),
            (10.1, 7.0),
            (10.1, 5.0),
            (3.0, 5.0),
            (2.0, 4.0),
            (2.0, 3.0),
            (3.0, 2.0),
            (10.1, 2.0),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        for w in on.windows(2) {
            for k in 1..10 {
                let x = w[0].lerp(w[1], k as f64 / 10.0);
                assert!(
                    emb_geom::region::ring_contains(&area, x),
                    "a stitch out of the column: {:?} -> {:?}",
                    w[0],
                    w[1]
                );
            }
        }
        // A straight line in the column stays straight.
        assert_eq!(col.way_in(Point::new(1.0, 1.0), Point::new(1.0, 6.0)).len(), 2);
        assert!(col.way_in(Point::new(3.0, 1.6), Point::new(3.0, 5.4)).len() > 2);
    }

    /// The audit of 2026-12-14: on a ring column (an "O"), a walk to the
    /// seam (pair 0 and the last pair) goes the short way, not round the
    /// whole ring.
    #[test]
    fn a_walk_on_a_ring_goes_the_short_way() {
        let circle = |r: f64| {
            let pts: Vec<Point> = (0..64)
                .map(|k| {
                    let t = k as f64 / 64.0 * std::f64::consts::TAU;
                    Point::new(r * emb_geom::math::cos(t), r * emb_geom::math::sin(t))
                })
                .collect();
            Path::polygon(&pts)
        };
        let g = SatinGeometry {
            rail_a: circle(5.0),
            rail_b: circle(4.0),
            rungs: Vec::new(),
        };
        let col = Column::new(&g).unwrap();
        let at = |deg: f64| {
            let t = deg.to_radians();
            Point::new(4.4 * emb_geom::math::cos(t), 4.4 * emb_geom::math::sin(t))
        };
        let length = |w: &[Point]| w.windows(2).map(|x| x[0].distance(x[1])).sum::<f64>();
        for (from, to) in [(-60.0, 0.0), (0.0, -60.0), (60.0, 0.0), (0.0, 60.0)] {
            let w = col.way_in(at(from), at(to));
            assert!(w.len() > 2, "the straight line leaves the column");
            assert!(length(&w) < 8.0, "{from} to {to}: {:.2} mm", length(&w));
        }
    }

    /// The audit of 2026-12-14: the walk from the start of a column that lies
    /// in another part to the first point that the underlay keeps stays in
    /// the column too (an L that starts in the other part, on its stem).
    #[test]
    fn the_walk_from_the_start_stays_in_the_column() {
        let path = |pts: &[(f64, f64)]| {
            let mut p = Path::new().move_to(Point::new(pts[0].0, pts[0].1));
            for &(x, y) in &pts[1..] {
                p = p.line_to(Point::new(x, y));
            }
            p
        };
        let g = SatinGeometry {
            rail_a: path(&[(2.0, 8.0), (2.0, 2.0), (10.0, 2.0)]),
            rail_b: path(&[(0.0, 8.0), (0.0, 0.0), (10.0, 0.0)]),
            rungs: vec![(Point::new(2.0, 2.0), Point::new(0.0, 0.0))],
        };
        let p = SatinParams {
            underlay: Underlay::Custom(vec![UnderlayLayer::edge_walk(0.4)]),
            ..plain(0.4)
        };
        let part = vec![vec![
            Point::new(-0.5, 2.5),
            Point::new(2.5, 2.5),
            Point::new(2.5, 8.5),
            Point::new(-0.5, 8.5),
        ]];
        let top = satin(&g, &plain(0.4), Point::new(1.0, 8.0), None).unwrap().len();
        let all = satin_on(&g, &p, Point::new(1.0, 8.0), None, std::slice::from_ref(&part), &[])
            .unwrap()
            .0;
        let under = &all[..all.len() - top];
        let column: Vec<Point> = [
            (-0.1, 8.1),
            (-0.1, -0.1),
            (10.1, -0.1),
            (10.1, 2.0),
            (2.0, 2.0),
            (2.0, 8.1),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        for w in under.windows(2) {
            for k in 1..10 {
                let x = w[0].lerp(w[1], k as f64 / 10.0);
                assert!(
                    emb_geom::region::ring_contains(&column, x) || emb_geom::region::ring_contains(&part[0], x),
                    "a stitch out of the column and the part: {:?} -> {:?}",
                    w[0],
                    w[1]
                );
            }
        }
    }

    /// On another part of a letter, the underlay is left out (with the
    /// joint margin) and crossed with a walk; the top stitches stay.
    #[test]
    fn the_underlay_stops_on_another_part() {
        let p = SatinParams {
            underlay: Underlay::Custom(vec![UnderlayLayer::Zigzag {
                inset_mm: 0.4,
                spacing_mm: 2.0,
            }]),
            ..plain(0.4)
        };
        let g = ruled(Vec::new());
        // Another column across the first 6 mm.
        let other = vec![vec![
            Point::new(-1.0, -1.0),
            Point::new(6.0, -1.0),
            Point::new(6.0, 5.0),
            Point::new(-1.0, 5.0),
        ]];
        let near = |pts: &[Point]| pts.iter().filter(|q| q.x < 6.0 + JOINT_MARGIN_MM).count();
        let all = satin(&g, &p, Point::ZERO, None).unwrap();
        let on = satin_on(&g, &p, Point::ZERO, None, &[other], &[]).unwrap().0;
        let top = satin(&g, &plain(0.4), Point::ZERO, None).unwrap();
        assert!(near(&on) < near(&all), "{} of {}", near(&on), near(&all));
        // There, only the top stitches and a walk across.
        assert!(near(&on) <= near(&top) + (2.0 * (6.0 + JOINT_MARGIN_MM) / WALK_LEN_MM).ceil() as usize + 4);
        // Past the other part, the underlay is there.
        let far = |pts: &[Point]| pts.iter().filter(|q| q.x > 10.0).count();
        assert_eq!(far(&on), far(&all));
    }

    #[test]
    fn straight_column_zigzags_at_half_spacing() {
        let pts = satin(&straight(3.0, 10.0), &plain(0.4), Point::new(-5.0, 0.0), None).unwrap();
        // 10 mm at 0.2 mm: 50 steps, 51 needle points, alternating sides.
        assert_eq!(pts.len(), 51);
        for (j, p) in pts.iter().enumerate() {
            assert_eq!(p.y, if j.is_multiple_of(2) { 0.0 } else { 3.0 });
            assert!((p.x - j as f64 * 0.2).abs() < 1e-9);
        }
    }

    #[test]
    fn omit_last_ends_on_the_other_rail() {
        let mut p = plain(0.4);
        let all = satin(&straight(3.0, 10.0), &p, Point::new(-5.0, 0.0), None).unwrap();
        p.omit_last = true;
        let less = satin(&straight(3.0, 10.0), &p, Point::new(-5.0, 0.0), None).unwrap();
        assert_eq!(less.len(), all.len() - 1);
        assert_eq!(less[..], all[..all.len() - 1]);
        assert_ne!(less.last().unwrap().y, all.last().unwrap().y);
    }

    #[test]
    fn starts_at_the_end_nearer_to_entry() {
        let pts = satin(&straight(3.0, 10.0), &plain(0.4), Point::new(20.0, 0.0), None).unwrap();
        assert!((pts[0].x - 10.0).abs() < 1e-9);
        assert!(pts[pts.len() - 1].x.abs() < 1e-9);
    }

    #[test]
    fn exit_sets_the_far_end() {
        let pts = satin(
            &straight(3.0, 10.0),
            &plain(0.4),
            Point::new(-5.0, 0.0),
            Some(Point::new(-5.0, 0.0)),
        )
        .unwrap();
        assert!(pts[pts.len() - 1].x.abs() < 1e-9, "ends at x = 0, near the exit");
    }

    #[test]
    fn pull_compensation_widens() {
        let mut p = plain(0.4);
        p.pull_compensation_mm = 0.2;
        let pts = satin(&straight(3.0, 10.0), &p, Point::ZERO, None).unwrap();
        let (lo, hi) = pts
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.y), b.max(q.y)));
        assert!((lo + 0.2).abs() < 1e-9 && (hi - 3.2).abs() < 1e-9);
    }

    #[test]
    fn rungs_set_the_stitch_direction() {
        // Rail B is shifted 4 mm. Without rungs, stitches pair the rail starts and are slanted.
        let mut g = SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(20.0, 0.0)),
            rail_b: Path::new()
                .move_to(Point::new(-4.0, 3.0))
                .line_to(Point::new(24.0, 3.0)),
            rungs: Vec::new(),
        };
        let slant = |pts: &[Point]| pts[20].x - pts[21].x;
        let free = satin(&g, &plain(0.4), Point::new(-10.0, 0.0), None).unwrap();
        g.rungs = vec![
            (Point::new(5.0, 0.0), Point::new(5.0, 3.0)),
            (Point::new(15.0, 0.0), Point::new(15.0, 3.0)),
        ];
        let ruled = satin(&g, &plain(0.4), Point::new(-10.0, 0.0), None).unwrap();
        assert!(slant(&ruled).abs() < slant(&free).abs());
        // At a rung there is a needle point (on side A or B, by the zigzag phase).
        assert!(
            ruled
                .iter()
                .any(|p| (p.x - 5.0).abs() < 1e-9 && (p.y == 0.0 || p.y == 3.0))
        );
    }

    /// P25 Milestone 4: each top stitch sews three times on its needle
    /// points, the underlay one time; the spacing for the thread; the
    /// distance and the length of the short stitches.
    #[test]
    fn repeats_thread_and_short_stitch_settings() {
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0));
        let g = SatinGeometry::from_centerline(&line, 4.0);
        let sew = |p: &SatinParams| satin(&g, p, Point::ZERO, None).unwrap();
        let base = SatinParams::default();
        let bare = SatinParams {
            underlay: Underlay::None,
            ..base.clone()
        };
        let three = |p: &SatinParams| SatinParams {
            repeats: 3,
            ..p.clone()
        };
        let (one, bean) = (sew(&bare), sew(&three(&bare)));
        assert_eq!(bean, crate::running::bean(&one, 3));
        let under = sew(&base).len() - one.len();
        assert_eq!(sew(&three(&base)).len(), under + bean.len());
        // A 60 weight thread: 82 % of the spacing, more stitches.
        let thin = sew(&SatinParams {
            thread_percent: 80.0,
            ..bare.clone()
        });
        let direct = sew(&SatinParams {
            spacing_mm: bare.spacing_mm * 0.8,
            ..bare.clone()
        });
        assert_eq!(thin, direct);
        // A tight curve: a longer distance shortens more stitches, a larger
        // percent makes them shorter.
        let arc = Path::ellipse(Point::ZERO, 3.0, 3.0);
        let g = SatinGeometry::from_centerline(&arc, 4.0);
        let inside = |p: &SatinParams| {
            let pts = satin(&g, p, Point::ZERO, None).unwrap();
            let r: Vec<f64> = pts.iter().map(|q| q.length()).filter(|r| *r < 2.9).collect();
            let least = r.iter().copied().fold(f64::INFINITY, f64::min);
            let short: Vec<f64> = r.iter().copied().filter(|r| *r > least + 0.3).collect();
            (short.len(), short.iter().copied().fold(0.0, f64::max))
        };
        let (n, far) = inside(&bare);
        let (_, farther) = inside(&SatinParams {
            short_percent: 30.0,
            ..bare.clone()
        });
        assert!(n > 10 && farther > far + 0.4, "{n} {far} {farther}");
        let (none, _) = inside(&SatinParams {
            short_distance_mm: 0.01,
            ..bare
        });
        assert_eq!(none, 0);
    }

    #[test]
    fn short_stitches_on_the_inside_of_a_curve() {
        // A half ring: inner radius 2, outer radius 6.
        let arc = |r: f64| {
            let pts: Vec<(Point, bool)> = (0..=36)
                .map(|i| {
                    let (s, c) = emb_geom::math::sin_cos_deg(f64::from(i) * 5.0);
                    (Point::new(r * c, r * s), true)
                })
                .collect();
            Path::through_points(&pts, false)
        };
        let g = SatinGeometry {
            rail_a: arc(2.0),
            rail_b: arc(6.0),
            rungs: Vec::new(),
        };
        let mut p = plain(0.4);
        let long = satin(&g, &p, Point::new(4.0, -1.0), None).unwrap();
        p.short_stitches = true;
        let short = satin(&g, &p, Point::new(4.0, -1.0), None).unwrap();
        assert_eq!(long.len(), short.len());
        let shortened = long.iter().zip(&short).filter(|(a, b)| a.distance(**b) > 0.1).count();
        // Every second inner needle point (a quarter of all points) is moved inward.
        assert!(
            shortened > long.len() / 5 && shortened < long.len() / 3,
            "{shortened} of {}",
            long.len()
        );
        // No needle point inside the inner rail (within the flatten tolerance).
        assert!(short.iter().all(|q| q.length() > 2.0 - 2.0 * FLATTEN_TOL_MM));
    }

    /// A column whose rails are side by side but whose ends are slanted
    /// far: rail B starts `shift` mm after rail A, so the pairs make an
    /// angle of atan(width / shift) with the column.
    fn slanted(shift: f64) -> SatinGeometry {
        let line = |a: Point, b: Point| Path::new().move_to(a).line_to(b);
        SatinGeometry {
            rail_a: line(Point::new(0.0, 0.0), Point::new(20.0, 0.0)),
            rail_b: line(Point::new(shift, 2.0), Point::new(20.0 + shift, 2.0)),
            rungs: Vec::new(),
        }
    }

    /// The distance of two pairs across the stitches (as `thin_across`).
    fn across(p: (Point, Point), q: (Point, Point)) -> f64 {
        let u = (p.1 - p.0).normalized().unwrap();
        u.cross(q.0.midpoint(q.1) - p.0).abs()
    }

    /// Stitches that run almost along the column (ADR 0180): pairs one
    /// step apart along the middle are a seventh of a step apart across
    /// the stitches. The stitches run along the sides here (8°, ADR 0181):
    /// the pairs that stay are about one step apart across the stitches,
    /// and one step on average (before the audit of 2026-11-26: up to 1.5
    /// steps); a column with stitches across it keeps all its pairs.
    #[test]
    fn stitches_along_the_column_do_not_crowd() {
        let step = 0.2;
        let col = Column::new(&slanted(14.0)).unwrap();
        let all = col.pairs(step);
        let kept = thin_across(all.clone(), step);
        assert!(kept.len() * 5 < all.len(), "{} of {}", kept.len(), all.len());
        assert_eq!((kept[0], kept[kept.len() - 1]), (all[0], all[all.len() - 1]));
        let gaps: Vec<f64> = kept[..kept.len() - 1].windows(2).map(|w| across(w[0], w[1])).collect();
        for d in &gaps {
            assert!(*d > 0.75 * step && *d < 1.25 * step, "{d}");
        }
        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
        assert!((mean / step - 1.0).abs() < 0.03, "{mean}");
        // The top stitches: fewer needle points than a straight column,
        // also with the points that split the long stitches.
        let straight = satin(&slanted(0.0), &plain(0.4), Point::ZERO, None).unwrap();
        let along = satin(&slanted(14.0), &plain(0.4), Point::ZERO, None).unwrap();
        assert!(along.len() < straight.len() / 2, "{} {}", along.len(), straight.len());
        // Pairs 30 degrees or more from the column, and a straight column:
        // no pair goes.
        for shift in [0.0, 1.0, 3.4] {
            let all = Column::new(&slanted(shift)).unwrap().pairs(step);
            assert_eq!(thin_across(all.clone(), step), all, "{shift}");
        }
    }

    /// The cap of a wide column end at a corner (ADR 0181): the stitches
    /// are parallel, side A is square to them and side B is 16° from them,
    /// so pairs one step apart along the middle are half a step apart
    /// across the stitches. Every second pair goes, and the pairs that stay
    /// are about one step apart across the stitches.
    #[test]
    fn stitches_along_a_side_are_one_step_apart() {
        let step = 0.2;
        let u = Point::new(1.0, 0.0);
        let (s16, c16) = emb_geom::math::sin_cos_deg(16.0);
        let side_b = Point::new(c16, s16);
        let start_b = Point::new(8.0, 0.0);
        // Stitch i starts at (0, h i) on side A and goes along u to side B.
        let h = 0.1;
        let pairs: Vec<(Point, Point)> = (0..60)
            .map(|i| {
                let a = Point::new(0.0, h * f64::from(i));
                // a + t u = start_b + s side_b: the y of both is a.y.
                let s = a.y / side_b.y;
                let b = start_b + side_b * s;
                assert!((b - a).normalized().is_some_and(|d| d.distance(u) < 1e-9));
                (a, b)
            })
            .collect();
        let along = pairs[0]
            .0
            .midpoint(pairs[0].1)
            .distance(pairs[1].0.midpoint(pairs[1].1));
        assert!((along - step).abs() < 0.03, "{along}");
        let kept = thin_across(pairs.clone(), step);
        assert!(
            kept.len() * 2 <= pairs.len() + 2 && kept.len() * 3 > pairs.len(),
            "{} of {}",
            kept.len(),
            pairs.len()
        );
        for w in kept[..kept.len() - 1].windows(2) {
            let d = across(w[0], w[1]);
            assert!(d > 0.9 * step && d < 1.1 * step, "{d}");
        }
    }

    /// Columns slanted 66° to 85° from square all along (their stitches
    /// meet both sides at less than 25°): the pairs that stay are one step
    /// apart across the stitches on average, so the column sews at its
    /// spacing (the audit of 2026-11-26: up to 1.5 times lighter).
    #[test]
    fn a_column_slanted_far_sews_at_its_spacing() {
        let step = 0.2;
        for deg in [66.0, 70.0, 75.0, 80.0, 85.0] {
            let (s, c) = emb_geom::math::sin_cos_deg(deg);
            let all = Column::new(&slanted(2.0 * s / c)).unwrap().pairs(step);
            let kept = thin_across(all.clone(), step);
            assert!(kept.len() < all.len(), "{deg}");
            let gaps: Vec<f64> = kept[..kept.len() - 1].windows(2).map(|w| across(w[0], w[1])).collect();
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            assert!((mean / step - 1.0).abs() < 0.05, "{deg}: {mean}");
        }
    }

    /// Short stitches where the stitches meet a side at a small angle (ADR
    /// 0180): the needle points on each side are 0.4 mm apart (not
    /// crowded), but the lines of the stitches are 0.22 mm apart there.
    #[test]
    fn short_stitches_where_the_stitches_meet_a_side_at_a_small_angle() {
        let shortened = |shift: f64| {
            let g = slanted(shift);
            let mut p = plain(0.4);
            let long = satin(&g, &p, Point::ZERO, None).unwrap();
            p.short_stitches = true;
            let short = satin(&g, &p, Point::ZERO, None).unwrap();
            assert_eq!(long.len(), short.len());
            long.iter().zip(&short).filter(|(a, b)| a.distance(**b) > 0.1).count()
        };
        // 34 degrees: the pairs stay, and every second stitch on each side
        // is short.
        let n = Column::new(&slanted(3.0)).unwrap().pairs(0.2).len();
        assert!(shortened(3.0) > n / 3, "{} of {n}", shortened(3.0));
        // Stitches straight across: none.
        assert_eq!(shortened(0.0), 0);
    }

    #[test]
    fn liquid_spreads_a_sharp_turn() {
        // Rungs that turn the stitches 45° at once in the middle of a 40 mm column.
        let g = SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(40.0, 0.0)),
            rail_b: Path::new().move_to(Point::new(0.0, 4.0)).line_to(Point::new(40.0, 4.0)),
            rungs: vec![
                (Point::new(19.0, 0.0), Point::new(19.0, 4.0)),
                (Point::new(21.0, 0.0), Point::new(25.0, 4.0)),
                (Point::new(30.0, 0.0), Point::new(30.0, 4.0)),
            ],
        };
        // The largest sudden change in how fast the slant changes: the
        // second difference of the slant of the stitches across (A to B).
        let jump = |p: &SatinParams| {
            let pts = satin(&g, p, Point::new(-5.0, 0.0), None).unwrap();
            let slants: Vec<f64> = pts
                .windows(2)
                .map(|w| {
                    if w[0].y < w[1].y {
                        w[1].x - w[0].x
                    } else {
                        w[0].x - w[1].x
                    }
                })
                .collect();
            slants
                .windows(5)
                .map(|s| (s[4] - 2.0 * s[2] + s[0]).abs())
                .fold(0.0, f64::max)
        };
        let mut p = plain(0.4);
        let sharp = jump(&p);
        p.liquid = true;
        let smooth = jump(&p);
        assert!(smooth < sharp / 2.0, "{smooth} {sharp}");
    }

    #[test]
    fn accordion_goes_from_the_drawn_start_in_both_directions() {
        let (_, fade) = emb_model::Accordion::presets().remove(0);
        let p = SatinParams {
            accordion: Some(fade),
            ..plain(0.4)
        };
        // Dense at x = 0 (the drawn start), open at x = 30, from either end.
        for entry in [Point::new(-5.0, 0.0), Point::new(35.0, 0.0)] {
            let pts = satin(&straight(3.0, 30.0), &p, entry, None).unwrap();
            let (start, end) = (
                pts.iter().filter(|q| q.x < 10.0).count(),
                pts.iter().filter(|q| q.x > 20.0).count(),
            );
            assert!(start > 2 * end, "{entry:?}: {start} {end}");
        }
    }

    #[test]
    fn wide_stitches_are_split() {
        let pts = satin(&straight(10.0, 2.0), &plain(0.4), Point::ZERO, None).unwrap();
        for w in pts.windows(2) {
            assert!(w[0].distance(w[1]) <= emb_model::object::SATIN_SPLIT_MM, "{w:?}");
        }
        // The split points do not line up from stitch to stitch.
        let ys: std::collections::BTreeSet<i64> = pts
            .iter()
            .filter(|p| p.y > 0.1 && p.y < 9.9)
            .map(|p| (p.y * 1000.0).round() as i64)
            .collect();
        assert_eq!(ys.len(), 2);
    }

    /// At a joint of a letter, the puff column that sews first closes the
    /// foam: a column whose end lies in a part sewn before it has no end
    /// stitches there (ADR 0165).
    #[test]
    fn a_puff_end_on_a_part_sewn_before_has_no_end_stitches() {
        let p = SatinParams {
            puff: true,
            ..plain(0.25)
        };
        let col = straight(5.0, 30.0);
        // Another column across the end of this one (x 27 to 35).
        let other = vec![vec![
            Point::new(27.0, -3.0),
            Point::new(35.0, -3.0),
            Point::new(35.0, 8.0),
            Point::new(27.0, 8.0),
        ]];
        let past_end = |pts: &[Point]| pts.iter().filter(|q| q.x > 30.3).count();
        let past_start = |pts: &[Point]| pts.iter().filter(|q| q.x < -0.3).count();
        // The other part sews after this one: both ends are closed.
        let after = satin_on(&col, &p, Point::ZERO, None, std::slice::from_ref(&other), &[])
            .unwrap()
            .0;
        assert!(past_end(&after) > 0 && past_start(&after) > 0);
        // It sewed before: the end in it is not closed again, the start is.
        let before = satin_on(
            &col,
            &p,
            Point::ZERO,
            None,
            std::slice::from_ref(&other),
            std::slice::from_ref(&other),
        )
        .unwrap()
        .0;
        assert_eq!(past_end(&before), 0);
        assert!(past_start(&before) > 0);
    }

    #[test]
    fn puff_has_no_rows_across_and_closed_ends() {
        let p = SatinParams {
            puff: true,
            underlay: Underlay::Heavy,
            ..plain(0.25)
        };
        let col = straight(5.0, 30.0);
        let pts = satin(&col, &p, Point::ZERO, None).unwrap();
        // Needle points past both ends of the column (x < 0 and x > 30).
        assert!(pts.iter().any(|q| q.x < -0.3), "the start end is closed");
        assert!(pts.iter().any(|q| q.x > 30.3), "the end is closed");
        // No zigzag underlay: before the first stitch past the start, only
        // walks along the rails or the middle (y is the same in a stitch).
        let flat = SatinParams {
            puff: false,
            ..p.clone()
        };
        let plain_pts = satin(&col, &flat, Point::ZERO, None).unwrap();
        let first_cap = pts.iter().position(|q| q.x < -0.3).unwrap();
        let across = |v: &[Point]| v.windows(2).filter(|w| (w[0].y - w[1].y).abs() > 2.0).count();
        // (Only the step from the center walk to the edge walk, and the
        // turn of the edge walk from one rail to the other.)
        assert!(across(&pts[..first_cap]) <= 2, "no rows across the column under puff");
        assert!(
            across(&plain_pts) > across(&pts[first_cap..]),
            "heavy underlay has rows across"
        );
    }

    #[test]
    fn lace_underlay_sews_the_edge_two_times() {
        let wide = lace_underlay(3.0);
        assert_eq!(wide.len(), 3);
        assert_eq!(wide[0], wide[1], "the same edge walk two times");
        assert!(matches!(wide[2], UnderlayLayer::Zigzag { .. }));
        assert_eq!(
            lace_underlay(0.8),
            vec![UnderlayLayer::CENTER_WALK, UnderlayLayer::CENTER_WALK]
        );
        let p = SatinParams {
            underlay: Underlay::Lace,
            ..plain(0.4)
        };
        let lace = satin(&straight(3.0, 30.0), &p, Point::ZERO, None).unwrap();
        let none = satin(&straight(3.0, 30.0), &plain(0.4), Point::ZERO, None).unwrap();
        assert!(lace.len() > none.len() + 40);
    }

    #[test]
    fn auto_underlay_by_width() {
        assert_eq!(auto_underlay(3.0).len(), 2);
        assert_eq!(auto_underlay(1.5), vec![UnderlayLayer::CENTER_WALK]);
        assert!(auto_underlay(0.5).is_empty());
        assert_eq!(light_underlay(3.0), vec![UnderlayLayer::CENTER_WALK]);
        assert!(light_underlay(1.5).is_empty());
        assert_eq!(heavy_underlay(3.0).len(), 3);
        assert_eq!(heavy_underlay(1.5).len(), 2);
        assert_eq!(heavy_underlay(0.5), vec![UnderlayLayer::CENTER_WALK]);
        let count = |u: Underlay| {
            let p = SatinParams {
                underlay: u,
                ..plain(0.4)
            };
            satin(&straight(4.0, 30.0), &p, Point::ZERO, None).unwrap().len()
        };
        assert!(count(Underlay::Light) < count(Underlay::Auto));
        assert!(count(Underlay::Auto) < count(Underlay::Heavy));
        // Underlay comes first and returns to the start; the top ends at the far end.
        let p = SatinParams {
            underlay: Underlay::Auto,
            ..plain(0.4)
        };
        let pts = satin(&straight(4.0, 30.0), &p, Point::ZERO, None).unwrap();
        let top = satin(&straight(4.0, 30.0), &plain(0.4), Point::ZERO, None).unwrap();
        assert!(pts.len() > top.len() + 20);
        assert!(
            pts[..pts.len() - top.len()]
                .iter()
                .all(|q| q.y >= 0.4 - 1e-9 && q.y <= 3.6 + 1e-9)
        );
        assert_eq!(&pts[pts.len() - top.len()..], &top[..]);
    }
}
