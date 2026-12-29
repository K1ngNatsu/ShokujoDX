//! Stitch effects (P5 Milestone 6) that are not a stitch type of their
//! own: random amounts for the hand-stitch effect and jagged edges, the
//! spacing of satin pairs (fractional spacing, auto spacing, accordion
//! spacing), lapped corners and cording.
//!
//! Not a port. Each effect follows what public embroidery documentation
//! says it does, and common digitizing practice:
//!
//! - Random amounts come from a hash of the point index and a seed, so the
//!   same object always sews the same way (ADR 0003).
//! - Hand-stitch effect: each needle point but the first and the last moves
//!   in a random direction by a random part of the amount.
//! - Satin spacing: the column is cut into fine pairs; a pair is used when
//!   the length since the last used pair, measured at the spacing fraction
//!   across the column, reaches the spacing times the accordion factor
//!   (at that fraction of the column length) and the auto-spacing factor
//!   (more open where the column is narrow).
//! - Lap corners: the line is cut at its sharp corners; each part is made
//!   half the column width longer past the corner, so the columns overlap.
//! - Cording: a run along the line, a stop to lay the cord on it, and an
//!   open zigzag that holds the cord down.

use emb_geom::math::{cos, sin};
use emb_geom::{Point, Polyline};
use emb_model::SatinParams;

use crate::satin::Column;

/// A number from 0 to 1 for index `i` and `seed` (splitmix64).
pub fn hash01(seed: u64, i: u64) -> f64 {
    let mut z = seed
        .wrapping_add(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(i.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// Seed of the hand-stitch effect (needle path `i` has the seed + `i`).
pub(crate) const HAND_SEED: u64 = 0x48414E44;

/// The hand-stitch effect of an object: `hand_mm` and its look (P31, ADR
/// 0325).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hand {
    pub mm: f64,
    look: emb_model::HandLook,
}

/// A look has the seed of the effect plus this for each number.
const LOOK_SEED: u64 = 0x5EED_0001_0000;
/// The parts of the look have seeds of their own.
const ALONG_SEED: u64 = 0xA1 << 48;
const ACROSS_SEED: u64 = 0xAC << 48;
const THICK_SEED: u64 = 0x7C << 48;
/// A needle point moves along the stitches by at most this part of the
/// shorter stitch beside it, so no stitch goes back.
const ALONG_PART: f64 = 0.4;
/// A shorter stitch does not sew three times, mm.
const THICK_FROM_MM: f64 = 1.0;

impl Hand {
    pub fn new(mm: f64, look: &emb_model::HandLook) -> Hand {
        Hand { mm, look: look.sound() }
    }

    /// `true` if it moves needle points.
    pub fn moves(&self) -> bool {
        self.mm > 0.0 || self.look.along_mm > 0.0 || self.look.across_mm > 0.0
    }

    /// Moves the needle points of the run `run` of the object, as [`hand`].
    pub fn apply(&self, points: &mut [Point], run: usize, repeats: bool) {
        let seed = HAND_SEED
            .wrapping_add(run as u64)
            .wrapping_add(LOOK_SEED.wrapping_mul(u64::from(self.look.look)));
        self.along_and_across(points, seed, repeats);
        hand(points, self.mm, seed, repeats);
    }

    /// Each needle point but the ends goes along its stitch and across it.
    fn along_and_across(&self, points: &mut [Point], seed: u64, repeats: bool) {
        let (along, across) = (self.look.along_mm, self.look.across_mm);
        // The points of stitches that repeat stay in their holes.
        if (along <= 0.0 && across <= 0.0) || points.len() < 3 || repeats {
            return;
        }
        let before = points.to_vec();
        for i in 1..before.len() - 1 {
            let (d0, d1) = (before[i] - before[i - 1], before[i + 1] - before[i]);
            let Some(u) = d0.normalized().or(d1.normalized()) else {
                continue;
            };
            let n = Point::new(-u.y, u.x);
            let part = |seed2: u64| 2.0 * hash01(seed ^ seed2, i as u64) - 1.0;
            let room = ALONG_PART * d0.length().min(d1.length());
            points[i] += u * (along.min(room) * part(ALONG_SEED)) + n * (across.min(room) * part(ACROSS_SEED));
        }
    }

    /// How many times each stitch of `points` sews, for the thicker
    /// stitches (empty: each stitch one time). Travel (`travel`: ranges of
    /// stitches) stays thin.
    pub fn times(&self, points: &[Point], run: usize, travel: &[std::ops::Range<usize>]) -> Vec<u32> {
        let part = self.look.thick_percent / 100.0;
        if part <= 0.0 || points.len() < 2 {
            return Vec::new();
        }
        let seed = (HAND_SEED ^ THICK_SEED)
            .wrapping_add(run as u64)
            .wrapping_add(LOOK_SEED.wrapping_mul(u64::from(self.look.look)));
        let mut times: Vec<u32> = points
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let thick = w[0].distance(w[1]) >= THICK_FROM_MM && hash01(seed, i as u64) < part;
                if thick { 3 } else { 1 }
            })
            .collect();
        for r in travel {
            let end = r.end.min(times.len());
            times[r.start.min(end)..end].fill(1);
        }
        times
    }
}

/// Hand-stitch effect: moves each needle point but the first and the last
/// by up to `amount` mm in a random direction. With `repeats`, the points
/// have stitches that repeat ([`crate::running::bean`]): a point that is the
/// point two before it stays on that point.
pub fn hand(points: &mut [Point], amount: f64, seed: u64, repeats: bool) {
    if amount <= 0.0 || points.len() < 3 {
        return;
    }
    let n = points.len();
    let before = if repeats { points.to_vec() } else { Vec::new() };
    let again = |i: usize| repeats && i >= 2 && before[i] == before[i - 2];
    // The last stitch repeats too: its other ends stay with the last point.
    let mut end = n - 1;
    while again(end) {
        end -= 2;
    }
    for i in 1..n - 1 {
        if i >= end && (i - end).is_multiple_of(2) {
            continue;
        }
        if again(i) {
            points[i] = points[i - 2];
            continue;
        }
        let a = std::f64::consts::TAU * hash01(seed, 2 * i as u64);
        let r = amount * hash01(seed, 2 * i as u64 + 1);
        points[i] += Point::new(cos(a), sin(a)) * r;
    }
}

/// Fine pairs for the spacing effects, in mm along the middle.
const FINE_MM: f64 = 0.05;

/// The auto-spacing factor for a column `w` mm wide: more open where the
/// column is narrow, denser where it is wide.
pub fn auto_spacing_factor(w: f64) -> f64 {
    (1.0 + 0.3 * (3.0 - w) / 3.0).clamp(0.8, 1.3)
}

/// The auto-spacing factor of a table (sorted by width) for a column `w` mm
/// wide: even between two lines, and the nearest line past the ends.
fn table_factor(table: &[emb_model::DensityStep], w: f64) -> f64 {
    let i = table.partition_point(|s| s.width_mm <= w);
    let percent = match (i.checked_sub(1).and_then(|k| table.get(k)), table.get(i)) {
        (Some(a), Some(b)) => {
            let t = (w - a.width_mm) / (b.width_mm - a.width_mm);
            a.percent + (b.percent - a.percent) * t
        }
        (Some(s), None) | (None, Some(s)) => s.percent,
        (None, None) => 100.0,
    };
    percent_factor(percent)
}

/// A spacing in percent as a factor, from 25 % to 400 % (a wrong number
/// must not ask for a needle point each 0.001 mm).
pub fn percent_factor(percent: f64) -> f64 {
    if percent.is_finite() {
        (percent / 100.0).clamp(0.25, 4.0)
    } else {
        1.0
    }
}

/// Point pairs across the column about `step` apart, with the spacing
/// effects of `p`. With no effects, the pairs of [`Column::sewn_pairs`]. Pairs
/// that come too close across the stitches are left out
/// ([`crate::satin::thin_across`]).
pub fn spaced_pairs(col: &Column, p: &SatinParams, step: f64) -> Vec<(Point, Point)> {
    let all = crate::satin::thin_across(spaced(col, p, step), step);
    let Some(share) = p.share.as_deref() else {
        return all;
    };
    let own = crate::density::Rows::Share(share).pick(all);
    // One stitch is no column.
    if own.len() < 2 { Vec::new() } else { own }
}

/// [`spaced_pairs`] before the pairs that are too close go.
fn spaced(col: &Column, p: &SatinParams, step: f64) -> Vec<(Point, Point)> {
    if p.spacing_at == 0.5 && !p.auto_spacing && p.accordion.is_none() {
        return col.sewn_pairs(step);
    }
    let mut table: Vec<_> = p.spacing_table.iter().take(SatinParams::MAX_TABLE).copied().collect();
    table.sort_by(|a, b| a.width_mm.total_cmp(&b.width_mm));
    let fine = col.pairs(FINE_MM);
    let f = p.spacing_at.clamp(0.0, 1.0);
    let at = |pr: &(Point, Point)| pr.0.lerp(pr.1, f);
    let mut lens = vec![0.0];
    for w in fine.windows(2) {
        lens.push(lens[lens.len() - 1] + at(&w[0]).distance(at(&w[1])));
    }
    let total = lens[lens.len() - 1].max(1e-9);
    let mut out = vec![fine[0]];
    let mut last = 0.0;
    for (i, pr) in fine.iter().enumerate().skip(1) {
        let t = lens[i] / total;
        let mut want = step;
        if let Some(a) = &p.accordion {
            want *= a.factor(t);
        }
        if p.auto_spacing {
            let w = pr.0.distance(pr.1);
            want *= if table.is_empty() {
                auto_spacing_factor(w)
            } else {
                table_factor(&table, w)
            };
        }
        if lens[i] - last >= want - 1e-9 {
            out.push(*pr);
            last = lens[i];
        }
    }
    if out.last() != fine.last() {
        out.push(fine[fine.len() - 1]);
    }
    out
}

/// The parts of a line between its sharp corners (a turn whose cosine is
/// below `corner_cos`), each `extend` mm longer
/// past each corner (not past the ends of the line).
pub fn lap_parts(line: &Polyline, extend: f64, corner_cos: f64) -> Vec<Vec<Point>> {
    let mut pts = line.points.clone();
    pts.dedup();
    if line.closed && pts.len() > 2 {
        pts.push(pts[0]);
    }
    if pts.len() < 3 {
        return vec![pts];
    }
    let mut parts: Vec<Vec<Point>> = vec![vec![pts[0]]];
    for i in 1..pts.len() - 1 {
        parts.last_mut().expect("not empty").push(pts[i]);
        let (d0, d1) = ((pts[i] - pts[i - 1]).normalized(), (pts[i + 1] - pts[i]).normalized());
        if let (Some(d0), Some(d1)) = (d0, d1)
            && d0.dot(d1) < corner_cos
        {
            parts.push(vec![pts[i]]);
        }
    }
    parts.last_mut().expect("not empty").push(pts[pts.len() - 1]);
    let n = parts.len();
    for (k, part) in parts.iter_mut().enumerate() {
        if part.len() < 2 {
            continue;
        }
        if k > 0
            && let Some(d) = (part[0] - part[1]).normalized()
        {
            part[0] += d * extend;
        }
        if k + 1 < n {
            let m = part.len();
            if let Some(d) = (part[m - 1] - part[m - 2]).normalized() {
                part[m - 1] += d * extend;
            }
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_of_the_hand_look_moves_the_needle_points() {
        let hand = |mm, along_mm, across_mm| {
            let look = emb_model::HandLook {
                along_mm,
                across_mm,
                ..Default::default()
            };
            Hand::new(mm, &look)
        };
        let line: Vec<Point> = (0..10).map(|i| Point::new(3.0 * f64::from(i), 0.0)).collect();
        for (h, moves) in [
            (hand(0.0, 0.0, 0.0), false),
            (hand(0.5, 0.0, 0.0), true),
            (hand(0.0, 0.5, 0.0), true),
            (hand(0.0, 0.0, 0.5), true),
        ] {
            let mut moved = line.clone();
            h.apply(&mut moved, 0, false);
            assert_eq!((h.moves(), moved != line), (moves, moves), "{h:?}");
        }
    }

    #[test]
    fn hash_is_even_and_the_same_each_run() {
        let v: Vec<f64> = (0..1000).map(|i| hash01(7, i)).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
        assert_eq!(hash01(7, 3), hash01(7, 3));
        assert_ne!(hash01(7, 3), hash01(8, 3));
    }

    /// P25 Milestone 4: the standard table gives the stitches of **Auto
    /// spacing** with no table; another table; wrong tables.
    #[test]
    fn a_table_sets_the_spacing_at_each_width() {
        use emb_model::DensityStep;
        let wedge = SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(60.0, 0.0)),
            rail_b: Path::new().move_to(Point::new(0.0, 0.5)).line_to(Point::new(60.0, 8.0)),
            rungs: Vec::new(),
        };
        let col = Column::new(&wedge).unwrap();
        let with = |table: Vec<DensityStep>| {
            let p = SatinParams {
                auto_spacing: true,
                spacing_table: table,
                ..SatinParams::default()
            };
            spaced_pairs(&col, &p, 0.2)
        };
        let formula = with(Vec::new());
        assert_eq!(formula, with(SatinParams::standard_table()));
        let step = |width_mm, percent| DensityStep { width_mm, percent };
        // The order of the lines does not matter; 200 % is about half the
        // pairs (the pairs are in steps of FINE_MM).
        assert_eq!(
            with(vec![step(5.0, 80.0), step(0.0, 130.0)]),
            with(vec![step(0.0, 130.0), step(5.0, 80.0)])
        );
        let (one, two) = (with(vec![step(3.0, 100.0)]).len(), with(vec![step(3.0, 200.0)]).len());
        assert!((0.45..0.62).contains(&(two as f64 / one as f64)), "{one} {two}");
        for table in [
            vec![step(0.0, 0.0)],
            vec![step(0.0, -1e300), step(0.0, 1e300)],
            vec![step(f64::NAN, f64::NAN); 5],
            vec![step(2.0, f64::INFINITY); 100_000],
        ] {
            let n = with(table).len();
            assert!((30..1500).contains(&n), "{n}");
        }
    }

    #[test]
    fn hand_moves_inner_points_only() {
        let mut pts: Vec<Point> = (0..10).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let before = pts.clone();
        hand(&mut pts, 0.5, 1, false);
        assert_eq!(pts[0], before[0]);
        assert_eq!(pts[9], before[9]);
        assert!(pts.iter().zip(&before).all(|(a, b)| a.distance(*b) <= 0.5 + 1e-9));
        assert!(pts.iter().zip(&before).filter(|(a, b)| a.distance(**b) > 0.01).count() > 5);
    }

    #[test]
    fn lap_parts_overlap_at_corners() {
        let line = Polyline {
            points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0)],
            closed: false,
        };
        let parts = lap_parts(&line, 1.5, emb_model::CornerLimits::default().corner_cos());
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], vec![Point::new(0.0, 0.0), Point::new(11.5, 0.0)]);
        assert_eq!(parts[1], vec![Point::new(10.0, -1.5), Point::new(10.0, 10.0)]);
    }

    use emb_geom::Path;
    use emb_model::{
        Accordion, Corner, Design, FillParams, HandLook, LineBorder, ObjectKind, RunningParams, SatinGeometry,
        StitchKind, ThreadId, Underlay,
    };

    use crate::object::stitch_object;
    use crate::plan::{PlanOptions, build_plan};
    use crate::satin::satin;

    fn column(w: f64, l: f64) -> SatinGeometry {
        SatinGeometry {
            rail_a: Path::new().move_to(Point::new(0.0, 0.0)).line_to(Point::new(l, 0.0)),
            rail_b: Path::new().move_to(Point::new(0.0, w)).line_to(Point::new(l, w)),
            rungs: Vec::new(),
        }
    }

    fn plain() -> SatinParams {
        SatinParams {
            pull_compensation_mm: 0.0,
            short_stitches: false,
            underlay: Underlay::None,
            ..SatinParams::default()
        }
    }

    fn sew(g: &SatinGeometry, p: &SatinParams) -> Vec<Point> {
        satin(g, p, Point::new(-5.0, 0.0), None).unwrap()
    }

    #[test]
    fn pull_compensation_for_each_side_and_as_a_percent() {
        let p = SatinParams {
            pull_compensation_mm: 0.1,
            pull_b_mm: Some(0.4),
            pull_percent: 10.0,
            ..plain()
        };
        let pts = sew(&column(4.0, 10.0), &p);
        let (lo, hi) = pts
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.y), b.max(q.y)));
        // Rail A: 0.1 + 10 % of 4 = 0.5 out; rail B: 0.4 + 0.4 = 0.8 out.
        assert!((lo + 0.5).abs() < 1e-9 && (hi - 4.8).abs() < 1e-9, "{lo} {hi}");
    }

    #[test]
    fn jagged_edges_move_in_and_hand_moves_points() {
        let p = SatinParams {
            jagged_mm: 1.0,
            ..plain()
        };
        let pts = sew(&column(4.0, 10.0), &p);
        let inner = pts.iter().filter(|q| q.y > 0.05 && q.y < 3.95).count();
        assert!(inner > pts.len() / 2, "{inner} of {}", pts.len());
        assert!(pts.iter().all(|q| q.y >= -1e-9 && q.y <= 4.0 + 1e-9));
        // The hand effect on a running line.
        let mut d = Design::new("t");
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(20.0, 0.0)),
                params: RunningParams {
                    hand_mm: 0.4,
                    ..RunningParams::default()
                },
            },
        );
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        let off = s.runs[0].points.iter().filter(|q| q.y.abs() > 0.01).count();
        assert!(off > 3, "{off}");
        assert!(s.runs[0].points.iter().all(|q| q.y.abs() <= 0.4 + 1e-9));
    }

    #[test]
    fn auto_jump_keeps_long_satin_stitches_as_jumps() {
        let mut d = Design::new("t");
        d.add_object(
            ThreadId(0),
            ObjectKind::Satin {
                geometry: column(14.0, 5.0),
                params: SatinParams {
                    auto_jump: true,
                    ..plain()
                },
            },
        );
        let opts = PlanOptions {
            max_stitch_mm: 10.0,
            ..PlanOptions::default()
        };
        let plan = build_plan(&d, &opts, &mut crate::StitchCache::default());
        let recs = &plan.stitches.records;
        // Each 14 mm stitch is a jump to its middle, then the stitch: no
        // needle point inside the column.
        let inside = recs
            .iter()
            .filter(|r| r.kind == StitchKind::Stitch && r.pos.y > 0.5 && r.pos.y < 13.5)
            .count();
        let jumps = recs.iter().filter(|r| r.kind == StitchKind::Jump).count();
        assert!(inside <= 4, "{inside}");
        assert!(jumps > 10, "{jumps}");
    }

    #[test]
    fn spacing_effects() {
        // A half ring: inner rail radius 4, outer rail radius 10.
        let arc = |r: f64| {
            let pts: Vec<(Point, bool)> = (0..=36)
                .map(|i| {
                    let (s, c) = emb_geom::math::sin_cos_deg(f64::from(i) * 5.0);
                    (Point::new(r * c, r * s), true)
                })
                .collect();
            Path::through_points(&pts, false)
        };
        let ring = SatinGeometry {
            rail_a: arc(4.0),
            rail_b: arc(10.0),
            rungs: Vec::new(),
        };
        let n = |at: f64| {
            sew(
                &ring,
                &SatinParams {
                    spacing_at: at,
                    ..plain()
                },
            )
            .len()
        };
        // Spacing measured on the long outer rail gives more stitches.
        assert!(n(1.0) > n(0.5) && n(0.5) > n(0.0), "{} {} {}", n(0.0), n(0.5), n(1.0));
        // Accordion: the open end has fewer stitches.
        let (_, fade) = Accordion::presets().remove(0);
        let pts = sew(
            &column(3.0, 30.0),
            &SatinParams {
                accordion: Some(fade),
                ..plain()
            },
        );
        let (first, last) = (
            pts.iter().filter(|q| q.x < 10.0).count(),
            pts.iter().filter(|q| q.x > 20.0).count(),
        );
        assert!(first > 2 * last, "{first} {last}");
        // Auto spacing: a narrow column is more open than the set spacing.
        let open = sew(
            &column(1.0, 20.0),
            &SatinParams {
                auto_spacing: true,
                ..plain()
            },
        );
        assert!(open.len() < sew(&column(1.0, 20.0), &plain()).len());
    }

    #[test]
    fn cap_and_lap_corners() {
        let line = Path::new()
            .move_to(Point::new(0.0, 0.0))
            .line_to(Point::new(20.0, 0.0))
            .line_to(Point::new(20.0, 20.0));
        let mitre = SatinGeometry::from_centerline(&line, 4.0);
        let cap = SatinGeometry::from_centerline_capped(&line, 4.0);
        // The outer rail of the cap has one point more (the cut), and goes
        // less far into the corner.
        let far = |g: &SatinGeometry| g.rail_a.points().map(|p| p.x - p.y).fold(f64::NEG_INFINITY, f64::max);
        assert_eq!(cap.rail_a.points().count(), mitre.rail_a.points().count() + 1);
        assert!(far(&cap) < far(&mitre));
        // Lap: two columns that overlap at the corner.
        let mut d = Design::new("t");
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Running {
                path: line,
                params: RunningParams {
                    border: Some(LineBorder {
                        corner: Corner::Lap,
                        ..LineBorder::new(4.0, emb_model::ColumnPattern::Satin)
                    }),
                    ..RunningParams::default()
                },
            },
        );
        let o = d.object(id).unwrap();
        let s = stitch_object(o, crate::object::entry_for(o, Point::ZERO).unwrap()).unwrap();
        assert_eq!(s.runs.len(), 2);
        assert!(s.runs[0].points.iter().any(|p| p.x > 21.5));
    }

    #[test]
    fn cording_sews_a_line_then_stops_then_a_zigzag() {
        let mut d = Design::new("t");
        let id = d.add_object(
            ThreadId(0),
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 0.0)),
                params: RunningParams {
                    cording: true,
                    ..RunningParams::default()
                },
            },
        );
        let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
        assert_eq!(s.runs.len(), 2);
        assert!(s.runs[0].points.iter().all(|p| p.y == 0.0));
        assert_eq!(s.runs[1].stop, Some(crate::StopReason::PlaceCord));
        assert!(s.runs[1].points.iter().any(|p| p.y.abs() > 0.9));
    }

    /// The zigzag fits the cord: its needle points are beside it.
    #[test]
    fn the_zigzag_is_a_little_wider_than_the_cord() {
        for width in [0.5, 1.2, 4.0, 8.0] {
            let mut d = Design::new("t");
            let mut params = RunningParams {
                cording: true,
                ..RunningParams::default()
            };
            params.cord.width_mm = width;
            let path = Path::new().move_to(Point::ZERO).line_to(Point::new(60.0, 0.0));
            let id = d.add_object(ThreadId(0), ObjectKind::Running { path, params });
            let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
            let zigzag = &s.runs[1].points;
            assert!(zigzag.len() > 20);
            assert!(
                zigzag.iter().all(|p| (p.y.abs() - width / 2.0 - 0.4).abs() < 1e-6),
                "{width}"
            );
        }
    }

    /// Each part of the hand look changes one thing, the same each time.
    #[test]
    fn the_parts_of_the_hand_look() {
        let sew = |look: HandLook| {
            let mut d = Design::new("t");
            let params = RunningParams {
                stitch_length_mm: 3.0,
                hand_look: Box::new(look),
                ..RunningParams::default()
            };
            let path = Path::new().move_to(Point::ZERO).line_to(Point::new(90.0, 0.0));
            let id = d.add_object(ThreadId(0), ObjectKind::Running { path, params });
            stitch_object(d.object(id).unwrap(), Point::ZERO)
                .unwrap()
                .runs
                .remove(0)
        };
        let plain = sew(HandLook::default());
        let along = sew(HandLook {
            along_mm: 1.0,
            ..Default::default()
        });
        assert_eq!(along.points.len(), plain.points.len());
        assert!(along.points.iter().all(|p| p.y == 0.0));
        let lens: Vec<f64> = along.points.windows(2).map(|w| w[1].x - w[0].x).collect();
        assert!(lens.iter().all(|l| *l > 0.5), "no stitch goes back: {lens:?}");
        assert!(lens.iter().any(|l| *l < 2.5) && lens.iter().any(|l| *l > 3.5));
        let across = HandLook {
            across_mm: 0.5,
            ..Default::default()
        };
        let a = sew(across);
        assert!(
            a.points
                .iter()
                .zip(&plain.points)
                .all(|(p, q)| p.x == q.x && p.y.abs() <= 0.5)
        );
        assert!(a.points.iter().any(|p| p.y.abs() > 0.2));
        assert_eq!(a, sew(across), "the same each time");
        assert_ne!(a, sew(HandLook { look: 1, ..across }), "another look");
        let thick = sew(HandLook {
            thick_percent: 40.0,
            ..Default::default()
        });
        let n = thick.times.iter().filter(|t| **t == 3).count();
        assert_eq!(thick.points, plain.points);
        assert!((6..=18).contains(&n), "{n} of {}", thick.times.len());
        // Wrong values of a file do no harm.
        let bad = sew(HandLook {
            along_mm: f64::NAN,
            across_mm: 900.0,
            thick_percent: -4.0,
            look: u32::MAX,
        });
        assert!(bad.points.iter().all(|p| p.y.abs() <= 1.5));
    }

    /// Each side of a column and of the rows of a fill has its own edge.
    #[test]
    fn a_jagged_edge_for_each_side() {
        let geometry =
            SatinGeometry::from_centerline(&Path::new().move_to(Point::ZERO).line_to(Point::new(40.0, 0.0)), 8.0);
        let fill = |a: f64, b: Option<f64>| {
            let mut d = Design::new("t");
            let params = FillParams {
                angle_deg: 0.0,
                jagged_mm: a,
                jagged_b_mm: b,
                underlay: emb_model::Underlay::None,
                ..FillParams::default()
            };
            let outer = Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0)));
            let id = d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer,
                    holes: Vec::new(),
                    params,
                },
            );
            let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
            let all: Vec<Point> = s.runs.into_iter().flat_map(|r| r.points).collect();
            let near = |x: f64| all.iter().filter(|p| (p.x - x).abs() < 0.3).count();
            (near(0.0), near(20.0))
        };
        let clean = fill(0.0, None);
        let (a, b) = fill(3.0, Some(0.0));
        assert!(a < clean.0 / 2 && b >= clean.1 / 2, "{a} {b} {clean:?}");
        let (a, b) = fill(0.0, Some(3.0));
        assert!(a >= clean.0 / 2 && b < clean.1 / 2, "{a} {b} {clean:?}");
        let sides = |a: f64, b: Option<f64>| {
            let p = SatinParams {
                split_mm: 12.0,
                jagged_mm: a,
                jagged_b_mm: b,
                underlay: emb_model::Underlay::None,
                ..SatinParams::default()
            };
            let pts = crate::satin::satin(&geometry, &p, Point::ZERO, None).unwrap();
            let side = |up: bool| {
                let ys: Vec<f64> = pts
                    .iter()
                    .map(|q| if up { q.y } else { -q.y })
                    .filter(|y| *y > 0.5)
                    .collect();
                ys.iter().sum::<f64>() / ys.len() as f64
            };
            (side(true) < 3.4, side(false) < 3.4)
        };
        let one = sides(3.0, Some(0.0));
        let other = sides(0.0, Some(3.0));
        assert!(
            one.0 != one.1 && other.0 != other.1 && one.0 == other.1,
            "{one:?} {other:?}"
        );
    }

    #[test]
    fn fill_effects() {
        let square = |params: FillParams| {
            let mut d = Design::new("t");
            let id = d.add_object(
                ThreadId(0),
                ObjectKind::Fill {
                    outer: Path::rect(emb_geom::BBox::new(Point::ZERO, Point::new(20.0, 20.0))),
                    holes: Vec::new(),
                    params: FillParams {
                        angle_deg: 0.0,
                        ..params
                    },
                },
            );
            let s = stitch_object(d.object(id).unwrap(), Point::ZERO).unwrap();
            s.runs.into_iter().flat_map(|r| r.points).collect::<Vec<Point>>()
        };
        let rows = |pts: &[Point]| {
            let mut ys: Vec<i64> = pts.iter().map(|p| (p.y * 100.0).round() as i64).collect();
            ys.sort_unstable();
            ys.dedup();
            ys.len()
        };
        let none = || FillParams {
            underlay: Underlay::None,
            ..FillParams::default()
        };
        let plain = square(none());
        let (_, fade) = Accordion::presets().remove(0);
        let open = square(FillParams {
            accordion: Some(fade),
            ..none()
        });
        assert!(rows(&open) * 2 < rows(&plain), "{} {}", rows(&open), rows(&plain));
        let jagged = square(FillParams {
            jagged_mm: 1.5,
            ..none()
        });
        let short_ends = jagged.iter().filter(|p| p.x > 0.05 && p.x < 1.5).count();
        assert!(short_ends > 10, "{short_ends}");
        // Double underlay: two tatami layers that cross.
        let double = square(FillParams {
            underlay: Underlay::Double,
            ..FillParams::default()
        });
        assert!(double.len() > plain.len());
    }
}
