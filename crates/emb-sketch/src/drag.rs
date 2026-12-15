//! Drags that do not jump (sketch robustness plan, Milestone 6,
//! ADR 0229).
//!
//! A drag tries the whole move in one solve first. If that solve fails,
//! collapses, turns an orientation over or takes an arc round through its
//! own start, the points go along the move in steps, each solved from the
//! one before; a step that fails is halved, and the drag stops at the last
//! good step. Where the pointer is out of reach, the points then go toward
//! it in short moves that the solver puts back onto the constraints: the
//! sketch slides along its free motions to the place nearest to the
//! pointer.
//!
//! Ported from SolidCraft (MIT OR Apache-2.0),
//! `crates/engine/src/cmd/sketch_drag.rs` (`STEP_FRACTION`, `MIN_STEP`,
//! `MAX_STEPS`, `HALVINGS`, `SWEEP_EPS`, the plan of the steps and
//! `smallest_size`) and `crates/sketch/src/cursor.rs`
//! (`move_point_towards`: its `MAX_STEPS`), at commit
//! 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: a step toward the
//! pointer is a short move that our weighted solve puts back onto the
//! constraints (the weighted solve gives the smallest change of the
//! other parts), not an explicit step in the null space. The
//! orientations are those of `orient.rs`, measured with the sense that
//! each line has in the last good step (a line that goes back through its
//! other end keeps its sense; our own addition).

use std::collections::BTreeSet;

use emb_geom::Point;

use crate::equations::Layout;
use crate::orient::{Kept, Senses, senses, senses_after};
use crate::solve::SolveReport;
use crate::{Constraint, ConstraintId, Geometry, PointId, Sketch};

/// A step of a drag is at most this part of the smallest length or
/// radius that the constraints set (`STEP_FRACTION`).
const STEP_FRACTION: f64 = 0.25;

/// The shortest step, mm (`MIN_STEP`).
const MIN_STEP: f64 = 1e-3;

/// The most steps of one drag along the move (`MAX_STEPS`).
const MAX_STEPS: usize = 64;

/// The most halvings of a step that fails (`HALVINGS`).
const HALVINGS: usize = 16;

/// The most moves toward a pointer out of reach (`MAX_STEPS` of
/// `move_point_towards`).
const TOWARD_STEPS: usize = 96;

/// A move toward the pointer is kept if it gets at least this much nearer,
/// mm.
const NEARER: f64 = 1e-6;

/// The smallest length, distance or radius that a driving constraint
/// sets, or the size of the sketch when there is none.
fn smallest_size(s: &Sketch) -> f64 {
    let mut out = f64::INFINITY;
    for c in s.constraints.iter().filter(|c| !c.driven) {
        let v = match c.constraint {
            Constraint::Distance { mm, .. }
            | Constraint::Length { mm, .. }
            | Constraint::Radius { mm, .. }
            | Constraint::LineDistance { mm, .. } => mm.abs(),
            Constraint::Diameter { mm, .. } => mm.abs() / 2.0,
            _ => continue,
        };
        if v > MIN_STEP {
            out = out.min(v);
        }
    }
    if out.is_finite() {
        return out;
    }
    let bbox = emb_geom::BBox::from_points(s.points.iter().map(|q| q.pos));
    bbox.map_or(10.0, |b| b.min.distance(b.max).max(MIN_STEP))
}

/// An arc whose sweep gets this near (radians) to 0 or to a whole turn ran
/// into its own start (`SWEEP_EPS`).
const SWEEP_EPS: f64 = 1e-6;

/// The sweep of each arc (counterclockwise from its start), in radians.
fn sweeps(s: &Sketch) -> Vec<(crate::CurveId, f64)> {
    s.curves
        .iter()
        .filter_map(|c| match c.geometry {
            Geometry::Arc { center, start, end, .. } => {
                let (m, a, b) = (s.point(center)?, s.point(start)?, s.point(end)?);
                let (u, v) = (a - m, b - m);
                let t = emb_geom::math::atan2(u.cross(v), u.dot(v));
                Some((c.id, if t <= 0.0 { t + std::f64::consts::TAU } else { t }))
            }
            _ => None,
        })
        .collect()
}

/// True if an arc of `now` went round through its own start or end since
/// the sweeps `before` (of the last good step): its sweep changed by half
/// a turn or more, or it got to 0 or a whole turn (`sweep_wrapped`).
fn swept_over(before: &[(crate::CurveId, f64)], now: &Sketch) -> bool {
    let after = sweeps(now);
    let clear = |t: f64| (SWEEP_EPS..=std::f64::consts::TAU - SWEEP_EPS).contains(&t);
    before.iter().any(|(id, a)| {
        after
            .iter()
            .find(|(k, _)| k == id)
            .is_some_and(|(_, b)| (b - a).abs() >= std::f64::consts::PI - SWEEP_EPS || (clear(*a) && !clear(*b)))
    })
}

/// True if an arc of `now` ran into its own start since `before`: its
/// sweep was clear of 0 and of a whole turn, and is not now. (The fuzz
/// test of the robustness plan uses it on a whole drag.)
#[cfg(test)]
pub(crate) fn ran_into_start(before: &Sketch, now: &Sketch) -> bool {
    let after = sweeps(now);
    let clear = |t: f64| (SWEEP_EPS..=std::f64::consts::TAU - SWEEP_EPS).contains(&t);
    sweeps(before)
        .iter()
        .any(|(id, a)| clear(*a) && after.iter().any(|(k, b)| k == id && !clear(*b)))
}

/// What a drag must keep: the orientations of the sketch where the drag
/// starts (measured with the senses of the lines in the last good step),
/// and the sweeps of the arcs of the last good step.
pub(crate) struct DragChecks {
    kept: Kept,
    senses: Senses,
    sweeps: Vec<(crate::CurveId, f64)>,
    /// The constraints that are not true where the drag starts (a sketch
    /// of an older file): a group of them that does not solve gets back
    /// its values and does not stop the drag (ADR 0225).
    untrue: BTreeSet<ConstraintId>,
}

impl DragChecks {
    pub(crate) fn of(start: &Sketch) -> DragChecks {
        DragChecks {
            kept: Kept::of(start),
            senses: senses(start),
            sweeps: sweeps(start),
            untrue: start.untrue().into_iter().collect(),
        }
    }

    /// True if `now` is a good result of a solve with report `r`.
    pub(crate) fn hold(&self, now: &Sketch, r: &SolveReport) -> bool {
        crate::solve::holds_with(now, r, &self.untrue) && !self.turned(now)
    }

    /// True if `now` turned an orientation over or took an arc round
    /// through its own start.
    pub(crate) fn turned(&self, now: &Sketch) -> bool {
        !self.kept.flipped_in(now, Some(&self.senses)).is_empty() || swept_over(&self.sweeps, now)
    }

    /// `now` is the last good step: the senses of its lines and the
    /// sweeps of its arcs are the ones that the next step keeps.
    pub(crate) fn accept(&mut self, now: &Sketch) {
        self.senses = senses_after(&self.senses, now);
        self.sweeps = sweeps(now);
    }

    /// True if `to` is on the same branch of solutions as `from` (our own
    /// check, not a port): the sketch halfway between them, each point and
    /// radius at its middle, solves back near the middle (with `solve`,
    /// the dragged points of `moves` at their middles; `held`: the solve
    /// holds them there). Where the constraints have two separate
    /// solutions (a point at a distance from two fixed points), a move from
    /// one to the other is a jump: from the middle the solve goes to one of
    /// them or fails. Along a free motion the middle is near the way, and
    /// the solve stays near it. A move that makes a constraint true that
    /// was not true in `from` (Scale changes the dimensions, then drags)
    /// has no branch to keep.
    pub(crate) fn continuous(
        &self,
        from: &Sketch,
        to: &Sketch,
        moves: &[(PointId, Point)],
        solve: &MoveSolve,
        held: bool,
    ) -> bool {
        let after: BTreeSet<ConstraintId> = to.untrue().into_iter().collect();
        if from.untrue().iter().any(|c| !after.contains(c)) {
            return true;
        }
        let (la, lb) = (Layout::of(from), Layout::of(to));
        if la.vars != lb.vars {
            return false;
        }
        let span = la.x.iter().zip(&lb.x).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        if span <= MIN_STEP {
            return true;
        }
        let middle: Vec<f64> = la.x.iter().zip(&lb.x).map(|(a, b)| 0.5 * (a + b)).collect();
        let mut m = from.clone();
        la.write_back(&middle, &mut m);
        // A line that the move takes through its other end (it turns
        // round) has no length halfway: the middle shows nothing there.
        let length = |s: &Sketch, l: crate::CurveId| match s.curve(l).map(|c| c.geometry) {
            Some(Geometry::Line { a, b }) => s.point(a).zip(s.point(b)).map_or(0.0, |(p, q)| p.distance(q)),
            _ => f64::INFINITY,
        };
        if m.curves
            .iter()
            .any(|c| length(&m, c.id) < MIN_STEP && length(from, c.id) >= MIN_STEP && length(to, c.id) >= MIN_STEP)
        {
            return true;
        }
        let targets: Vec<(PointId, Point)> = moves.iter().filter_map(|(p, _)| Some((*p, m.point(*p)?))).collect();
        let r = solve(&mut m, &targets);
        if !crate::solve::holds_with(&m, &r, &self.untrue) || (held && !at_places(&m, &targets)) {
            return false;
        }
        let back = Layout::of(&m).x;
        let off = back.iter().zip(&middle).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        off <= CONTINUOUS * span
    }
}

/// A solve of the sketch with the dragged points moved to their places.
pub(crate) type MoveSolve<'a> = dyn Fn(&mut Sketch, &[(PointId, Point)]) -> SolveReport + 'a;

/// A move is continuous if the sketch halfway solves back to within this
/// part of the move (the largest change of a value) from the middle.
const CONTINUOUS: f64 = 0.25;

/// True if the points of `moves` are at their places in `s` (a held solve
/// that did not solve leaves them where they were).
pub(crate) fn at_places(s: &Sketch, moves: &[(PointId, Point)]) -> bool {
    moves
        .iter()
        .all(|(p, to)| s.point(*p).is_some_and(|q| q.distance(*to) <= 1e-6))
}

/// The places of the dragged points a part `t` of the way.
fn moves_at(from: &[(PointId, Point)], to: &[(PointId, Point)], t: f64) -> Vec<(PointId, Point)> {
    from.iter()
        .zip(to)
        .map(|((p, a), (_, b))| (*p, *a + (*b - *a) * t))
        .collect()
}

/// The plan of a drag that the whole move in one solve does not do: steps
/// along the move, then moves toward the pointer. `held` solves with the
/// points held at their places; `weighted` with a large weight on them.
/// Returns the last good sketch and whether the points got to the
/// pointer.
pub(crate) fn in_steps(
    start: &Sketch,
    to: &[(PointId, Point)],
    checks: &mut DragChecks,
    held: &MoveSolve,
    weighted: &MoveSolve,
) -> (Sketch, SolveReport, bool) {
    let from: Vec<(PointId, Point)> = to
        .iter()
        .filter_map(|(p, _)| start.point(*p).map(|q| (*p, q)))
        .collect();
    let length = from
        .iter()
        .zip(to)
        .map(|((_, a), (_, b))| a.distance(*b))
        .fold(0.0, f64::max);
    let step = (STEP_FRACTION * smallest_size(start)).max(MIN_STEP);
    let n = ((length / step).ceil() as usize).clamp(1, MAX_STEPS);
    let mut cur = start.clone();
    let mut last: Option<SolveReport> = None;
    let (mut t, mut h, mut halvings) = (0.0_f64, 1.0 / n as f64, 0usize);
    while t < 1.0 - 1e-12 {
        let next = (t + h).min(1.0);
        let mut trial = cur.clone();
        let places = moves_at(&from, to, next);
        let r = held(&mut trial, &places);
        if checks.hold(&trial, &r) && at_places(&trial, &places) && checks.continuous(&cur, &trial, &places, held, true)
        {
            checks.accept(&trial);
            cur = trial;
            last = Some(r);
            t = next;
            // After a good step, the step can be larger again.
            h = (2.0 * h).min(1.0 / n as f64);
        } else if halvings < HALVINGS && h * length > MIN_STEP {
            h /= 2.0;
            halvings += 1;
        } else {
            break;
        }
    }
    // The report of a drag in which no step was good: the sketch is as
    // it was.
    let none = |s: &Sketch| SolveReport {
        converged: s.untrue().is_empty(),
        restored: true,
        ..SolveReport::solved()
    };
    if t >= 1.0 - 1e-12 {
        let r = last.unwrap_or_else(|| none(&cur));
        return (cur, r, true);
    }
    // Out of reach: moves toward the pointer, each put back onto the
    // constraints by the weighted solve: the whole way first, else a
    // step. The sketch slides along its free motions while it gets
    // nearer.
    let left_of = |s: &Sketch| {
        to.iter()
            .filter_map(|(p, b)| s.point(*p).map(|a| a.distance(*b)))
            .fold(0.0, f64::max)
    };
    for _ in 0..TOWARD_STEPS {
        let left = left_of(&cur);
        if left <= MIN_STEP {
            break;
        }
        let here: Vec<(PointId, Point)> = from
            .iter()
            .filter_map(|(p, _)| cur.point(*p).map(|q| (*p, q)))
            .collect();
        let mut moved = false;
        for f in [1.0, (step / left).min(1.0)] {
            let mut trial = cur.clone();
            let r = weighted(&mut trial, &moves_at(&here, to, f));
            if checks.hold(&trial, &r)
                && left - left_of(&trial) > NEARER
                && checks.continuous(&cur, &trial, &moves_at(&here, to, f), weighted, false)
            {
                checks.accept(&trial);
                cur = trial;
                last = Some(r);
                moved = true;
                break;
            }
            if f >= 1.0 && step >= left {
                break;
            }
        }
        if !moved {
            break;
        }
    }
    let reached = left_of(&cur) <= MIN_STEP;
    let r = last.unwrap_or_else(|| none(&cur));
    (cur, r, reached)
}
