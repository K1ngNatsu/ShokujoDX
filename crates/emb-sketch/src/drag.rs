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
//! other end keeps its sense; our own addition). The levels of parts that
//! a drag keeps (`keep_levels`, ADR 0230) are our own work, not a port.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use emb_geom::Point;

use crate::equations::{Equation, Layout};
use crate::orient::{Kept, Senses, senses, senses_after};
use crate::solve::SolveReport;
use crate::{Constraint, ConstraintId, CurveId, Geometry, PointId, Sketch};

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

/// A part that a drag keeps (ADR 0230): a point on a straight line that
/// does not move (an end of a line whose line stays), the direction of a
/// line, a point that does not move, or a radius that does not change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Keep {
    /// The point stays on the straight line through `at` square to the
    /// unit vector `normal`.
    OnLine { point: PointId, at: Point, normal: Point },
    /// The line from `a` to `b` keeps the direction of the unit vector
    /// `dir` (or the opposite one).
    Direction { a: PointId, b: PointId, dir: Point },
    /// The point stays at `at`.
    At { point: PointId, at: Point },
    /// The radius of the circle or arc stays `r`.
    Radius { curve: CurveId, r: f64 },
}

/// The number of steps from the dragged points at which the levels of a
/// drag start to keep parts (ADR 0230): from step 1 to this step, each with
/// the four kinds of [`Hold`].
const KEEP_LEVELS: usize = 3;

/// A part of a sketch for the keeps of a drag: a curve, or a point that
/// is on no curve.
#[derive(Debug, Clone, Copy)]
enum Part {
    Curve(CurveId),
    Point(PointId),
}

fn is_line(s: &Sketch, c: CurveId) -> bool {
    matches!(s.curve(c).map(|c| c.geometry), Some(Geometry::Line { .. }))
}

/// How much of a part a level of a drag keeps (ADR 0230).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hold {
    /// All of it: a line its straight line, a circle or an arc its center
    /// and radius.
    All,
    /// A line only its direction, if a constraint sets it (horizontal,
    /// vertical, parallel, perpendicular, collinear, angle); the other
    /// parts all.
    Directions,
    /// No line; the other parts all.
    NoLines,
    /// Only the centers of circles and arcs, and the points on no curve.
    Centers,
}

/// The keeps of a drag of the points `moved`, level by level (ADR 0230).
/// The parts of the sketch are its curves and the points that are on no
/// curve; two parts are next to each other when they share a point or a
/// constraint. A part that has a moved point is at step 0, a part next to
/// one at step 1, and so on. The levels keep the parts at step `k` or
/// more, for `k` from 1: first all of them (a line its straight line, so
/// its ends can slide along it; a circle or an arc its center and radius;
/// a spline piece and a point all their points), then only the directions
/// of the lines whose direction a constraint sets, then no lines, then
/// only the centers of the circles and arcs. A level that keeps the same
/// as the one before is not given. So a corner of a rectangle dragged out
/// moves only the two sides at the corner, a rectangle from its center
/// grows round its center, a slot dragged at one end turns round its other
/// end, and a polygon on a construction circle turns and grows round its
/// center.
///
/// The steps are counted on a graph with a node for each part and a node
/// for each shared point, each constraint and each pattern: a part is next
/// to the nodes of its points and constraints (half a step), so a point
/// or a constraint of many parts gives as many edges, not their square
/// (the audit of 2026-12-15). The curves of a pattern (its source and its
/// copies, ADR 0231) are at one step: they move together. Other curves at
/// a point of a pattern are not (the audit: a rectangle with a pattern of
/// one side was all at step 0, and its drag kept nothing).
pub(crate) fn keep_levels(s: &Sketch, moved: &[PointId]) -> Vec<Vec<Keep>> {
    let mut parts: Vec<Part> = s.curves.iter().map(|c| Part::Curve(c.id)).collect();
    let mut of_point: BTreeMap<PointId, Vec<usize>> = BTreeMap::new();
    for (i, c) in s.curves.iter().enumerate() {
        for p in c.points() {
            of_point.entry(p).or_default().push(i);
        }
    }
    for p in &s.points {
        if let std::collections::btree_map::Entry::Vacant(e) = of_point.entry(p.id) {
            e.insert(vec![parts.len()]);
            parts.push(Part::Point(p.id));
        }
    }
    let of_curve: BTreeMap<CurveId, usize> = s.curves.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    // The graph: the parts, then a node for each group of parts (a point,
    // a constraint), then one for each pattern. `half` edges are half a
    // step; `same` edges (a pattern and its curves) are no step.
    let n = parts.len();
    let mut half: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut same: Vec<Vec<usize>> = vec![Vec::new(); n];
    let hub = |half: &mut Vec<Vec<usize>>, group: &[usize]| {
        let h = half.len();
        half.push(group.to_vec());
        for &i in group {
            half[i].push(h);
        }
    };
    for group in of_point.values().filter(|g| g.len() > 1) {
        hub(&mut half, group);
    }
    for c in s.constraints.iter().filter(|c| !c.driven) {
        let mut group: Vec<usize> = c
            .constraint
            .curves()
            .iter()
            .filter_map(|x| of_curve.get(x).copied())
            .collect();
        for p in c.constraint.points() {
            group.extend(of_point.get(&p).into_iter().flatten().copied());
        }
        group.sort_unstable();
        group.dedup();
        if group.len() > 1 {
            hub(&mut half, &group);
        }
    }
    same.resize(half.len(), Vec::new());
    for pattern in &s.patterns {
        let group: Vec<usize> = pattern
            .curves()
            .iter()
            .filter_map(|c| of_curve.get(c).copied())
            .collect();
        let h = half.len();
        half.push(Vec::new());
        same.push(group.clone());
        for i in group {
            same[i].push(h);
        }
    }
    // The steps from the parts of the moved points, in half steps (a 0-1
    // breadth-first search).
    let mut dist: Vec<Option<usize>> = vec![None; half.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for p in moved {
        for &i in of_point.get(p).into_iter().flatten() {
            if dist[i].is_none() {
                dist[i] = Some(0);
                queue.push_back(i);
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = dist[i].unwrap_or(0);
        for &j in &same[i] {
            if dist[j].is_none_or(|e| e > d) {
                dist[j] = Some(d);
                queue.push_front(j);
            }
        }
        for &j in &half[i] {
            if dist[j].is_none_or(|e| e > d + 1) {
                dist[j] = Some(d + 1);
                queue.push_back(j);
            }
        }
    }
    let step: Vec<Option<usize>> = dist[..n].iter().map(|d| d.map(|d| d.div_ceil(2))).collect();
    // The lines whose direction a constraint sets.
    let turned: BTreeSet<CurveId> = s
        .constraints
        .iter()
        .filter(|c| !c.driven)
        .filter(|c| {
            matches!(
                c.constraint,
                Constraint::Horizontal { .. }
                    | Constraint::Vertical { .. }
                    | Constraint::Parallel { .. }
                    | Constraint::Perpendicular { .. }
                    | Constraint::Collinear { .. }
                    | Constraint::Angle { .. }
            )
        })
        .flat_map(|c| c.constraint.curves())
        .collect();
    let mut levels: Vec<Vec<Keep>> = Vec::new();
    for k in 1..=KEEP_LEVELS {
        let far: Vec<Part> = (0..parts.len())
            .filter(|i| step[*i].is_some_and(|d| d >= k))
            .map(|i| parts[i])
            .collect();
        if far.is_empty() {
            break;
        }
        for hold in [Hold::All, Hold::Directions, Hold::NoLines, Hold::Centers] {
            let keeps: Vec<Keep> = far
                .iter()
                .filter(|p| {
                    hold != Hold::Directions || !matches!(p, Part::Curve(c) if is_line(s, *c) && !turned.contains(c))
                })
                .flat_map(|p| keeps_of(s, *p, hold))
                .collect();
            let keeps = pinned(s, keeps);
            if !keeps.is_empty() && levels.last() != Some(&keeps) {
                levels.push(keeps);
            }
        }
    }
    levels
}

/// The keeps of one part as it is in `s`, as much of it as `hold` keeps.
fn keeps_of(s: &Sketch, part: Part, hold: Hold) -> Vec<Keep> {
    let at = |p: PointId| s.point(p).map(|q| Keep::At { point: p, at: q });
    let id = match part {
        Part::Point(p) => return at(p).into_iter().collect(),
        Part::Curve(id) => id,
    };
    let Some(c) = s.curve(id) else { return Vec::new() };
    match (c.geometry, hold) {
        (Geometry::Line { .. }, Hold::NoLines | Hold::Centers) | (Geometry::Bezier { .. }, Hold::Centers) => Vec::new(),
        (Geometry::Line { a, b }, _) => {
            let (Some(pa), Some(pb)) = (s.point(a), s.point(b)) else {
                return Vec::new();
            };
            match ((pb - pa).normalized(), hold) {
                (Some(d), Hold::Directions) => vec![Keep::Direction { a, b, dir: d }],
                (Some(d), _) => [a, b]
                    .map(|point| Keep::OnLine {
                        point,
                        at: pa,
                        normal: d.perp(),
                    })
                    .to_vec(),
                (None, _) => [a, b].into_iter().filter_map(at).collect(),
            }
        }
        (Geometry::Circle { center, radius } | Geometry::Arc { center, radius, .. }, _) => {
            let r = (hold != Hold::Centers).then_some(Keep::Radius { curve: id, r: radius });
            at(center).into_iter().chain(r).collect()
        }
        (Geometry::Bezier { start, c1, c2, end }, _) => [start, c1, c2, end].into_iter().filter_map(at).collect(),
    }
}

/// The keeps `keeps` with each point on two kept straight lines that
/// cross held at its place: it cannot slide.
fn pinned(s: &Sketch, keeps: Vec<Keep>) -> Vec<Keep> {
    let mut normals: BTreeMap<PointId, Vec<Point>> = BTreeMap::new();
    for k in &keeps {
        if let Keep::OnLine { point, normal, .. } = *k {
            normals.entry(point).or_default().push(normal);
        }
    }
    let pins: BTreeSet<PointId> = normals
        .into_iter()
        .filter(|(_, n)| n.iter().any(|a| n.iter().any(|b| a.cross(*b).abs() > 1e-6)))
        .map(|(p, _)| p)
        .collect();
    let mut out: Vec<Keep> = keeps
        .into_iter()
        .filter(|k| !matches!(k, Keep::OnLine { point, .. } if pins.contains(point)))
        .collect();
    out.extend(
        pins.iter()
            .filter_map(|p| s.point(*p).map(|at| Keep::At { point: *p, at })),
    );
    out
}

/// The variables that the keeps `keeps` hold: the points kept at their
/// places and the radii that stay. A solve does not change them (ADR 0230).
pub(crate) fn frozen(keeps: &[Keep], l: &Layout) -> BTreeMap<usize, f64> {
    let mut out = BTreeMap::new();
    for k in keeps {
        match *k {
            Keep::At { point, at } => {
                if let Some(i) = l.point(point) {
                    out.insert(i, at.x);
                    out.insert(i + 1, at.y);
                }
            }
            Keep::Radius { curve, r } => {
                if let Some(i) = l.radius_var(curve) {
                    out.insert(i, r);
                }
            }
            Keep::OnLine { .. } | Keep::Direction { .. } => {}
        }
    }
    out
}

/// The equations of the keeps `keeps` that slide (no constraint owns
/// them); the others are in [`frozen`].
pub(crate) fn keep_equations(keeps: &[Keep], l: &Layout) -> Vec<Equation> {
    let mut out = Vec::new();
    for k in keeps {
        match *k {
            Keep::OnLine { point, at, normal } => {
                let Some(i) = l.point(point) else { continue };
                out.push(Equation {
                    owner: None,
                    vars: vec![i, i + 1],
                    f: Box::new(move |x| normal.x * (x[i] - at.x) + normal.y * (x[i + 1] - at.y)),
                });
            }
            Keep::Direction { a, b, dir } => {
                let (Some(i), Some(j)) = (l.point(a), l.point(b)) else {
                    continue;
                };
                out.push(Equation {
                    owner: None,
                    vars: vec![i, i + 1, j, j + 1],
                    f: Box::new(move |x| dir.x * (x[j + 1] - x[i + 1]) - dir.y * (x[j] - x[i])),
                });
            }
            Keep::At { .. } | Keep::Radius { .. } => {}
        }
    }
    out
}
