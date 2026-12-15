//! Orientations that the constraints leave open, and value edits that
//! keep them (sketch robustness plan, Milestone 4, ADR 0227).
//!
//! A triangle of three distances has two solutions, its mirror image too;
//! so has a circle that touches a line (on one side or on the other), a
//! distance between two points on one line (forward or back), and a line
//! that touches an arc at its end (it goes on from the arc, or back over
//! it). A solve that goes from one to the other turns the shape over: a
//! value edit must not do that.
//!
//! Ported from SolidCraft (MIT OR Apache-2.0), `crates/sketch/src/solver.rs`
//! (`Orient`, `offset`, `reference_orientation`, `orients`, `ValueEdit`,
//! `continue_values`, `solve_in_steps`, `tangent_sense`, `arc_senses`), at
//! commit 614710fde88ceef857150bfd9dd4f3b49eb6ce0f. Changed: our sketch
//! model (ids, `Constraint`); the orientations of signed constraints
//! (horizontal and vertical distances, a distance to a line) are not
//! needed, as their equations keep the side; nested circles and a circle
//! that touches a line with no shared end keep their side in their
//! equations (`equations.rs`); a fold names the constraints that set the
//! orientation, with the dimensions of the arc of a fillet.

use std::collections::{BTreeMap, BTreeSet};

use emb_geom::{Point, math};

use crate::solve::{Refusal, SolveReport};
use crate::{Constraint, ConstraintId, Curve, CurveId, Geometry, PointId, Sketch};

/// An orientation that the constraints leave open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Orient {
    /// The turn of three points that distances or lengths join two by two
    /// (coincident points are one).
    Turn([PointId; 3]),
    /// Which way along line `l` the point `q` is from `p` (a distance
    /// between two points on the line).
    Along(PointId, PointId, CurveId),
    /// Which side of line `l` the center `c` of the circle or arc
    /// `round` that touches it is on.
    OfLine(PointId, CurveId, CurveId),
    /// A line that touches an arc at the end `p` of the arc: it goes on in
    /// the direction of the arc (+), or back over it (−).
    Sense { arc: CurveId, line: CurveId, end: PointId },
}

/// A reference orientation must be clear: an offset of at least this part
/// of its size (for a triangle, a height of 1/1000 of its longest side).
/// Nearer to flat, the noise of the solver decides the sign. The value of
/// SolidCraft (`ORIENTED`).
const ORIENTED: f64 = 1e-3;

/// Sub-steps of a value edit: the smallest is 1/64 of the edit
/// (`SUBSTEPS`).
const SUBSTEPS: usize = 64;

/// The Newton steps that the sub-steps of one edit can use together: four
/// times the steps of one solve (`CONTINUATION_ITERS`).
const CONTINUATION_STEPS: usize = 4 * crate::solve::MAX_STEPS;

/// The numbers of whole steps that a value edit tries after the sub-steps
/// (`EDIT_STEPS`).
const EDIT_STEPS: [usize; 4] = [2, 4, 8, 16];

/// The most triangles that one edit checks (`MAX_TRIPLES`), and the most
/// pairs of neighbors read to find them (`MAX_TRIPLE_WORK`).
const MAX_TRIPLES: usize = 1024;
const MAX_TRIPLE_WORK: usize = 100_000;

fn line_ends(s: &Sketch, l: CurveId) -> Option<(PointId, PointId)> {
    match s.curve(l)?.geometry {
        Geometry::Line { a, b } => Some((a, b)),
        _ => None,
    }
}

fn round_of(s: &Sketch, c: CurveId) -> Option<(PointId, f64)> {
    match s.curve(c)?.geometry {
        Geometry::Circle { center, radius } | Geometry::Arc { center, radius, .. } => Some((center, radius)),
        _ => None,
    }
}

/// The direction of each line (from its first end to its second).
pub(crate) type Senses = BTreeMap<CurveId, Point>;

/// The directions of the lines of `s`.
pub(crate) fn senses(s: &Sketch) -> Senses {
    s.curves
        .iter()
        .filter_map(|c| {
            let (a, b) = line_ends(s, c.id)?;
            Some((c.id, s.point(b)? - s.point(a)?))
        })
        .collect()
}

/// The directions of the lines of `now`, each turned to agree with its
/// direction in `was` (a line that went back through its other end keeps
/// its sense); a line of no length keeps the one of `was`.
pub(crate) fn senses_after(was: &Senses, now: &Sketch) -> Senses {
    senses(now)
        .into_iter()
        .map(|(l, d)| match was.get(&l) {
            Some(w) if d.length() <= 0.0 => (l, *w),
            Some(w) if d.dot(*w) < 0.0 => (l, -d),
            _ => (l, d),
        })
        .collect()
}

/// The signed offset of an orientation and the size that it is measured
/// against. With `sense`, a line whose direction goes against its sense
/// is measured in its sense (a drag, ADR 0229).
fn offset(s: &Sketch, o: Orient) -> Option<(f64, f64)> {
    offset_in(s, o, None)
}

fn offset_in(s: &Sketch, o: Orient, sense: Option<&Senses>) -> Option<(f64, f64)> {
    let p = |id: PointId| s.point(id);
    let along = |l: CurveId, d: Point| match sense.and_then(|m| m.get(&l)) {
        Some(w) if d.dot(*w) < 0.0 => -d,
        _ => d,
    };
    match o {
        Orient::Turn([a, b, c]) => {
            let (pa, pb, pc) = (p(a)?, p(b)?, p(c)?);
            let size = pa.distance(pb).max(pa.distance(pc)).max(pb.distance(pc));
            let d = pb - pa;
            let len = d.length();
            (len > 0.0).then(|| (d.cross(pc - pa) / len, size))
        }
        Orient::Along(a, b, l) => {
            let (la, lb) = line_ends(s, l)?;
            let d = along(l, p(lb)? - p(la)?);
            let len = d.length();
            let v = p(b)? - p(a)?;
            (len > 0.0).then(|| (d.dot(v) / len, v.length()))
        }
        Orient::OfLine(c, l, round) => {
            let (la, lb) = line_ends(s, l)?;
            let (a, d) = (p(la)?, along(l, p(lb)? - p(la)?));
            let len = d.length();
            let r = round_of(s, round).map_or(len, |(_, r)| r);
            let pc = p(c)?;
            (len > 0.0).then(|| (d.cross(pc - a) / len, r))
        }
        Orient::Sense { arc, line, end } => {
            let Geometry::Arc {
                center,
                start,
                end: arc_end,
                ..
            } = s.curve(arc)?.geometry
            else {
                return None;
            };
            let (la, lb) = line_ends(s, line)?;
            let far = if la == end || s.joined(la).contains(&end) {
                lb
            } else if lb == end || s.joined(lb).contains(&end) {
                la
            } else {
                return None;
            };
            // The arc goes counterclockwise from its start to its end.
            let outward = if end == arc_end {
                1.0
            } else if end == start {
                -1.0
            } else {
                return None;
            };
            let r = p(end)? - p(center)?;
            let along = Point::new(-r.y, r.x);
            let leaving = p(far)? - p(end)?;
            let size = along.length() * leaving.length();
            Some((along.dot(leaving) * outward / size.max(f64::MIN_POSITIVE), 1.0))
        }
    }
}

/// The sign of an orientation where it is clear (a reference), else
/// `None`.
fn reference(s: &Sketch, o: Orient) -> Option<f64> {
    offset(s, o)
        .filter(|(d, size)| d.abs() > ORIENTED * size)
        .map(|(d, _)| d.signum())
}

/// The sign of an orientation now; `None` where it is too near to 0.
fn sign_now(s: &Sketch, o: Orient, sense: Option<&Senses>) -> Option<f64> {
    offset_in(s, o, sense)
        .filter(|(d, size)| d.abs() > 1e-9 * size.max(1.0))
        .map(|(d, _)| d.signum())
}

/// The orientations that the constraints of `s` leave open, each with the
/// constraints that set it.
pub(crate) fn orients(s: &Sketch) -> Vec<(Orient, Vec<ConstraintId>)> {
    let mut out = Vec::new();
    let driving = || s.constraints.iter().filter(|c| !c.driven);
    // Coincident points are one corner.
    let mut parent: BTreeMap<PointId, PointId> = BTreeMap::new();
    fn find(parent: &mut BTreeMap<PointId, PointId>, p: PointId) -> PointId {
        let mut r = p;
        while let Some(&q) = parent.get(&r) {
            if q == r {
                break;
            }
            r = q;
        }
        parent.insert(p, r);
        r
    }
    for c in driving() {
        if let Constraint::Coincident { a, b } = c.constraint {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent.insert(ra, rb);
            }
        }
    }
    // The edges of the triangles: distances and lengths.
    let mut edges: Vec<(PointId, PointId, ConstraintId)> = Vec::new();
    let mut spans: Vec<(PointId, PointId, ConstraintId)> = Vec::new();
    // The lines at each point (as an end or on it).
    let mut lines_at: BTreeMap<PointId, Vec<CurveId>> = BTreeMap::new();
    for k in &s.curves {
        if let Geometry::Line { a, b } = k.geometry {
            lines_at.entry(a).or_default().push(k.id);
            lines_at.entry(b).or_default().push(k.id);
        }
    }
    for c in driving() {
        match c.constraint {
            Constraint::Distance { a, b, .. } => {
                edges.push((a, b, c.id));
                spans.push((a, b, c.id));
            }
            Constraint::Length { line, .. } => {
                if let Some((a, b)) = line_ends(s, line) {
                    edges.push((a, b, c.id));
                }
            }
            Constraint::OnCurve { point, curve } if line_ends(s, curve).is_some() => {
                lines_at.entry(point).or_default().push(curve);
            }
            Constraint::Tangent { a, b, .. } => {
                let (l, r) = if line_ends(s, a).is_some() { (a, b) } else { (b, a) };
                if line_ends(s, l).is_none() {
                    continue;
                }
                let Some((center, _)) = round_of(s, r) else { continue };
                out.push((Orient::OfLine(center, l, r), vec![c.id]));
                // A line that touches an arc at an end of the arc.
                if let Some(k) = s.curve(r)
                    && let Geometry::Arc { start, end, .. } = k.geometry
                    && !s
                        .constraints
                        .iter()
                        .any(|x| !x.driven && matches!(x.constraint, Constraint::ArcLength { curve, .. } if curve == r))
                    && let Some((la, lb)) = line_ends(s, l)
                {
                    for e in [start, end] {
                        let on = [la, lb].iter().any(|q| *q == e || s.joined(*q).contains(&e));
                        if on {
                            let mut set = vec![c.id];
                            set.extend(s.constraints.iter().filter(|x| {
                                !x.driven
                                    && matches!(x.constraint,
                                        Constraint::Radius { curve, .. } | Constraint::Diameter { curve, .. } if curve == r)
                            }).map(|x| x.id));
                            out.push((
                                Orient::Sense {
                                    arc: r,
                                    line: l,
                                    end: e,
                                },
                                set,
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // A distance between two points on one line: which way along it.
    let lines_of = |p: PointId| -> Vec<CurveId> {
        let mut v: Vec<CurveId> = lines_at.get(&p).cloned().unwrap_or_default();
        for q in s.joined(p) {
            v.extend(lines_at.get(&q).into_iter().flatten().copied());
        }
        v
    };
    for &(a, b, id) in &spans {
        let (la, lb) = (lines_of(a), lines_of(b));
        if let Some(l) = la.iter().copied().find(|l| {
            lb.contains(l) && line_ends(s, *l).is_some_and(|(x, y)| !([x, y].contains(&a) && [x, y].contains(&b)))
        }) {
            out.push((Orient::Along(a, b, l), vec![id]));
        }
    }
    // Triangles: three corners joined two by two.
    let mut adj: BTreeMap<PointId, BTreeMap<PointId, ConstraintId>> = BTreeMap::new();
    let mut rep: BTreeMap<PointId, PointId> = BTreeMap::new();
    for &(p, q, id) in &edges {
        let [a, b] = [p, q].map(|i| {
            let r = find(&mut parent, i);
            *rep.entry(r).or_insert(i)
        });
        if a != b {
            adj.entry(a).or_default().entry(b).or_insert(id);
            adj.entry(b).or_default().entry(a).or_insert(id);
        }
    }
    let (mut work, mut triangles) = (0usize, 0usize);
    for (&a, na) in &adj {
        for (&b, &ab) in na.range((std::ops::Bound::Excluded(a), std::ops::Bound::Unbounded)) {
            let Some(nb) = adj.get(&b) else { continue };
            for (&c, &ac) in na.range((std::ops::Bound::Excluded(b), std::ops::Bound::Unbounded)) {
                work += 1;
                if work > MAX_TRIPLE_WORK || triangles >= MAX_TRIPLES {
                    return out;
                }
                if let Some(&bc) = nb.get(&c) {
                    triangles += 1;
                    out.push((Orient::Turn([a, b, c]), vec![ab, bc, ac]));
                }
            }
        }
    }
    out
}

/// The orientations of `before` with their clear signs.
pub(crate) struct Kept {
    orients: Vec<(Orient, Vec<ConstraintId>, f64)>,
}

impl Kept {
    pub(crate) fn of(before: &Sketch) -> Kept {
        Kept {
            orients: orients(before)
                .into_iter()
                .filter_map(|(o, cs)| reference(before, o).map(|r| (o, cs, r)))
                .collect(),
        }
    }

    /// The constraints that set an orientation that `now` turns over.
    pub(crate) fn flipped(&self, now: &Sketch) -> Vec<ConstraintId> {
        self.flipped_in(now, None)
    }

    /// As `flipped`, with the lines measured in their senses `sense` (a
    /// drag: a line that went back through its other end is the same
    /// line, ADR 0229).
    pub(crate) fn flipped_in(&self, now: &Sketch, sense: Option<&Senses>) -> Vec<ConstraintId> {
        let mut out: Vec<ConstraintId> = Vec::new();
        for (o, cs, r) in &self.orients {
            if sign_now(now, *o, sense).is_some_and(|n| n != *r) {
                for c in cs {
                    if !out.contains(c) {
                        out.push(*c);
                    }
                }
            }
        }
        out
    }
}

/// The values of a value edit: the constraints whose value changed, with
/// the old and the new value. `None` if the change is more than new
/// values (another constraint, curve or point, or a point that moved).
pub(crate) fn value_edit(before: &Sketch, after: &Sketch) -> Option<Vec<(ConstraintId, f64, f64)>> {
    if before.constraints.len() != after.constraints.len()
        || before.curves != after.curves
        || before.points != after.points
    {
        return None;
    }
    let mut out = Vec::new();
    for (b, a) in before.constraints.iter().zip(&after.constraints) {
        if b.id != a.id || b.driven != a.driven {
            return None;
        }
        if b.constraint == a.constraint {
            continue;
        }
        let (Some(old), Some(new)) = (b.constraint.value(), a.constraint.value()) else {
            return None;
        };
        if b.constraint.with_value(new) != a.constraint {
            return None;
        }
        if !b.driven {
            out.push((a.id, old, new));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The value `t` of the way from `old` to `new`; an angle turns the short
/// way round.
fn value_at(c: &Constraint, old: f64, new: f64, t: f64) -> f64 {
    if t >= 1.0 {
        return new;
    }
    match c {
        Constraint::Angle { .. } => {
            let mut d = (new - old) % 360.0;
            if d > 180.0 {
                d -= 360.0;
            } else if d <= -180.0 {
                d += 360.0;
            }
            old + d * t
        }
        _ => old + (new - old) * t,
    }
}

/// `from` with the changed values `t` of the way to the new values.
fn at(from: &Sketch, values: &[(ConstraintId, f64, f64)], t: f64) -> Sketch {
    let mut s = from.clone();
    for (id, old, new) in values {
        if let Some(c) = s.constraints.iter_mut().find(|c| c.id == *id) {
            let v = value_at(&c.constraint, *old, *new, t);
            c.constraint = c.constraint.with_value(v);
        }
    }
    s
}

/// A value edit that the first solve did not do well: the values go from
/// the old to the new in sub-steps, each solved from the one before; a
/// sub-step that fails or turns an orientation over is halved, and after
/// one that holds the step is two times larger again. Then 2, 4, 8 and 16
/// whole steps. `None` if no way keeps the orientations.
pub(crate) fn solve_in_steps(
    before: &Sketch,
    values: &[(ConstraintId, f64, f64)],
    kept: &Kept,
    was: &BTreeSet<ConstraintId>,
) -> Option<(Sketch, SolveReport)> {
    let holds = |s: &Sketch, r: &SolveReport| {
        r.ok() && s.untrue().iter().all(|c| was.contains(c)) && kept.flipped(s).is_empty()
    };
    // Sub-steps.
    let (mut t, mut h, mut spent) = (0usize, SUBSTEPS / 2, 0usize);
    let mut cur = before.clone();
    let mut last = None;
    while t < SUBSTEPS && spent < CONTINUATION_STEPS {
        let next = (t + h).min(SUBSTEPS);
        let mut trial = at(&cur, values, next as f64 / SUBSTEPS as f64);
        let r = trial.solve();
        spent += r.steps.max(1);
        if holds(&trial, &r) {
            cur = trial;
            last = Some(r);
            t = next;
            h = (2 * h).min(SUBSTEPS);
        } else if h > 1 {
            h /= 2;
        } else {
            break;
        }
    }
    if t >= SUBSTEPS
        && let Some(r) = last
    {
        return Some((cur, r));
    }
    // Whole steps.
    'tries: for n in EDIT_STEPS {
        let mut cur = before.clone();
        let mut last = None;
        for j in 1..=n {
            let mut trial = at(&cur, values, j as f64 / n as f64);
            let r = trial.solve();
            spent += r.steps.max(1);
            if !holds(&trial, &r) || spent > 2 * CONTINUATION_STEPS {
                continue 'tries;
            }
            cur = trial;
            last = Some(r);
        }
        if let Some(r) = last {
            return Some((cur, r));
        }
    }
    None
}

/// The refusal of a value that only turns the shape over: the constraints
/// that set the orientations that it turns.
pub(crate) fn fold(s: &Sketch, ids: &[ConstraintId]) -> Refusal {
    Refusal::Fold(
        ids.iter()
            .filter_map(|id| s.constraint(*id).map(|c| (*id, *c)))
            .collect(),
    )
}

impl Sketch {
    /// The tangents of an arc whose touch point is not on the arc (it is
    /// on the circle of the arc): a line or an arc that touches the arc at
    /// no shared end (ADR 0227). The app shows them with a warning.
    pub fn off_arc_tangents(&self) -> Vec<ConstraintId> {
        // True if the direction `d` from the center of arc `c` is in its
        // sweep (counterclockwise from its start to its end).
        let on_arc = |c: CurveId, d: Point| -> bool {
            let Some(Geometry::Arc { center, start, end, .. }) = self.curve(c).map(|k| k.geometry) else {
                return true;
            };
            let (Some(m), Some(a), Some(b)) = (self.point(center), self.point(start), self.point(end)) else {
                return true;
            };
            let angle = |v: Point| math::atan2(v.y, v.x);
            let turn = |t: f64| t.rem_euclid(std::f64::consts::TAU);
            // An arc whose ends are at one place is a whole turn (as for
            // the solver and the equations).
            let sweep = match turn(angle(b - m) - angle(a - m)) {
                t if t <= 0.0 => std::f64::consts::TAU,
                t => t,
            };
            let at = turn(angle(d) - angle(a - m));
            let tol = 1e-6;
            at <= sweep + tol || at >= std::f64::consts::TAU - tol
        };
        let mut out = Vec::new();
        for sc in self.constraints.iter().filter(|c| !c.driven) {
            let Constraint::Tangent { a, b, inside } = sc.constraint else {
                continue;
            };
            let (Some(ca), Some(cb)) = (self.curve(a), self.curve(b)) else {
                continue;
            };
            // A shared end is the touch point.
            if let (Some((a0, a1)), Some((b0, b1))) = (ca.ends(), cb.ends())
                && [a0, a1]
                    .iter()
                    .any(|e| [b0, b1].iter().any(|f| e == f || self.joined(*e).contains(f)))
            {
                continue;
            }
            let round = |k: &Curve| match k.geometry {
                Geometry::Circle { center, radius } | Geometry::Arc { center, radius, .. } => {
                    self.point(center).map(|m| (m, radius))
                }
                _ => None,
            };
            let off = match (ca.geometry, cb.geometry) {
                (Geometry::Line { a: p, b: q }, _) | (_, Geometry::Line { a: p, b: q }) => {
                    let (r, k) = if ca.is_line() { (cb, b) } else { (ca, a) };
                    let (Some((m, _)), Some(p), Some(q)) = (round(r), self.point(p), self.point(q)) else {
                        continue;
                    };
                    let d = q - p;
                    let len2 = d.dot(d);
                    if len2 <= 0.0 {
                        continue;
                    }
                    let foot = p + d * ((m - p).dot(d) / len2);
                    !on_arc(k, foot - m)
                }
                _ => {
                    let (Some((ma, ra)), Some((mb, rb))) = (round(ca), round(cb)) else {
                        continue;
                    };
                    let u = mb - ma;
                    let len = u.length();
                    if len <= 0.0 {
                        continue;
                    }
                    let u = u * (1.0 / len);
                    // The touch point: on the line of the centers.
                    let touch = if inside && rb > ra { mb - u * rb } else { ma + u * ra };
                    !on_arc(a, touch - ma) || !on_arc(b, touch - mb)
                }
            };
            if off {
                out.push(sc.id);
            }
        }
        out
    }
}
