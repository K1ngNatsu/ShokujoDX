//! Running stitch along a polyline.
//!
//! Not a port: even spacing along a line is common knowledge.
//!
//! - Real corners always get a needle point, so the stitched line keeps its
//!   shape. A corner is a vertex where the line turns more than 30°.
//! - Between corners, stitches have equal length, not more than the set length.
//! - Bean stitch sews each stitch forward, back and forward again.
//! - With a curve gap ([`curve_points`], ADR 0257), stitches get shorter where
//!   the line bends, so no stitch is farther than the gap from its line.
//!
//! Only `sqrt`, basic arithmetic and `emb_geom::math` are used, so the
//! output is the same on all platforms (ADR 0003).

use emb_geom::{Point, Polyline};
use emb_model::{Sculpt, SculptPart};

/// cos(30°). A vertex where the direction changes by more than 30° is a corner.
const COS_CORNER: f64 = 0.866_025_403_784_438_6;
/// Shortest stitch length that the generator accepts as a setting, in mm.
pub const MIN_SETTING_MM: f64 = 0.5;

/// Needle points along the polyline. For a closed polyline the last point is
/// the first point again.
pub fn running_points(line: &Polyline, stitch_len: f64) -> Vec<Point> {
    let stitch_len = setting(stitch_len);
    let pts = clean_points(line);
    if pts.len() < 2 {
        return pts;
    }
    let corners = corners(&pts);
    let mut out = vec![pts[0]];
    for w in corners.windows(2) {
        let section = &pts[w[0]..=w[1]];
        let lengths: Vec<f64> = section.windows(2).map(|s| s[0].distance(s[1])).collect();
        let total: f64 = lengths.iter().sum();
        // A small tolerance, so an exact multiple does not get an extra stitch.
        let n = ((total / stitch_len) - 1e-9).ceil().max(1.0) as usize;
        let step = total / n as f64;
        // Walk the section and place points at step, 2*step, ...
        let mut walk = Walk::new(section, &lengths);
        for k in 1..n {
            out.push(walk.at(step * k as f64));
        }
        out.push(*section.last().expect("a section has two or more points"));
    }
    out
}

/// A stitch length that the generator accepts.
fn setting(stitch_len: f64) -> f64 {
    if stitch_len.is_finite() {
        stitch_len.max(MIN_SETTING_MM)
    } else {
        MIN_SETTING_MM
    }
}

/// The points of the line with no point two times in a row; a closed line
/// ends at its first point.
fn clean_points(line: &Polyline) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::with_capacity(line.points.len() + 1);
    for p in &line.points {
        if pts.last() != Some(p) {
            pts.push(*p);
        }
    }
    if line.closed && pts.len() > 1 && pts.first() != pts.last() {
        pts.push(pts[0]);
    }
    pts
}

/// Indices of the points that must be needle points: the ends and the
/// corners.
fn corners(pts: &[Point]) -> Vec<usize> {
    let mut corners = vec![0];
    for i in 1..pts.len() - 1 {
        let a = pts[i] - pts[i - 1];
        let b = pts[i + 1] - pts[i];
        let cos = a.dot(b) / (a.length() * b.length());
        if cos < COS_CORNER {
            corners.push(i);
        }
    }
    corners.push(pts.len() - 1);
    corners
}

/// Points at growing lengths along a part of a line.
struct Walk<'a> {
    pts: &'a [Point],
    lengths: &'a [f64],
    seg: usize,
    seg_start: f64,
}

impl<'a> Walk<'a> {
    fn new(pts: &'a [Point], lengths: &'a [f64]) -> Self {
        Walk {
            pts,
            lengths,
            seg: 0,
            seg_start: 0.0,
        }
    }

    /// The point at the length `target` (not less than the one before it).
    fn at(&mut self, target: f64) -> Point {
        while self.seg + 1 < self.lengths.len() && self.seg_start + self.lengths[self.seg] < target {
            self.seg_start += self.lengths[self.seg];
            self.seg += 1;
        }
        let len = self.lengths[self.seg];
        let t = if len > 0.0 {
            ((target - self.seg_start) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.pts[self.seg].lerp(self.pts[self.seg + 1], t)
    }
}

/// Side offset of the forward stitches of a stem stitch, in mm.
pub const STEM_OFFSET_MM: f64 = 0.4;

/// The smallest curve gap that the generator uses, in mm: a tenth of a
/// thread. A smaller value is this one.
pub const MIN_CURVE_GAP_MM: f64 = 0.02;
/// The curve gap as a part of which a line is flattened, so that the steps
/// of the flattened line are small beside the gap.
const GAP_FLATTEN: f64 = 0.1;
/// Half the length of line over which the curve at a place is measured, mm.
const CURVE_WINDOW_MM: f64 = 0.6;
/// The stitch length on a curve is measured this often along the line, mm.
const CURVE_STEP_MM: f64 = 0.1;
/// The most places of [`CURVE_STEP_MM`] in one part of a line.
const MAX_CURVE_STEPS: f64 = 50_000.0;
/// Before a curve, the stitch length changes by at most this many mm for
/// each mm of line, so a long stitch is not next to a short one.
const CURVE_SLOPE: f64 = 0.5;
/// How many times stitches that are too far from the line are halved.
const MAX_HALVINGS: usize = 6;

/// The curve gap that the generator uses for the setting `gap`; `None`: no
/// limit (0, a negative value, not a number).
pub fn active_gap(gap: f64) -> Option<f64> {
    (gap > 0.0 && gap.is_finite()).then(|| gap.max(MIN_CURVE_GAP_MM))
}

/// The tolerance to flatten a line for stitches with the curve gap `gap`,
/// mm: `tol` with no gap.
pub fn flatten_tol(tol: f64, gap: f64) -> f64 {
    active_gap(gap).map_or(tol, |g| tol.min(g * GAP_FLATTEN))
}

/// Needle points along the polyline whose stitches are not farther than
/// `gap` mm from it (ADR 0257); with a gap of 0, [`running_points`] to the
/// bit. A stitch of `span` steps: 1 for a run; 2 for a backstitch, whose
/// `step_len` is half its stitch length.
///
/// A chord of a circle of radius r that is g from the circle in its middle
/// has the length 2·√(2·r·g). At each place the stitch length is the
/// smaller of the set length and this length, and the points lie at even
/// parts of the integral of 1 / length: the steps change slowly and are the
/// same from both ends. Where a stitch is still too far from the line (the
/// curve is measured over [`CURVE_WINDOW_MM`]), it gets a point in its
/// middle. No step that this makes is shorter than [`MIN_SETTING_MM`], so
/// round a very small curve the gap can be larger.
pub fn curve_points(line: &Polyline, step_len: f64, gap: f64, span: usize) -> Vec<Point> {
    let Some(gap) = active_gap(gap) else {
        return running_points(line, step_len);
    };
    let step_len = setting(step_len);
    // The flattened line is off its curve by up to this part.
    let near = gap * (1.0 - GAP_FLATTEN);
    let span = span.max(1);
    let pts = clean_points(line);
    if pts.len() < 2 {
        return pts;
    }
    let mut out = vec![pts[0]];
    for w in corners(&pts).windows(2) {
        let section = &pts[w[0]..=w[1]];
        let lengths: Vec<f64> = section.windows(2).map(|s| s[0].distance(s[1])).collect();
        let at = curve_places(section, &lengths, step_len, near, span);
        let mut walk = Walk::new(section, &lengths);
        out.extend(at[1..at.len() - 1].iter().map(|&s| walk.at(s)));
        out.push(section[section.len() - 1]);
    }
    out
}

/// The lengths along a part of a line between two corners where
/// [`curve_points`] puts needle points, from 0 to the length of the part.
fn curve_places(section: &[Point], lengths: &[f64], step_len: f64, gap: f64, span: usize) -> Vec<f64> {
    let total: f64 = lengths.iter().sum();
    if lengths.len() < 2 {
        let n = ((total / step_len) - 1e-9).ceil().max(1.0) as usize;
        return (0..=n).map(|k| total * k as f64 / n as f64).collect();
    }
    // The heading of the line: each segment has its direction at its
    // middle, and between two middles the direction changes evenly.
    let mut mids = Vec::with_capacity(lengths.len());
    let (mut s, mut turn) = (0.0, 0.0);
    for (i, l) in lengths.iter().enumerate() {
        if i > 0 {
            let (a, b) = (section[i] - section[i - 1], section[i + 1] - section[i]);
            turn += emb_geom::math::atan2(a.cross(b), a.dot(b));
        }
        mids.push((s + l / 2.0, turn));
        s += l;
    }
    let heading = |s: f64, hint: &mut usize| {
        while *hint + 2 < mids.len() && mids[*hint + 1].0 < s {
            *hint += 1;
        }
        let (a, b) = (mids[*hint], mids[*hint + 1]);
        let t = if b.0 > a.0 {
            ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        a.1 + (b.1 - a.1) * t
    };
    let (first, last) = (mids[0].0, mids[mids.len() - 1].0);
    // The stitch length allowed at the middle of each small step.
    let n = (total / CURVE_STEP_MM).ceil().clamp(1.0, MAX_CURVE_STEPS) as usize;
    let ds = total / n as f64;
    let shortest = MIN_SETTING_MM.min(step_len);
    let (mut lo, mut hi) = (0, 0);
    let mut allowed: Vec<f64> = (0..n)
        .map(|i| {
            let s = (i as f64 + 0.5) * ds;
            let (a, b) = (
                (s - CURVE_WINDOW_MM).clamp(first, last),
                (s + CURVE_WINDOW_MM).clamp(first, last),
            );
            let bend = (heading(b, &mut hi) - heading(a, &mut lo)).abs();
            if bend <= 1e-9 || b <= a {
                return step_len;
            }
            let chord = 2.0 * (2.0 * (b - a) / bend * gap).sqrt();
            step_len.min(chord / span as f64).max(shortest)
        })
        .collect();
    for i in 1..n {
        allowed[i] = allowed[i].min(allowed[i - 1] + CURVE_SLOPE * ds);
    }
    for i in (0..n - 1).rev() {
        allowed[i] = allowed[i].min(allowed[i + 1] + CURVE_SLOPE * ds);
    }
    let sum: f64 = allowed.iter().map(|l| ds / l).sum();
    let count = (sum - 1e-9).ceil().max(1.0);
    let mut places = vec![0.0];
    let (mut i, mut before) = (0, 0.0);
    for k in 1..count as usize {
        let target = sum * k as f64 / count;
        while i + 1 < n && before + ds / allowed[i] < target {
            before += ds / allowed[i];
            i += 1;
        }
        places.push((i as f64 * ds + (target - before) * allowed[i]).min(total));
    }
    places.push(total);
    halve_far(section, lengths, &mut places, gap, span);
    places
}

/// Puts a place in the middle of each step of the stitches that are farther
/// than `gap` from the line, if the halves are not too short.
fn halve_far(section: &[Point], lengths: &[f64], places: &mut Vec<f64>, gap: f64, span: usize) {
    let mut at = vec![0.0];
    for l in lengths {
        at.push(at[at.len() - 1] + l);
    }
    for _ in 0..MAX_HALVINGS {
        let mut walk = Walk::new(section, lengths);
        let pts: Vec<Point> = places.iter().map(|&s| walk.at(s)).collect();
        let steps = places.len() - 1;
        let mut split = vec![false; steps];
        for k in 0..=steps.saturating_sub(span) {
            let e = (k + span).min(steps);
            let (i0, i1) = (
                at.partition_point(|&s| s <= places[k]),
                at.partition_point(|&s| s < places[e]),
            );
            if (i0..i1).any(|i| section[i].distance_to_segment(pts[k], pts[e]) > gap) {
                split[k..e].fill(true);
            }
        }
        let mut out = Vec::with_capacity(places.len());
        let mut changed = false;
        for k in 0..steps {
            out.push(places[k]);
            let len = places[k + 1] - places[k];
            if split[k] && len >= 2.0 * MIN_SETTING_MM {
                out.push(places[k] + len / 2.0);
                changed = true;
            }
        }
        if !changed {
            return;
        }
        out.push(places[steps]);
        *places = out;
    }
}

/// The settings of a part of a sculpture run that the generator accepts.
fn sculpt_part(p: &SculptPart) -> SculptPart {
    SculptPart {
        stitch_mm: setting(p.stitch_mm).min(Sculpt::MAX_STITCH_MM),
        times: p.times.clamp(1, MAX_REPEATS) | 1,
        in_a_row: p.in_a_row.clamp(1, Sculpt::MAX_IN_A_ROW),
    }
}

/// Needle points of a sculpture run with the pattern `sculpt`, and how many
/// times each stitch sews (ADR 0257). Between two corners the pattern starts
/// with its first part, and its stitches get a little longer or shorter, so
/// that a whole number of them fits. With a curve gap, a stitch that is too
/// far from the line is two stitches.
pub fn sculpt_points(line: &Polyline, sculpt: &Sculpt, gap: f64) -> (Vec<Point>, Vec<u32>) {
    let pts = clean_points(line);
    if pts.len() < 2 {
        return (pts, Vec::new());
    }
    let parts = [sculpt_part(&sculpt.first), sculpt_part(&sculpt.second)];
    let period = (parts[0].in_a_row + parts[1].in_a_row) as usize;
    let part = |k: usize| &parts[usize::from(k % period >= parts[0].in_a_row as usize)];
    let mut out = vec![pts[0]];
    let mut times = Vec::new();
    for w in corners(&pts).windows(2) {
        let section = &pts[w[0]..=w[1]];
        let lengths: Vec<f64> = section.windows(2).map(|s| s[0].distance(s[1])).collect();
        let total: f64 = lengths.iter().sum();
        // The number of stitches whose length is nearest to the part.
        let mut places = vec![0.0];
        while places[places.len() - 1] < total {
            places.push(places[places.len() - 1] + part(places.len() - 1).stitch_mm);
        }
        let n = places.len();
        if n > 2 && total / places[n - 2] < places[n - 1] / total {
            places.pop();
        }
        let scale = total / places[places.len() - 1].max(1e-9);
        places.iter_mut().for_each(|s| *s *= scale);
        let count = places.len() - 1;
        places[count] = total;
        let ends = places.clone();
        if let Some(gap) = active_gap(gap) {
            halve_far(section, &lengths, &mut places, gap * (1.0 - GAP_FLATTEN), 1);
        }
        let mut k = 0;
        for s in &places[1..] {
            times.push(part(k).times);
            if *s >= ends[k + 1] {
                k += 1;
            }
        }
        let mut walk = Walk::new(section, &lengths);
        out.extend(places[1..places.len() - 1].iter().map(|&s| walk.at(s)));
        out.push(section[section.len() - 1]);
    }
    (out, times)
}

/// Each stitch of `points` as many times as `times` says (forward, back,
/// forward); a stitch with no number sews one time.
pub fn sew_times(points: &[Point], times: &[u32]) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len() * 3);
    out.extend(points.first());
    for (k, w) in points.windows(2).enumerate() {
        out.push(w[1]);
        for _ in 0..(times.get(k).copied().unwrap_or(1).clamp(1, MAX_REPEATS) | 1) / 2 {
            out.push(w[0]);
            out.push(w[1]);
        }
    }
    out
}

/// Backstitch from points at half the stitch length: two steps forward, one
/// back (q0, q2, q1, q3, q2, ... , qn). Each forward stitch is one stitch
/// length, and each part of the line is sewn two times.
pub fn backstitch(q: &[Point]) -> Vec<Point> {
    if q.len() < 3 {
        return q.to_vec();
    }
    let mut out = vec![q[0]];
    for k in 0..q.len() - 2 {
        out.push(q[k + 2]);
        if k + 2 < q.len() - 1 {
            out.push(q[k + 1]);
        }
    }
    out
}

/// Stem stitch: a backstitch whose forward stitches end a little to the
/// left of the line, so the stitches lie at an angle like a twisted cord.
pub fn stemstitch(q: &[Point]) -> Vec<Point> {
    if q.len() < 3 {
        return q.to_vec();
    }
    let side = |i: usize| -> Point {
        let a = q[i.saturating_sub(1)];
        let b = q[(i + 1).min(q.len() - 1)];
        // Left of the direction on screen (Y down) is (d.y, -d.x).
        (b - a)
            .normalized()
            .map_or(Point::ZERO, |d| Point::new(d.y, -d.x) * STEM_OFFSET_MM)
    };
    let mut out = vec![q[0]];
    for k in 0..q.len() - 2 {
        let last = k + 2 == q.len() - 1;
        // The last needle point is on the line, so the next object starts there.
        out.push(if last { q[k + 2] } else { q[k + 2] + side(k + 2) });
        if !last {
            out.push(q[k + 1]);
        }
    }
    out
}

/// Sculpture run: the stitches are triple and single in turn (forward,
/// back and forward on the first stitch, once on the second, ...), so the
/// line looks like a string of beads.
pub fn sculpture(points: &[Point]) -> Vec<Point> {
    let mut out = Vec::with_capacity(points.len() * 2);
    out.extend(points.first());
    for (k, w) in points.windows(2).enumerate() {
        out.push(w[1]);
        if k % 2 == 0 {
            out.push(w[0]);
            out.push(w[1]);
        }
    }
    out
}

/// The most times a bean stitch sews each stitch: a wrong value in a project
/// file (10⁹) made the stitch list too large for the memory (audit of P11
/// and P12).
pub const MAX_REPEATS: u32 = 9;

/// Bean stitch: each stitch is sewn `repeats` times (forward, back, forward, ...).
/// An even value is rounded up, so the needle always ends at the far end.
/// `repeats` of 0 or 1 returns the points unchanged; more than
/// [`MAX_REPEATS`] is [`MAX_REPEATS`].
pub fn bean(points: &[Point], repeats: u32) -> Vec<Point> {
    if repeats <= 1 || points.len() < 2 {
        return points.to_vec();
    }
    let back_and_forth = (repeats.min(MAX_REPEATS) | 1) / 2;
    let mut out = Vec::with_capacity(points.len() * (2 * back_and_forth as usize + 1));
    out.push(points[0]);
    for w in points.windows(2) {
        out.push(w[1]);
        for _ in 0..back_and_forth {
            out.push(w[0]);
            out.push(w[1]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_wrong_bean_count_stays_small() {
        let pts = [Point::new(0.0, 0.0), Point::new(3.0, 0.0)];
        assert_eq!(bean(&pts, 1_000_000_000), bean(&pts, MAX_REPEATS));
        assert_eq!(bean(&pts, MAX_REPEATS).len(), 1 + MAX_REPEATS as usize);
    }

    fn line(pts: &[(f64, f64)], closed: bool) -> Polyline {
        Polyline {
            points: pts.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            closed,
        }
    }

    fn gaps(pts: &[Point]) -> Vec<f64> {
        pts.windows(2).map(|w| w[0].distance(w[1])).collect()
    }

    #[test]
    fn straight_line_even_spacing() {
        let p = running_points(&line(&[(0.0, 0.0), (10.0, 0.0)], false), 2.5);
        assert_eq!(p.len(), 5);
        assert!(gaps(&p).iter().all(|g| (g - 2.5).abs() < 1e-12));
        // 10 mm at 3 mm: four stitches of 2.5 mm (equal, not more than 3).
        let p = running_points(&line(&[(0.0, 0.0), (10.0, 0.0)], false), 3.0);
        assert_eq!(p.len(), 5);
    }

    #[test]
    fn corners_are_kept_and_loop_closes() {
        let sq = line(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], true);
        let p = running_points(&sq, 3.0);
        for c in [(10.0, 0.0), (10.0, 10.0), (0.0, 10.0)] {
            assert!(p.contains(&Point::new(c.0, c.1)), "corner {c:?} missing");
        }
        assert_eq!(p.first(), p.last());
        // Each side: 10 mm at 3 mm -> 4 stitches. 4 sides -> 16 stitches.
        assert_eq!(p.len(), 17);
    }

    #[test]
    fn gentle_curve_is_not_cut_at_every_vertex() {
        // A flattened arc has many vertices with small turns.
        let pts: Vec<(f64, f64)> = (0..=40)
            .map(|i| {
                let a = f64::from(i) / 40.0 * std::f64::consts::FRAC_PI_2;
                (20.0 * a.cos(), 20.0 * a.sin())
            })
            .collect();
        let p = running_points(&line(&pts, false), 2.5);
        // Arc length 31.4 mm at 2.5 mm: 13 stitches, not 40.
        assert_eq!(p.len(), 14);
    }

    #[test]
    fn backstitch_and_stemstitch_patterns() {
        let q: Vec<Point> = (0..5).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let b = backstitch(&q);
        let xs: Vec<f64> = b.iter().map(|p| p.x).collect();
        assert_eq!(xs, [0.0, 2.0, 1.0, 3.0, 2.0, 4.0]);
        let s = stemstitch(&q);
        assert_eq!(s.len(), b.len());
        assert!(
            (s[1].y + STEM_OFFSET_MM).abs() < 1e-9,
            "forward stitch ends to the left: {:?}",
            s[1]
        );
        assert_eq!(s[2], q[1]);
        assert_eq!(*s.last().unwrap(), q[4]);
    }

    #[test]
    fn sculpture_pattern() {
        let p: Vec<Point> = (0..5).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let x: Vec<f64> = sculpture(&p).iter().map(|q| q.x).collect();
        assert_eq!(x, vec![0.0, 1.0, 0.0, 1.0, 2.0, 3.0, 2.0, 3.0, 4.0]);
        assert_eq!(sculpture(&p[..1]), p[..1].to_vec());
    }

    fn circle(r: f64, tol: f64) -> Polyline {
        emb_geom::Path::ellipse(Point::ZERO, r, r)
            .flatten(tol)
            .into_iter()
            .next()
            .unwrap()
    }

    /// The largest distance of the circle of radius `r` from the stitches.
    fn sag(pts: &[Point], r: f64) -> f64 {
        pts.windows(2)
            .map(|w| r - Point::ZERO.distance_to_segment(w[0], w[1]))
            .fold(0.0, f64::max)
    }

    /// Milestone 1 of P25: a run round a circle stays within the set
    /// distance, and does not have more stitches than it needs.
    #[test]
    fn a_run_round_a_small_circle_stays_near_its_line() {
        for r in [0.8, 1.5, 3.0, 8.0, 40.0] {
            for gap in [0.05, 0.1, 0.2] {
                let line = circle(r, flatten_tol(0.05, gap));
                let p = curve_points(&line, 2.5, gap, 1);
                assert!(sag(&p, r) <= gap + 1e-6, "r {r}, gap {gap}: {}", sag(&p, r));
                assert!(gaps(&p).iter().all(|&g| g <= 2.5 + 1e-9 && g > 0.3), "{:?}", gaps(&p));
                let best = (2.0 * std::f64::consts::PI * r / (2.0 * (2.0 * r * gap).sqrt()).min(2.5)).ceil();
                assert!(
                    p.len() as f64 <= 1.4 * best + 3.0,
                    "r {r}, gap {gap}: {} of {best}",
                    p.len()
                );
            }
        }
        // With no gap, the stitches of 2.5 mm cut the circle.
        let plain = curve_points(&circle(3.0, 0.05), 2.5, 0.0, 1);
        assert_eq!(plain, running_points(&circle(3.0, 0.05), 2.5));
        assert!(sag(&plain, 3.0) > 0.2);
    }

    /// A line with straight parts, arcs and a sharp corner: the points are
    /// the same from both ends, and a long stitch is not next to a stitch of
    /// less than a third of it.
    #[test]
    fn curve_points_are_the_same_from_both_ends() {
        let path = emb_geom::Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(20.0, 0.0))
            .cubic_to(Point::new(26.0, 0.0), Point::new(26.0, 5.0), Point::new(20.0, 5.0))
            .line_to(Point::new(5.0, 5.0))
            .line_to(Point::new(12.0, 20.0));
        let line = path.flatten(0.01).remove(0);
        let mut back = line.clone();
        back.points.reverse();
        for span in [1, 2] {
            let len = 4.0 / span as f64;
            let a = curve_points(&line, len, 0.1, span);
            let mut b = curve_points(&back, len, 0.1, span);
            b.reverse();
            assert_eq!(a.len(), b.len());
            for (p, q) in a.iter().zip(&b) {
                assert!(p.distance(*q) < 1e-6, "{p:?} {q:?}");
            }
            let g = gaps(&a);
            assert!(a.contains(&Point::new(5.0, 5.0)), "the corner");
            for w in g.windows(2) {
                assert!(w[0] < 3.0 * w[1] && w[1] < 3.0 * w[0], "{g:?}");
            }
        }
    }

    #[test]
    fn wrong_curve_gaps_do_no_harm() {
        let line = circle(3.0, 0.05);
        for gap in [f64::NAN, -1.0, f64::INFINITY] {
            assert_eq!(curve_points(&line, 2.5, gap, 1), running_points(&line, 2.5));
        }
        assert!(curve_points(&line, 2.5, 1e-300, 1).len() < 80);
        assert_eq!(
            curve_points(&line, 2.5, 1e300, 1).len(),
            running_points(&line, 2.5).len()
        );
        assert!(curve_points(&super::tests::line(&[(1.0, 1.0)], false), 2.5, 0.1, 1).len() == 1);
    }

    #[test]
    fn a_sculpture_pattern_has_two_lengths_and_two_counts() {
        let s = Sculpt {
            first: SculptPart {
                stitch_mm: 3.0,
                times: 5,
                in_a_row: 2,
            },
            second: SculptPart {
                stitch_mm: 1.0,
                times: 1,
                in_a_row: 1,
            },
        };
        let (p, t) = sculpt_points(&line(&[(0.0, 0.0), (21.0, 0.0), (21.0, 7.0)], false), &s, 0.0);
        let g = gaps(&p);
        assert_eq!(t, [5, 5, 1, 5, 5, 1, 5, 5, 1, 5, 5, 1]);
        for (g, t) in g.iter().zip(&t) {
            assert!((g - if *t == 5 { 3.0 } else { 1.0 }).abs() < 1e-9, "{g} {t}");
        }
        let sewn = sew_times(&p, &t);
        assert_eq!(sewn.len(), 1 + t.iter().sum::<u32>() as usize);
        assert_eq!(sewn.last(), p.last());
        // A length that no whole number fits: near the set lengths.
        let (p, t) = sculpt_points(&line(&[(0.0, 0.0), (8.6, 0.0)], false), &s, 0.0);
        for (g, t) in gaps(&p).iter().zip(&t) {
            let want = if *t == 5 { 3.0 } else { 1.0 };
            assert!((g / want - 1.0).abs() < 0.3, "{g} {want}");
        }
        // The default pattern is the pattern with no settings.
        let l = line(&[(0.0, 0.0), (10.0, 0.0)], false);
        let (p, t) = sculpt_points(&l, &Sculpt::default(), 0.0);
        assert_eq!(sew_times(&p, &t), sculpture(&running_points(&l, 2.5)));
        // Wrong values do no harm.
        let wild = Sculpt {
            first: SculptPart {
                stitch_mm: f64::NAN,
                times: u32::MAX,
                in_a_row: 0,
            },
            second: SculptPart {
                stitch_mm: 1e300,
                times: 0,
                in_a_row: u32::MAX,
            },
        };
        let (p, t) = sculpt_points(&l, &wild, 0.1);
        assert!(p.len() == t.len() + 1 && p.iter().all(|q| q.is_finite()));
        assert!(t.iter().all(|t| (1..=MAX_REPEATS).contains(t)));
    }

    #[test]
    fn bean_pattern() {
        let pts = [Point::new(0.0, 0.0), Point::new(1.0, 0.0), Point::new(2.0, 0.0)];
        let b = bean(&pts, 3);
        let xs: Vec<f64> = b.iter().map(|p| p.x).collect();
        assert_eq!(xs, vec![0.0, 1.0, 0.0, 1.0, 2.0, 1.0, 2.0]);
        assert_eq!(bean(&pts, 1), pts.to_vec());
        assert_eq!(bean(&pts, 2).len(), b.len(), "even rounds up to odd");
    }

    #[test]
    fn degenerate_input() {
        assert!(running_points(&line(&[], false), 2.5).is_empty());
        assert_eq!(running_points(&line(&[(1.0, 1.0), (1.0, 1.0)], false), 2.5).len(), 1);
        // A silly setting does not make millions of points.
        assert_eq!(running_points(&line(&[(0.0, 0.0), (1.0, 0.0)], false), 0.0).len(), 3);
    }

    fn pt() -> impl Strategy<Value = (f64, f64)> {
        (-100.0..100.0f64, -100.0..100.0f64)
    }

    proptest! {
        #[test]
        fn invariants(pts in prop::collection::vec(pt(), 2..12), len in 0.5..8.0f64, closed: bool) {
            let l = line(&pts, closed);
            let out = running_points(&l, len);
            // No stitch longer than the setting, no NaN, ends kept.
            for g in gaps(&out) {
                prop_assert!(g <= len + 1e-9, "{g} > {len}");
            }
            prop_assert!(out.iter().all(|p| p.is_finite()));
            prop_assert_eq!(out.first().copied(), Some(l.points[0]));
            // Every needle point is on the polyline.
            let mut segs: Vec<(Point, Point)> = l.points.windows(2).map(|w| (w[0], w[1])).collect();
            if closed {
                segs.push((*l.points.last().unwrap(), l.points[0]));
            }
            for p in &out {
                let d = segs.iter().map(|(a, b)| p.distance_to_segment(*a, *b)).fold(f64::INFINITY, f64::min);
                prop_assert!(d < 1e-6, "{p:?} is {d} mm off the line");
            }
            // Deterministic.
            prop_assert_eq!(out, running_points(&l, len));
        }
    }
}
